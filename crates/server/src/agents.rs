//! Team editing: agents CRUD within an office (`?office=<id>`, default office if absent).
use crate::{auth::Member, offices, ApiError, AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use corvia_core::agent::Agent;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const CLIS: [&str; 3] = ["claude", "codex", "agy"];
const ORCHESTRATOR: &str = "orchestrator";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/w/{workspace_id}/agents", get(list).post(create))
        .route(
            "/w/{workspace_id}/agents/{name}",
            get(one).put(update).delete(remove),
        )
        .route("/w/{workspace_id}/agents/{name}/versions", get(versions))
        .route(
            "/w/{workspace_id}/agents/{name}/versions/{version}/restore",
            post(restore),
        )
}

#[derive(Serialize)]
pub struct AgentOut {
    #[serde(flatten)]
    pub agent: Agent,
    pub version: i32,
}

#[derive(sqlx::FromRow)]
struct Row {
    name: String,
    description: String,
    cli: String,
    model: Option<String>,
    skills: Vec<String>,
    timeout_secs: Option<i32>,
    persona: String,
    review: bool,
    character: Option<String>,
    version: i32,
}

impl From<Row> for AgentOut {
    fn from(r: Row) -> Self {
        let agent = Agent {
            name: r.name,
            cli: r.cli,
            model: r.model,
            description: r.description,
            skills: r.skills,
            timeout_secs: r.timeout_secs.map(|t| t as u64),
            persona: r.persona,
            review: r.review,
            character: r.character,
        };
        AgentOut {
            agent,
            version: r.version,
        }
    }
}

/// An office's team, orchestrator first. Also what gets dispatched to runners.
pub async fn load(db: &sqlx::PgPool, office_id: Uuid) -> Result<Vec<AgentOut>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT name, description, cli, model, skills, timeout_secs, persona, review, character, version
         FROM agents WHERE office_id = $1 ORDER BY name = 'orchestrator' DESC, name",
    )
    .bind(office_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(AgentOut::from).collect())
}

#[derive(Deserialize)]
struct OfficeQ {
    office: Option<Uuid>,
}

async fn list(
    State(st): State<AppState>,
    m: Member,
    Query(q): Query<OfficeQ>,
) -> Result<Json<Vec<AgentOut>>, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    Ok(Json(load(&st.db, office).await?))
}

fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        &tr!(
            "에이전트를 찾을 수 없습니다",
            "Agent not found",
            "エージェントが見つかりません"
        ),
    )
}

async fn one(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
    Query(q): Query<OfficeQ>,
) -> Result<Json<AgentOut>, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    let row: Row = sqlx::query_as(
        "SELECT name, description, cli, model, skills, timeout_secs, persona, review, character, version
         FROM agents WHERE office_id = $1 AND name = $2",
    )
    .bind(office)
    .bind(&name)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(not_found)?;
    Ok(Json(row.into()))
}

/// An agent as the API and office exports carry it.
#[derive(Deserialize)]
pub(crate) struct Input {
    name: String,
    #[serde(default)]
    description: String,
    cli: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    timeout_secs: Option<u64>,
    persona: String,
    #[serde(default)]
    review: bool,
    #[serde(default)]
    character: Option<String>,
}

pub(crate) fn slug_ok(s: &str, max: usize, extra: &str) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c) || extra.contains(c)
        })
}

/// A model name goes into a CLI argument: plain characters, never an option.
pub(crate) fn model_ok(m: &str) -> bool {
    m.len() <= 64
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c))
        && !m.starts_with('-')
}

