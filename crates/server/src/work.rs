//! Workspace-scoped work: runners, agents, tasks. Every handler takes `Member`.
use crate::{auth::CurrentUser, auth::Member, hub, ApiError, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use crew_core::protocol::{ApplyAction, ProjectInfo, ServerMsg};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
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
    sqlx::query("INSERT INTO pairing_codes (code_hash, workspace_id, expires_at) VALUES ($1, $2, now() + interval '10 minutes')")
        .bind(crate::auth::token_hash(&code))
        .bind(m.workspace_id)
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
            "러너를 찾을 수 없습니다",
        ));
    }
    st.hub.kick(runner_id);
    hub::fail_running(&st.db, Some(runner_id), "runner removed").await?;
    sqlx::query("DELETE FROM runners WHERE id = $1")
        .bind(runner_id)
        .execute(&st.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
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
            "작업 내용은 1~20000자여야 합니다",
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
                "프로젝트의 러너를 찾을 수 없습니다",
            ));
        }
    }
    let mut tx = st.db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (workspace_id, body, created_by, project_runner_id, project_name)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(m.workspace_id)
    .bind(body)
    .bind(user.id)
    .bind(req.project.as_ref().map(|p| p.runner_id))
    .bind(req.project.as_ref().map(|p| p.name.as_str()))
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
    created_at: f64,
}

async fn list_tasks(State(st): State<AppState>, m: Member) -> Result<Json<Vec<TaskRow>>, ApiError> {
    // ponytail: one run per task until re-runs exist; then pick the latest run.
    let rows = sqlx::query_as(
        "SELECT t.id, t.body, r.status, t.project_name AS project, extract(epoch FROM t.created_at)::float8 AS created_at
         FROM tasks t JOIN runs r ON r.task_id = t.id
         WHERE t.workspace_id = $1 ORDER BY t.created_at DESC LIMIT 50",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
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
    branch: Option<String>,
    base_branch: Option<String>,
    diff_stat: Option<String>,
    diff: Option<String>,
    result: Option<String>,
    created_at: f64,
    started_at: Option<f64>,
    finished_at: Option<f64>,
    #[sqlx(skip)]
    steps: Vec<StepRow>,
}

#[derive(Serialize, Default, sqlx::FromRow)]
struct StepRow {
    idx: i32,
    agent_name: String,
    agent_snapshot: Option<Value>,
    instruction: String,
    output: Option<String>,
    status: String,
    started_at: f64,
    finished_at: Option<f64>,
}

async fn get_task(
    State(st): State<AppState>,
    m: Member,
    Path((_, task_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TaskDetail>, ApiError> {
    let mut task: TaskDetail = sqlx::query_as(
        "SELECT t.id, t.body, r.id AS run_id, r.status, r.plan, r.notice, r.error, ru.name AS runner,
                t.project_name AS project, r.branch, r.base_branch, r.diff_stat, r.diff, r.result,
                extract(epoch FROM t.created_at)::float8 AS created_at,
                extract(epoch FROM r.started_at)::float8 AS started_at,
                extract(epoch FROM r.finished_at)::float8 AS finished_at
         FROM tasks t JOIN runs r ON r.task_id = t.id LEFT JOIN runners ru ON ru.id = r.runner_id
         WHERE t.id = $1 AND t.workspace_id = $2",
    )
    .bind(task_id)
    .bind(m.workspace_id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "작업을 찾을 수 없습니다"))?;
    task.steps = sqlx::query_as(
        "SELECT idx, agent_name, agent_snapshot, instruction, output, status,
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
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT r.id, r.runner_id, t.project_name, r.branch, r.base_branch
         FROM tasks t JOIN runs r ON r.task_id = t.id
         WHERE t.id = $1 AND t.workspace_id = $2 AND r.status = 'review'",
    )
    .bind(task_id)
    .bind(m.workspace_id)
    .fetch_optional(&st.db)
    .await?;
    let Some((run_id, Some(runner_id), Some(project), Some(branch), Some(base_branch))) = row
    else {
        return Err(conflict("확인 대기 중인 변경이 없습니다"));
    };
    if !st.hub.is_online(runner_id) {
        return Err(conflict(
            "변경을 만든 러너가 연결되어 있지 않습니다. 러너를 켜고 다시 시도하세요",
        ));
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
        return Err(conflict("이미 처리 중입니다"));
    }
    let msg = ServerMsg::Apply {
        run_id: run_id.to_string(),
        action: req.action,
        project,
        branch,
        base_branch,
    };
    if !st.hub.send(runner_id, msg) {
        sqlx::query("UPDATE runs SET status = 'review' WHERE id = $1 AND status = 'applying'")
            .bind(run_id)
            .execute(&st.db)
            .await?;
        return Err(conflict("러너에 보내지 못했습니다. 다시 시도하세요"));
    }
    Ok(StatusCode::ACCEPTED)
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
