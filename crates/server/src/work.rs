//! Workspace-scoped work: runners, agents, tasks. Every handler takes `Member`.
use crate::{auth::CurrentUser, auth::Member, hub, ApiError, AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use corvia_core::protocol::{ApplyAction, ProjectInfo, ServerMsg};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/runner/ws", get(hub::runner_ws))
        .route("/w/{workspace_id}/runners", get(list_runners))
        .route("/w/{workspace_id}/runners/pairing", post(new_pairing))
        .route(
            "/w/{workspace_id}/runners/{runner_id}",
            delete(delete_runner),
        )
        .route("/w/{workspace_id}/tasks", get(list_tasks).post(create_task))
        .route("/w/{workspace_id}/tasks/{task_id}", get(get_task))
        .route("/w/{workspace_id}/tasks/{task_id}/apply", post(apply_task))
        .route("/w/{workspace_id}/tasks/{task_id}/rerun", post(rerun_task))
        .route(
            "/w/{workspace_id}/tasks/{task_id}/cancel",
            post(cancel_task),
        )
        .route(
            "/w/{workspace_id}/tasks/{task_id}/dismiss",
            post(dismiss_task),
        )
        .route("/w/{workspace_id}/projects", get(list_projects))
}

#[derive(Serialize, sqlx::FromRow)]
struct RunnerRow {
    id: Uuid,
    name: String,
    info: Value,
    last_seen: Option<f64>,
    #[sqlx(skip)]
    online: bool,
}

async fn list_runners(
    State(st): State<AppState>,
    m: Member,
) -> Result<Json<Vec<RunnerRow>>, ApiError> {
    let mut rows: Vec<RunnerRow> = sqlx::query_as(
        "SELECT id, name, info, extract(epoch FROM last_seen_at)::float8 AS last_seen
         FROM runners WHERE workspace_id = $1 ORDER BY created_at",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    for r in &mut rows {
        r.online = st.hub.is_online(r.id);
    }
    Ok(Json(rows))
}

async fn new_pairing(State(st): State<AppState>, m: Member) -> Result<Json<Value>, ApiError> {
    let code = hub::new_pairing_code();
    sqlx::query("DELETE FROM pairing_codes WHERE expires_at < now()")
        .execute(&st.db)
        .await?;
    sqlx::query("INSERT INTO pairing_codes (code_hash, workspace_id, expires_at, created_by) VALUES ($1, $2, now() + interval '10 minutes', $3)")
        .bind(crate::auth::token_hash(&code))
        .bind(m.workspace_id)
        .bind(m.user_id)
        .execute(&st.db)
        .await?;
    Ok(Json(
        json!({ "code": format!("{}-{}", &code[..4], &code[4..]), "expires_in": 600 }),
    ))
}

async fn delete_runner(
    State(st): State<AppState>,
    m: Member,
    Path((_, runner_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM runners WHERE id = $1 AND workspace_id = $2)",
    )
    .bind(runner_id)
    .bind(m.workspace_id)
    .fetch_one(&st.db)
    .await?;
    if !exists {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            &tr!(
                "러너를 찾을 수 없습니다",
                "Runner not found",
                "ランナーが見つかりません"
            ),
        ));
    }
    let mut tx = st.db.begin().await?;
    drop_runners(&mut tx, &[runner_id]).await?;
    tx.commit().await?;
    st.hub.kick(runner_id);
    Ok(StatusCode::NO_CONTENT)
}