/// Normalizes and checks an agent. Values end up in CLI arguments, so they are strict.
pub(crate) fn validate(i: Input) -> Result<Agent, String> {
    let name = i.name.trim().to_string();
    if !slug_ok(&name, 32, "") {
        return Err(tr!(
            "이름은 영문 소문자 · 숫자 · - · _ 로 32자 이내",
            "Name must be up to 32 lowercase letters, digits, - or _",
            "名前は英小文字・数字・-・_ で32文字以内にしてください"
        ));
    }
    if !CLIS.contains(&i.cli.as_str()) {
        let clis = CLIS.join(", ");
        return Err(tr!(
            "CLI는 {clis} 중 하나",
            "CLI must be one of {clis}",
            "CLIは {clis} のいずれかにしてください"
        ));
    }
    let model = i
        .model
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty());
    if model.as_deref().is_some_and(|m| !model_ok(m)) {
        return Err(tr!(
            "모델 이름에 쓸 수 없는 문자가 있습니다",
            "Model name has characters that aren't allowed",
            "モデル名に使えない文字が含まれています"
        ));
    }
    let mut skills: Vec<String> = i
        .skills
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    skills.sort();
    skills.dedup();
    if skills.len() > 20 || skills.iter().any(|s| !slug_ok(s, 64, ".:")) {
        return Err(tr!(
            "스킬 이름이 올바르지 않습니다 (최대 20개)",
            "Invalid skill names (up to 20)",
            "スキル名が正しくありません(最大20個)"
        ));
    }
    if i.timeout_secs.is_some_and(|t| !(10..=3600).contains(&t)) {
        return Err(tr!(
            "타임아웃은 10~3600초",
            "Timeout must be 10–3600 seconds",
            "タイムアウトは10〜3600秒にしてください"
        ));
    }
    let persona = i.persona.trim().to_string();
    if persona.is_empty() || persona.chars().count() > 20_000 {
        return Err(tr!(
            "페르소나는 1~20000자",
            "Persona must be 1–20000 characters",
            "ペルソナは1〜20000文字にしてください"
        ));
    }
    let description = i.description.trim().to_string();
    if description.chars().count() > 200 {
        return Err(tr!(
            "설명은 200자 이내",
            "Description must be 200 characters or fewer",
            "説明は200文字以内にしてください"
        ));
    }
    // only the web reads it, but it is stored and shown: keep it to simple pairs
    let character = i
        .character
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());
    if character.as_ref().is_some_and(|c| {
        c.len() > 200
            || !c
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || "_=:. -".contains(ch))
    }) {
        return Err(tr!(
            "캐릭터 설정이 올바르지 않습니다",
            "Invalid character settings",
            "キャラクター設定が正しくありません"
        ));
    }
    Ok(Agent {
        name,
        cli: i.cli,
        model,
        description,
        skills,
        timeout_secs: i.timeout_secs,
        persona,
        review: i.review,
        character,
    })
}

fn bad(msg: String) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg)
}

async fn create(
    State(st): State<AppState>,
    m: Member,
    Query(q): Query<OfficeQ>,
    Json(i): Json<Input>,
) -> Result<(StatusCode, Json<AgentOut>), ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    let a = validate(i).map_err(bad)?;
    let res = sqlx::query(
        "INSERT INTO agents (workspace_id, office_id, name, description, cli, model, skills, timeout_secs, persona, review, character)
         VALUES ($1, $10, $2, $3, $4, $5, $6, $7, $8, $9, $11)",
    )
    .bind(m.workspace_id)
    .bind(&a.name)
    .bind(&a.description)
    .bind(&a.cli)
    .bind(&a.model)
    .bind(&a.skills)
    .bind(a.timeout_secs.map(|t| t as i32))
    .bind(&a.persona)
    .bind(a.review)
    .bind(office)
    .bind(&a.character)
    .execute(&st.db)
    .await;
    match res {
        Err(e) if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") => {
            Err(ApiError::new(
                StatusCode::CONFLICT,
                &tr!(
                    "같은 이름의 에이전트가 이미 있습니다",
                    "An agent with this name already exists",
                    "同じ名前のエージェントがすでにあります"
                ),
            ))
        }
        r => {
            r?;
            Ok((
                StatusCode::CREATED,
                Json(AgentOut {
                    agent: a,
                    version: 1,
                }),
            ))
        }
    }
}

/// The name in the path identifies the agent; renaming isn't supported (delete + create).
async fn update(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
    Query(q): Query<OfficeQ>,
    Json(mut i): Json<Input>,
) -> Result<Json<AgentOut>, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    i.name = name;
    let a = validate(i).map_err(bad)?;
    let version: i32 = sqlx::query_scalar(
        "UPDATE agents SET description = $3, cli = $4, model = $5, skills = $6, timeout_secs = $7, persona = $8,
                review = $9, character = $10, version = version + 1, updated_at = now()
         WHERE office_id = $1 AND name = $2 RETURNING version",
    )
    .bind(office)
    .bind(&a.name)
    .bind(&a.description)
    .bind(&a.cli)
    .bind(&a.model)
    .bind(&a.skills)
    .bind(a.timeout_secs.map(|t| t as i32))
    .bind(&a.persona)
    .bind(a.review)
    .bind(&a.character)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(not_found)?;
    Ok(Json(AgentOut { agent: a, version }))
}

