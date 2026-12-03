//! Offices: several teams per workspace. Created from a preset, by copying another
//! office, or by importing an exported one.
use crate::{
    agents::{self, validate, Input},
    auth::Member,
    templates::{self, PRESETS},
    ApiError, AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
    Json, Router,
};
use corvia_core::agent::{passed, Agent};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/w/{workspace_id}/offices", get(list).post(create))
        .route("/w/{workspace_id}/offices/presets", get(presets))
        .route("/w/{workspace_id}/offices/import", post(import))
        .route(
            "/w/{workspace_id}/offices/{office_id}",
            put(rename).delete(remove),
        )
        .route("/w/{workspace_id}/offices/{office_id}/export", get(export))
        .route(
            "/w/{workspace_id}/offices/{office_id}/activity",
            get(activity),
        )
}

fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        &tr!(
            "오피스를 찾을 수 없습니다",
            "Office not found",
            "オフィスが見つかりません"
        ),
    )
}

/// The workspace's first office: where tasks without an office go.
pub async fn default_office(db: &PgPool, workspace_id: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM offices WHERE workspace_id = $1 ORDER BY created_at LIMIT 1")
        .bind(workspace_id)
        .fetch_optional(db)
        .await
}

/// `office` if it belongs to the workspace (404 otherwise), else the default office.
pub async fn resolve(
    db: &PgPool,
    workspace_id: Uuid,
    office: Option<Uuid>,
) -> Result<Uuid, ApiError> {
    match office {
        Some(id) => {
            let mine: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM offices WHERE id = $1 AND workspace_id = $2)",
            )
            .bind(id)
            .bind(workspace_id)
            .fetch_one(db)
            .await?;
            mine.then_some(id).ok_or_else(not_found)
        }
        None => default_office(db, workspace_id)
            .await?
            .ok_or_else(not_found),
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct OfficeRow {
    id: Uuid,
    name: String,
    template: Option<String>,
    agents: i64,
}

async fn list(State(st): State<AppState>, m: Member) -> Result<Json<Vec<OfficeRow>>, ApiError> {
    let rows = sqlx::query_as(
        "SELECT o.id, o.name, o.template, (SELECT count(*) FROM agents a WHERE a.office_id = o.id) AS agents
         FROM offices o WHERE o.workspace_id = $1 ORDER BY o.created_at",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

async fn presets(_m: Member) -> Json<Value> {
    Json(json!(PRESETS
        .iter()
        .map(|p| json!({
            "key": p.key,
            "name": p.name(),
            "description": p.description(),
            "agents": p.agents().iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
        }))
        .collect::<Vec<_>>()))
}

fn check_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            &tr!(
                "오피스 이름은 1~40자",
                "Office name must be 1–40 characters",
                "オフィス名は1〜40文字にしてください"
            ),
        ));
    }
    Ok(name.to_string())
}

fn conflict_or(e: sqlx::Error) -> ApiError {
    if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") {
        ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "같은 이름의 오피스가 이미 있습니다",
                "An office with this name already exists",
                "同じ名前のオフィスがすでにあります"
            ),
        )
    } else {
        e.into()
    }
}

#[derive(Deserialize)]
struct NewOffice {
    name: String,
    /// Preset key (`dev`, `docs`, `research`).
    #[serde(default)]
    preset: Option<String>,
    /// Copy this office's team instead.
    #[serde(default)]
    copy_of: Option<Uuid>,
}