/// Fail what these runners were running and forget them (their tokens stop working).
/// The caller kicks their connections (`Hub::kick`) once the transaction is committed.
pub(crate) async fn drop_runners(
    tx: &mut sqlx::PgConnection,
    ids: &[Uuid],
) -> Result<(), ApiError> {
    for id in ids {
        hub::fail_running(&mut *tx, Some(*id), "runner removed").await?;
    }
    sqlx::query("DELETE FROM runners WHERE id = ANY($1)")
        .bind(ids)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
struct ProjectRef {
    runner_id: Uuid,
    name: String,
}

#[derive(Deserialize)]
struct NewTask {
    body: String,
    /// Run in this project: agents may edit files, and the result waits for review.
    #[serde(default)]
    project: Option<ProjectRef>,
    /// The team to give it to; the default office when absent.
    #[serde(default)]
    office: Option<Uuid>,
    /// One-off settings for this task only: agent name → CLI / model.
    #[serde(default)]
    overrides: BTreeMap<String, Override>,
}

/// "This time, run this agent on another CLI or model" (laid over the team at dispatch).
#[derive(Deserialize, Serialize, Clone, Default)]
pub struct Override {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl Override {
    /// A different CLI drops the team's model (it was for the other CLI) unless one is given.
    pub fn apply(&self, a: &mut corvia_core::agent::Agent) {
        if let Some(cli) = &self.cli {
            if *cli != a.cli {
                a.cli = cli.clone();
                a.model = None;
            }
        }
        if let Some(m) = &self.model {
            a.model = Some(m.clone());
        }
    }
}

const MAX_TASK_CHARS: usize = 20_000;

async fn create_task(
    State(st): State<AppState>,
    m: Member,
    user: CurrentUser,
    Json(req): Json<NewTask>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let body = req.body.trim();
    if body.is_empty() || body.chars().count() > MAX_TASK_CHARS {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            &tr!(
                "작업 내용은 1~20000자여야 합니다",
                "Task must be 1–20000 characters",
                "タスクの内容は1〜20000文字にしてください"
            ),
        ));
    }
    if let Some(p) = &req.project {
        let mine: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM runners WHERE id = $1 AND workspace_id = $2)",
        )
        .bind(p.runner_id)
        .bind(m.workspace_id)
        .fetch_one(&st.db)
        .await?;
        if !mine {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                &tr!(
                    "프로젝트의 러너를 찾을 수 없습니다",
                    "Runner for the project not found",
                    "プロジェクトのランナーが見つかりません"
                ),
            ));
        }
    }
    let office = crate::offices::resolve(&st.db, m.workspace_id, req.office).await?;
    let mut overrides = req.overrides;
    if !overrides.is_empty() {
        let team: Vec<String> = sqlx::query_scalar("SELECT name FROM agents WHERE office_id = $1")
            .bind(office)
            .fetch_all(&st.db)
            .await?;
        let bad = |msg: String| ApiError(StatusCode::BAD_REQUEST, msg);
        for (name, o) in &mut overrides {
            if !team.contains(name) {
                return Err(bad(tr!(
                    "이 오피스에 {name} 에이전트가 없습니다",
                    "This office has no agent named {name}",
                    "このオフィスに {name} エージェントはいません"
                )));
            }
            o.model = o
                .model
                .take()
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty());
            if o.cli
                .as_deref()
                .is_some_and(|c| !crate::agents::CLIS.contains(&c))
            {
                let clis = crate::agents::CLIS.join(", ");
                return Err(bad(tr!(
                    "CLI는 {clis} 중 하나",
                    "CLI must be one of {clis}",
                    "CLIは {clis} のいずれかにしてください"
                )));
            }
            if o.model
                .as_deref()
                .is_some_and(|m| !crate::agents::model_ok(m))
            {
                return Err(bad(tr!(
                    "모델 이름에 쓸 수 없는 문자가 있습니다",
                    "Model name has characters that aren't allowed",
                    "モデル名に使えない文字が含まれています"
                )));
            }
        }
        overrides.retain(|_, o| o.cli.is_some() || o.model.is_some());
    }
    let mut tx = st.db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (workspace_id, body, created_by, project_runner_id, project_name, office_id, overrides, lang)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(m.workspace_id)
    .bind(body)
    .bind(user.id)
    .bind(req.project.as_ref().map(|p| p.runner_id))
    .bind(req.project.as_ref().map(|p| p.name.as_str()))
    .bind(office)
    .bind(serde_json::to_value(&overrides).unwrap())
    .bind(crate::i18n::lang().code())
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO runs (task_id, workspace_id) VALUES ($1, $2)")
        .bind(id)
        .bind(m.workspace_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    hub::dispatch_pending(&st, m.workspace_id).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Serialize, sqlx::FromRow)]
struct TaskRow {
    id: Uuid,
    body: String,
    status: String,
    project: Option<String>,
    office: Option<String>,
    created_at: f64,
    /// When the latest run last changed.
    updated_at: f64,
    /// Its last review step didn't pass (review rounds ran out).
    review_failed: bool,
    /// The user hid it from the inbox.
    dismissed: bool,
    /// Queued, but no runner that could take it is online.
    #[sqlx(skip)]
    waiting_runner: bool,
    #[serde(skip)]
    project_runner_id: Option<Uuid>,
}

/// SQL: did run `r`'s last review step not pass? Mirrors `corvia_core::agent::passed`.
macro_rules! review_failed_sql {
    () => {
        "COALESCE((SELECT NOT (ltrim(s.output, E' \\t\\r\\n`*') ILIKE 'lgtm%') FROM steps s
                   WHERE s.run_id = r.id AND s.output IS NOT NULL AND (s.agent_snapshot ->> 'review')::boolean
                   ORDER BY s.idx DESC LIMIT 1), false)"
    };
}