async fn remove(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
    Query(q): Query<OfficeQ>,
) -> Result<StatusCode, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    if name == ORCHESTRATOR {
        return Err(bad(tr!(
            "orchestrator는 작업 분배에 필요해서 삭제할 수 없습니다",
            "The orchestrator can't be deleted; it assigns the tasks",
            "orchestratorはタスクの割り振りに必要なため削除できません"
        )));
    }
    let n = sqlx::query("DELETE FROM agents WHERE office_id = $1 AND name = $2")
        .bind(office)
        .bind(&name)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// One saved version (migration 0011 records them on every write).
#[derive(Serialize, sqlx::FromRow)]
struct Version {
    version: i32,
    /// when it was saved (unix seconds)
    at: f64,
    agent: serde_json::Value,
}

/// The agent's saved versions, newest first.
// ponytail: newest 50; page when someone keeps more history than that.
async fn versions(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
    Query(q): Query<OfficeQ>,
) -> Result<Json<Vec<Version>>, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    let list: Vec<Version> = sqlx::query_as(
        "SELECT v.version, extract(epoch FROM v.created_at)::float8 AS at, v.config AS agent
         FROM agent_versions v JOIN agents a ON a.id = v.agent_id
         WHERE a.office_id = $1 AND a.name = $2 ORDER BY v.version DESC LIMIT 50",
    )
    .bind(office)
    .bind(&name)
    .fetch_all(&st.db)
    .await?;
    if list.is_empty() {
        return Err(not_found()); // an agent always has at least the version it was made with
    }
    Ok(Json(list))
}

/// Saves an old version's settings as a new version (the history keeps everything).
async fn restore(
    State(st): State<AppState>,
    m: Member,
    Path((ws, name, version)): Path<(Uuid, String, i32)>,
    Query(q): Query<OfficeQ>,
) -> Result<Json<AgentOut>, ApiError> {
    let office = offices::resolve(&st.db, m.workspace_id, q.office).await?;
    // the stored settings passed validation when they were saved
    let n = sqlx::query(
        "UPDATE agents a SET description = v.config->>'description', cli = v.config->>'cli',
                model = v.config->>'model', skills = ARRAY(SELECT jsonb_array_elements_text(v.config->'skills')),
                timeout_secs = (v.config->>'timeout_secs')::int, persona = v.config->>'persona',
                review = COALESCE((v.config->>'review')::boolean, false), character = v.config->>'character',
                version = a.version + 1, updated_at = now()
         FROM agent_versions v
         WHERE v.agent_id = a.id AND v.version = $3 AND a.office_id = $1 AND a.name = $2",
    )
    .bind(office)
    .bind(&name)
    .bind(version)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            &tr!(
                "그 버전을 찾을 수 없습니다",
                "Version not found",
                "そのバージョンが見つかりません"
            ),
        ));
    }
    one(State(st), m, Path((ws, name)), Query(q)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, cli: &str, model: Option<&str>) -> Input {
        Input {
            name: name.into(),
            description: "d".into(),
            cli: cli.into(),
            model: model.map(Into::into),
            skills: vec![" b ".into(), "a".into(), "a".into(), "".into()],
            timeout_secs: None,
            persona: " p ".into(),
            review: false,
            character: None,
        }
    }

    #[test]
    fn validation() {
        let a = validate(input(" qa-bot ", "codex", Some(" gpt-6 "))).unwrap();
        assert_eq!(
            (a.name.as_str(), a.model.as_deref(), a.persona.as_str()),
            ("qa-bot", Some("gpt-6"), "p")
        );
        assert_eq!(a.skills, ["a", "b"]);
        assert_eq!(
            validate(input("x", "claude", Some(""))).unwrap().model,
            None
        );

        assert!(validate(input("Bad Name", "claude", None)).is_err());
        assert!(validate(input("../x", "claude", None)).is_err());
        assert!(validate(input("x", "bash", None)).is_err());
        assert!(validate(input("x", "claude", Some("--dangerously-skip-permissions"))).is_err());
        assert!(validate(input("x", "claude", Some("a b"))).is_err());
        let mut i = input("x", "claude", None);
        i.timeout_secs = Some(5);
        assert!(validate(i).is_err());

        let mut i = input("x", "claude", None);
        i.character = Some(" body=female hair=bob:black ".into());
        assert_eq!(
            validate(i).unwrap().character.as_deref(),
            Some("body=female hair=bob:black")
        );
        let mut i = input("x", "claude", None);
        i.character = Some("body=<script>".into());
        assert!(validate(i).is_err());
    }
}