/// From a preset, a copy of another office, or (neither) just an orchestrator to start from.
async fn create(
    State(st): State<AppState>,
    m: Member,
    Json(req): Json<NewOffice>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let name = check_name(&req.name)?;
    let (template, team): (Option<&str>, Vec<Agent>) = match (&req.preset, req.copy_of) {
        (Some(key), _) => {
            let p = PRESETS.iter().find(|p| p.key == key).ok_or_else(|| {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    &tr!(
                        "없는 프리셋입니다",
                        "Unknown preset",
                        "存在しないプリセットです"
                    ),
                )
            })?;
            (Some(p.key), p.agents())
        }
        (None, Some(src)) => {
            let src = resolve(&st.db, m.workspace_id, Some(src)).await?;
            (
                None,
                agents::load(&st.db, src)
                    .await?
                    .into_iter()
                    .map(|a| a.agent)
                    .collect(),
            )
        }
        (None, None) => (
            None,
            PRESETS[0]
                .agents()
                .into_iter()
                .filter(|a| a.name == "orchestrator")
                .collect(),
        ),
    };
    let mut tx = st.db.begin().await?;
    let id = templates::create_office(&mut tx, m.workspace_id, &name, template, &team)
        .await
        .map_err(conflict_or)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn rename(
    State(st): State<AppState>,
    m: Member,
    Path((_, office)): Path<(Uuid, Uuid)>,
    Json(req): Json<Rename>,
) -> Result<StatusCode, ApiError> {
    let name = check_name(&req.name)?;
    let n = sqlx::query("UPDATE offices SET name = $3 WHERE id = $1 AND workspace_id = $2")
        .bind(office)
        .bind(m.workspace_id)
        .bind(&name)
        .execute(&st.db)
        .await
        .map_err(conflict_or)?
        .rows_affected();
    if n == 0 {
        return Err(not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes an office and its team; its tasks keep their history and fall back to the
/// default office if re-run. The last office can't be deleted.
async fn remove(
    State(st): State<AppState>,
    m: Member,
    Path((_, office)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let office = resolve(&st.db, m.workspace_id, Some(office)).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM offices WHERE workspace_id = $1")
        .bind(m.workspace_id)
        .fetch_one(&st.db)
        .await?;
    if count <= 1 {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "마지막 오피스는 삭제할 수 없습니다",
                "You can't delete the last office",
                "最後のオフィスは削除できません"
            ),
        ));
    }
    sqlx::query("DELETE FROM offices WHERE id = $1")
        .bind(office)
        .execute(&st.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

const FORMAT: &str = "corvia-office/1";

#[derive(Serialize, Deserialize, sqlx::FromRow)]
struct SkillDoc {
    name: String,
    #[serde(default)]
    description: String,
    body: String,
}

/// The team and the workspace skills it uses, as one shareable JSON file.
async fn export(
    State(st): State<AppState>,
    m: Member,
    Path((_, office)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let office = resolve(&st.db, m.workspace_id, Some(office)).await?;
    let name: String = sqlx::query_scalar("SELECT name FROM offices WHERE id = $1")
        .bind(office)
        .fetch_one(&st.db)
        .await?;
    let team: Vec<Agent> = agents::load(&st.db, office)
        .await?
        .into_iter()
        .map(|a| a.agent)
        .collect();
    let used: Vec<&str> = team
        .iter()
        .flat_map(|a| a.skills.iter().map(String::as_str))
        .collect();
    let skills: Vec<SkillDoc> = sqlx::query_as(
        "SELECT name, description, body FROM skills WHERE workspace_id = $1 AND name = ANY($2) ORDER BY name",
    )
    .bind(m.workspace_id)
    .bind(&used)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "format": FORMAT, "name": name, "agents": team, "skills": skills }),
    ))
}

#[derive(Deserialize)]
struct Import {
    format: String,
    name: String,
    agents: Vec<Input>,
    #[serde(default)]
    skills: Vec<SkillDoc>,
}

/// Creates a new office from an export. Agents are validated like edits; skills are added
/// only where the workspace has none of that name (existing ones are never overwritten).
async fn import(
    State(st): State<AppState>,
    m: Member,
    Json(req): Json<Import>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let bad = |msg: String| ApiError(StatusCode::BAD_REQUEST, msg);
    if req.format != FORMAT {
        return Err(bad(tr!(
            "Corvia 오피스 파일이 아닙니다 (format: {FORMAT})",
            "Not a Corvia office file (format: {FORMAT})",
            "Corvia のオフィスファイルではありません(format: {FORMAT})"
        )));
    }
    if req.agents.len() > 30 || req.skills.len() > 50 {
        return Err(bad(tr!(
            "팀원은 30명, 스킬은 50개까지 가져올 수 있습니다",
            "You can import up to 30 agents and 50 skills",
            "インポートできるのはエージェント30人、スキル50個までです"
        )));
    }
    let team = req
        .agents
        .into_iter()
        .map(|i| {
            validate(i).map_err(|e| {
                bad(tr!(
                    "팀원 오류: {e}",
                    "Agent error: {e}",
                    "エージェントのエラー: {e}"
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !team.iter().any(|a| a.name == "orchestrator") {
        return Err(bad(tr!(
            "orchestrator가 없는 팀입니다",
            "This team has no orchestrator",
            "このチームには orchestrator がいません"
        )));
    }
    for s in &req.skills {
        if !agents::slug_ok(&s.name, 64, "")
            || s.body.trim().is_empty()
            || s.body.chars().count() > 50_000
        {
            let n = &s.name;
            return Err(bad(tr!(
                "스킬 오류: {n}",
                "Skill error: {n}",
                "スキルのエラー: {n}"
            )));
        }
    }
    let base = check_name(&req.name)?;
    let mut tx = st.db.begin().await?;
    // a free name: "이름", "이름 (2)", ...
    let mut name = base.clone();
    for n in 2.. {
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM offices WHERE workspace_id = $1 AND name = $2)",
        )
        .bind(m.workspace_id)
        .bind(&name)
        .fetch_one(&mut *tx)
        .await?;
        if !taken {
            break;
        }
        name = format!("{base} ({n})");
    }
    let id = templates::create_office(&mut tx, m.workspace_id, &name, None, &team).await?;
    for s in &req.skills {
        sqlx::query(
            "INSERT INTO skills (workspace_id, name, description, body) VALUES ($1, $2, $3, $4)
             ON CONFLICT (workspace_id, name) DO NOTHING",
        )
        .bind(m.workspace_id)
        .bind(&s.name)
        .bind(s.description.chars().take(300).collect::<String>())
        .bind(s.body.trim())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "name": name }))))
}