/// Tasks with their latest run. The board and the inbox are both views of this list.
// ponytail: latest 200 tasks; paginate when a workspace outgrows it.
async fn list_tasks(State(st): State<AppState>, m: Member) -> Result<Json<Vec<TaskRow>>, ApiError> {
    let mut rows: Vec<TaskRow> = sqlx::query_as(concat!(
        "SELECT t.id, t.body, r.status, t.project_name AS project, t.project_runner_id,
                (SELECT name FROM offices WHERE id = t.office_id) AS office,
                extract(epoch FROM t.created_at)::float8 AS created_at,
                extract(epoch FROM COALESCE(r.finished_at, r.started_at, r.created_at))::float8 AS updated_at,
                r.dismissed_at IS NOT NULL AS dismissed, ",
        review_failed_sql!(),
        " AS review_failed
         FROM tasks t JOIN LATERAL (SELECT * FROM runs WHERE task_id = t.id ORDER BY created_at DESC LIMIT 1) r ON true
         WHERE t.workspace_id = $1 ORDER BY t.created_at DESC LIMIT 200"
    ))
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    let any_online = st.hub.any_online(m.workspace_id);
    for t in rows.iter_mut().filter(|t| t.status == "queued") {
        t.waiting_runner = match (&t.project, t.project_runner_id) {
            (Some(_), Some(runner)) => !st.hub.is_online(runner),
            (Some(_), None) => true,
            (None, _) => !any_online,
        };
    }
    Ok(Json(rows))
}

/// Hide the latest run's failure or failed review from the inbox.
async fn dismiss_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let (run_id, _, _) = latest_run(&st, m.workspace_id, task_id).await?;
    let n = sqlx::query(concat!(
        "UPDATE runs r SET dismissed_at = now()
         WHERE r.id = $1 AND (r.status = 'failed' OR (r.status IN ('done', 'applied') AND ",
        review_failed_sql!(),
        "))"
    ))
    .bind(run_id)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "확인할 실패나 리뷰 미통과가 없습니다",
                "No failures or failed reviews to acknowledge",
                "確認する失敗やレビュー不合格はありません"
            ),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct TaskDetail {
    id: Uuid,
    body: String,
    run_id: Uuid,
    status: String,
    plan: Option<String>,
    notice: Option<String>,
    error: Option<String>,
    runner: Option<String>,
    project: Option<String>,
    office: Option<String>,
    /// this task's one-off agent settings (`NewTask::overrides`)
    overrides: Value,
    branch: Option<String>,
    base_branch: Option<String>,
    diff_stat: Option<String>,
    diff: Option<String>,
    result: Option<String>,
    pr_url: Option<String>,
    review_failed: bool,
    created_at: f64,
    started_at: Option<f64>,
    finished_at: Option<f64>,
    #[sqlx(skip)]
    steps: Vec<StepRow>,
    /// Every run of this task, oldest first.
    #[sqlx(skip)]
    runs: Vec<RunBrief>,
}

#[derive(Serialize, Default, sqlx::FromRow)]
struct StepRow {
    idx: i32,
    agent_name: String,
    agent_snapshot: Option<Value>,
    instruction: String,
    output: Option<String>,
    /// Live text while the step runs.
    live: Option<String>,
    status: String,
    started_at: f64,
    finished_at: Option<f64>,
}

#[derive(Deserialize)]
struct WhichRun {
    /// A past run of the task; the latest when absent.
    run: Option<Uuid>,
}

#[derive(Serialize, sqlx::FromRow)]
struct RunBrief {
    id: Uuid,
    status: String,
    created_at: f64,
}

async fn get_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
    Query(which): Query<WhichRun>,
) -> Result<Json<TaskDetail>, ApiError> {
    let mut task: TaskDetail = sqlx::query_as(
        concat!("SELECT t.id, t.body, r.id AS run_id, r.status, r.plan, r.notice, r.error, ru.name AS runner,
                t.project_name AS project, (SELECT name FROM offices WHERE id = t.office_id) AS office,
                t.overrides, r.branch, r.base_branch, r.diff_stat, r.diff, r.result, r.pr_url, ",
                review_failed_sql!(), " AS review_failed,
                extract(epoch FROM t.created_at)::float8 AS created_at,
                extract(epoch FROM r.started_at)::float8 AS started_at,
                extract(epoch FROM r.finished_at)::float8 AS finished_at
         FROM tasks t
         JOIN runs r ON r.task_id = t.id
             AND r.id = COALESCE($3, (SELECT id FROM runs WHERE task_id = t.id ORDER BY created_at DESC LIMIT 1))
         LEFT JOIN runners ru ON ru.id = r.runner_id
         WHERE t.id = $1 AND t.workspace_id = $2"),
    )
    .bind(task_id)
    .bind(m.workspace_id)
    .bind(which.run)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, &tr!("작업을 찾을 수 없습니다", "Task not found", "タスクが見つかりません")))?;
    task.runs = sqlx::query_as(
        "SELECT id, status, extract(epoch FROM created_at)::float8 AS created_at
         FROM runs WHERE task_id = $1 ORDER BY created_at",
    )
    .bind(task_id)
    .fetch_all(&st.db)
    .await?;
    task.steps = sqlx::query_as(
        "SELECT idx, agent_name, agent_snapshot, instruction, output, live, status,
                extract(epoch FROM started_at)::float8 AS started_at,
                extract(epoch FROM finished_at)::float8 AS finished_at
         FROM steps WHERE run_id = $1 ORDER BY idx",
    )
    .bind(task.run_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(task))
}

#[derive(Deserialize)]
struct ApplyReq {
    action: ApplyAction,
}

/// Approve (merge into the base branch) or discard a run's changes. The runner that
/// made them does the git work; the result arrives as `ApplyResult`.
async fn apply_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ApplyReq>,
) -> Result<StatusCode, ApiError> {
    let conflict = |msg: &str| ApiError::new(StatusCode::CONFLICT, msg);
    type Row = (
        Uuid,
        Option<Uuid>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT r.id, r.runner_id, t.project_name, r.branch, r.base_branch, t.body, r.diff_stat
         FROM tasks t JOIN LATERAL (SELECT * FROM runs WHERE task_id = t.id ORDER BY created_at DESC LIMIT 1) r ON true
         WHERE t.id = $1 AND t.workspace_id = $2 AND r.status = 'review'",
    )
    .bind(task_id)
    .bind(m.workspace_id)
    .fetch_optional(&st.db)
    .await?;
    let Some((run_id, Some(runner_id), Some(project), Some(_), Some(base_branch), task, stat)) =
        row
    else {
        return Err(conflict(&tr!(
            "확인 대기 중인 변경이 없습니다",
            "No changes awaiting review",
            "確認待ちの変更はありません"
        )));
    };
    if !st.hub.is_online(runner_id) {
        return Err(conflict(&tr!(
            "변경을 만든 러너가 연결되어 있지 않습니다. 러너를 켜고 다시 시도하세요",
            "The runner that made the changes isn't connected. Start the runner and try again",
            "変更を作成したランナーが接続されていません。ランナーを起動してもう一度お試しください"
        )));
    }
    let claimed = sqlx::query(
        "UPDATE runs SET status = 'applying', result = NULL WHERE id = $1 AND status = 'review'",
    )
    .bind(run_id)
    .execute(&st.db)
    .await?
    .rows_affected()
        == 1;
    if !claimed {
        return Err(conflict(&tr!(
            "이미 처리 중입니다",
            "Already in progress",
            "すでに処理中です"
        )));
    }
    let (title, body) = if req.action == ApplyAction::Pr {
        pr_text(&task, stat.as_deref().unwrap_or(""), run_id)
    } else {
        Default::default()
    };
    let msg = ServerMsg::Apply {
        run_id: run_id.to_string(),
        action: req.action,
        project,
        base_branch,
        title,
        body,
        lang: crate::i18n::lang(),
    };
    if !st.hub.send(runner_id, msg) {
        sqlx::query("UPDATE runs SET status = 'review' WHERE id = $1 AND status = 'applying'")
            .bind(run_id)
            .execute(&st.db)
            .await?;
        return Err(conflict(&tr!(
            "러너에 보내지 못했습니다. 다시 시도하세요",
            "Couldn't send to the runner. Try again",
            "ランナーに送信できませんでした。もう一度お試しください"
        )));
    }
    Ok(StatusCode::ACCEPTED)
}

/// PR title and body from the task.
fn pr_text(task: &str, stat: &str, run_id: Uuid) -> (String, String) {
    let title: String = task.lines().next().unwrap_or("").chars().take(72).collect();
    let body = tr!(
        "{task}\n\n```\n{stat}\n```\n\n---\nCorvia run `{run_id}`에서 에이전트 팀이 만든 변경입니다.",
        "{task}\n\n```\n{stat}\n```\n\n---\nChanges made by the agent team in Corvia run `{run_id}`.",
        "{task}\n\n```\n{stat}\n```\n\n---\nCorvia の run `{run_id}` でエージェントチームが作成した変更です。"
    );
    (format!("corvia: {title}"), body)
}