#[derive(Serialize, sqlx::FromRow)]
struct Working {
    agent: String,
    task_id: Uuid,
    task: String,
    #[serde(skip)]
    live: Option<String>,
    #[serde(skip)]
    instruction: String,
    #[sqlx(skip)]
    activity: String,
    /// the orchestrator splitting up a task (no steps yet)
    #[sqlx(skip)]
    planning: bool,
}

/// One step of a run the office is showing, in order, so the view can act out hand-offs.
#[derive(Serialize, sqlx::FromRow)]
struct Step {
    run: Uuid,
    agent: String,
    done: bool,
    #[serde(skip)]
    review: bool,
    #[serde(skip)]
    head: Option<String>,
    /// a finished review step: "pass" or "reject" (sent back to the step before)
    #[sqlx(skip)]
    verdict: Option<&'static str>,
}

/// The newest line of a step's live text (a tool line or what it is writing).
fn activity_of(live: Option<&str>, instruction: &str) -> String {
    let line = live
        .and_then(|l| {
            l.lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("```"))
        })
        .unwrap_or(instruction);
    let cut: String = line.chars().take(90).collect();
    if cut.len() < line.len() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// Who in the office is working right now and on what, for the office view.
async fn activity(
    State(st): State<AppState>,
    m: Member,
    Path((_, office)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let office = resolve(&st.db, m.workspace_id, Some(office)).await?;
    let default = default_office(&st.db, m.workspace_id).await?;
    let team: Vec<Agent> = agents::load(&st.db, office)
        .await?
        .into_iter()
        .map(|a| a.agent)
        .collect();
    // steps running now in this office's tasks (tasks without an office belong to the default one)
    let mut working: Vec<Working> = sqlx::query_as(
        "SELECT s.agent_name AS agent, t.id AS task_id, t.body AS task, s.live, s.instruction
         FROM steps s JOIN runs r ON r.id = s.run_id JOIN tasks t ON t.id = r.task_id
         WHERE t.workspace_id = $1 AND COALESCE(t.office_id, $3) = $2
           AND r.status = 'running' AND s.status = 'running'
         ORDER BY s.started_at",
    )
    .bind(m.workspace_id)
    .bind(office)
    .bind(default)
    .fetch_all(&st.db)
    .await?;
    for w in &mut working {
        w.activity = activity_of(w.live.as_deref(), &w.instruction);
    }
    // a running run with no steps yet: the orchestrator is planning it
    let planning: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT t.id, t.body FROM runs r JOIN tasks t ON t.id = r.task_id
         WHERE t.workspace_id = $1 AND COALESCE(t.office_id, $3) = $2 AND r.status = 'running'
           AND NOT EXISTS (SELECT 1 FROM steps s WHERE s.run_id = r.id)",
    )
    .bind(m.workspace_id)
    .bind(office)
    .bind(default)
    .fetch_all(&st.db)
    .await?;
    working.extend(planning.into_iter().map(|(task_id, task)| Working {
        agent: "orchestrator".into(),
        task_id,
        task,
        live: None,
        instruction: String::new(),
        activity: tr!(
            "작업을 나누는 중",
            "Splitting up the task",
            "タスクを割り振っています"
        ),
        planning: true,
    }));
    let queued: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM runs r JOIN tasks t ON t.id = r.task_id
         WHERE t.workspace_id = $1 AND COALESCE(t.office_id, $3) = $2 AND r.status = 'queued'",
    )
    .bind(m.workspace_id)
    .bind(office)
    .bind(default)
    .fetch_one(&st.db)
    .await?;
    // the steps of running runs and of runs that just ended (so a last review's verdict is seen)
    let mut steps: Vec<Step> = sqlx::query_as(
        "SELECT r.id AS run, s.agent_name AS agent, s.status <> 'running' AS done,
                COALESCE((s.agent_snapshot ->> 'review')::boolean, false) AS review, left(s.output, 40) AS head
         FROM steps s JOIN runs r ON r.id = s.run_id JOIN tasks t ON t.id = r.task_id
         WHERE t.workspace_id = $1 AND COALESCE(t.office_id, $3) = $2
           AND (r.status = 'running' OR r.finished_at > now() - interval '20 seconds')
         ORDER BY r.created_at, s.idx",
    )
    .bind(m.workspace_id)
    .bind(office)
    .bind(default)
    .fetch_all(&st.db)
    .await?;
    for s in &mut steps {
        if s.review && s.done {
            s.verdict = s
                .head
                .as_deref()
                .map(|h| if passed(h) { "pass" } else { "reject" });
        }
    }
    Ok(Json(
        json!({ "agents": team, "working": working, "queued": queued, "steps": steps }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn activity_is_the_newest_line() {
        assert_eq!(
            super::activity_of(Some("▸ Read a.py\n▸ Edit a.py\n\n"), "x"),
            "▸ Edit a.py"
        );
        assert_eq!(super::activity_of(Some("```\n"), "지시"), "지시");
        assert_eq!(
            super::activity_of(None, &"가".repeat(100)).chars().count(),
            91
        );
    }
}