#[derive(Serialize)]
struct ProjectOut {
    runner_id: Uuid,
    runner: String,
    online: bool,
    name: String,
    path: String,
    branch: String,
}

/// Projects as last reported by each runner (the runner owns the allowlist).
async fn list_projects(
    State(st): State<AppState>,
    m: Member,
) -> Result<Json<Vec<ProjectOut>>, ApiError> {
    let rows: Vec<(Uuid, String, Value)> = sqlx::query_as(
        "SELECT id, name, info FROM runners WHERE workspace_id = $1 ORDER BY created_at",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    let mut out = vec![];
    for (runner_id, runner, info) in rows {
        let projects: Vec<ProjectInfo> =
            serde_json::from_value(info["projects"].clone()).unwrap_or_default();
        for p in projects {
            out.push(ProjectOut {
                runner_id,
                runner: runner.clone(),
                online: st.hub.is_online(runner_id),
                name: p.name,
                path: p.path,
                branch: p.branch,
            });
        }
    }
    Ok(Json(out))
}

/// The task's latest run: (id, status, runner). 404 if the task isn't in this workspace.
async fn latest_run(
    st: &AppState,
    workspace_id: Uuid,
    task_id: Uuid,
) -> Result<(Uuid, String, Option<Uuid>), ApiError> {
    sqlx::query_as(
        "SELECT r.id, r.status, r.runner_id FROM tasks t JOIN LATERAL (SELECT * FROM runs WHERE task_id = t.id ORDER BY created_at DESC LIMIT 1) r ON true
         WHERE t.id = $1 AND t.workspace_id = $2",
    )
    .bind(task_id)
    .bind(workspace_id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, &tr!("작업을 찾을 수 없습니다", "Task not found", "タスクが見つかりません")))
}

/// Run the task again as a new run; earlier runs stay in its history.
async fn rerun_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (_, status, _) = latest_run(&st, m.workspace_id, task_id).await?;
    let blocked = match status.as_str() {
        "queued" | "running" => Some(tr!(
            "이미 실행 중입니다",
            "Already running",
            "すでに実行中です"
        )),
        "review" | "applying" => Some(tr!(
            "확인 대기 중인 변경을 먼저 반영하거나 버리거나 PR로 만드세요",
            "Merge, discard or open a PR for the changes awaiting review first",
            "確認待ちの変更を先に反映、破棄、または PR にしてください"
        )),
        _ => None,
    };
    if let Some(msg) = blocked {
        return Err(ApiError::new(StatusCode::CONFLICT, &msg));
    }
    let run_id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO runs (task_id, workspace_id)
         SELECT $1, $2 WHERE NOT EXISTS (
             SELECT 1 FROM runs WHERE task_id = $1 AND status IN ('queued', 'running', 'review', 'applying'))
         RETURNING id",
    )
    .bind(task_id)
    .bind(m.workspace_id)
    .fetch_optional(&st.db)
    .await?;
    let run_id = run_id.ok_or_else(|| {
        ApiError::new(
            StatusCode::CONFLICT,
            &tr!("이미 실행 중입니다", "Already running", "すでに実行中です"),
        )
    })?;
    hub::dispatch_pending(&st, m.workspace_id).await?;
    Ok((StatusCode::CREATED, Json(json!({ "run_id": run_id }))))
}

/// Cancel the latest run: a queued one just stops; a running one is canceled here at once
/// (later events from the runner are ignored) and the runner is told to kill it.
async fn cancel_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let (run_id, _, runner_id) = latest_run(&st, m.workspace_id, task_id).await?;
    let was: Option<String> = sqlx::query_scalar(
        "WITH c AS (
            UPDATE runs SET status = 'canceled', finished_at = now()
            WHERE id = $1 AND status IN ('queued', 'running')
            RETURNING id, (SELECT status FROM runs WHERE id = $1) AS was
         ), s AS (
            UPDATE steps SET status = 'failed', finished_at = now()
            WHERE run_id IN (SELECT id FROM c) AND status = 'running'
         )
         SELECT was FROM c",
    )
    .bind(run_id)
    .fetch_optional(&st.db)
    .await?;
    match (was.as_deref(), runner_id) {
        (None, _) => Err(ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "대기 중이거나 실행 중인 작업만 취소할 수 있습니다",
                "Only queued or running tasks can be canceled",
                "キャンセルできるのは待機中または実行中のタスクのみです"
            ),
        )),
        (Some("running"), Some(runner)) => {
            st.hub.send(
                runner,
                ServerMsg::Cancel {
                    run_id: run_id.to_string(),
                },
            );
            Ok(StatusCode::NO_CONTENT)
        }
        _ => Ok(StatusCode::NO_CONTENT),
    }
}
