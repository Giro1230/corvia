use crate::{
    auth::{self, CurrentUser, Member},
    ApiError, AppState,
};
use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/setup", get(setup_status).post(setup))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me).patch(update_me).delete(delete_account))
        .route("/w/{workspace_id}", get(workspace).delete(delete_workspace))
}

#[derive(Serialize)]
struct SetupStatus {
    needs_setup: bool,
}

async fn setup_status(State(st): State<AppState>) -> Result<Json<SetupStatus>, ApiError> {
    let any: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&st.db)
        .await?;
    Ok(Json(SetupStatus { needs_setup: !any }))
}

#[derive(Deserialize)]
struct SetupReq {
    email: String,
    name: String,
    password: String,
    workspace: String,
    token: String,
}

fn bad(msg: &str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, msg)
}

fn with_cookie(cookie: String, body: impl IntoResponse) -> Response {
    ([(header::SET_COOKIE, cookie)], body).into_response()
}

/// First run only: creates the admin user and their workspace, then logs in.
async fn setup(
    State(st): State<AppState>,
    Json(req): Json<SetupReq>,
) -> Result<Response, ApiError> {
    // Compare digests so the check takes the same time however much matches.
    if Sha256::digest(req.token.trim()) != Sha256::digest(&*st.setup_token) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            &tr!("설정 토큰이 맞지 않습니다 (서버 로그의 first-run setup 줄 확인)", "Setup token doesn't match (see the first-run setup line in the server log)", "セットアップトークンが一致しません(サーバーログの first-run setup の行を確認してください)"),
        ));
    }
    let email = req.email.trim().to_lowercase();
    let (name, workspace) = (req.name.trim(), req.workspace.trim());
    if !email.contains('@') || name.is_empty() || workspace.is_empty() {
        return Err(bad(&tr!(
            "이메일, 이름, 워크스페이스 이름을 입력하세요",
            "Enter an email, name and workspace name",
            "メールアドレス、名前、ワークスペース名を入力してください"
        )));
    }
    if req.password.chars().count() < 8 {
        return Err(bad(&tr!(
            "비밀번호는 8자 이상이어야 합니다",
            "Password must be at least 8 characters",
            "パスワードは8文字以上にしてください"
        )));
    }
    let hash = auth::hash_password(&req.password);

    let mut tx = st.db.begin().await?;
    // Serialize concurrent setups so only the first one wins.
    sqlx::query("SELECT pg_advisory_xact_lock(1)")
        .execute(&mut *tx)
        .await?;
    let any: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&mut *tx)
        .await?;
    if any {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "이미 설정이 끝난 서버입니다",
                "This server is already set up",
                "このサーバーはすでにセットアップ済みです"
            ),
        ));
    }
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, name, password_hash, lang) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(&email)
    .bind(name)
    .bind(&hash)
    .bind(crate::i18n::lang().code())
    .fetch_one(&mut *tx)
    .await?;
    let ws_id: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ($1) RETURNING id")
        .bind(workspace)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO memberships (user_id, workspace_id, role) VALUES ($1, $2, 'owner')")
        .bind(user_id)
        .bind(ws_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::templates::seed(&st.db).await?;

    Ok(with_cookie(
        auth::start_session(&st, user_id).await?,
        StatusCode::CREATED,
    ))
}

#[derive(Deserialize)]
struct LoginReq {
    email: String,
    password: String,
}

/// Five tries for one account within 15 minutes, then it is locked out until they pass
/// (`Throttle`), so a password can't be guessed by trying many. Counted per account, not per IP:
/// behind a proxy every request has the proxy's address, and a forwarded-for header can be made
/// up. Only existing accounts are counted (a bounded table), which lets someone who tries six
/// times tell an existing email from an unknown one.
async fn login(
    State(st): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Response, ApiError> {
    let wrong = || {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            &tr!(
                "이메일 또는 비밀번호가 맞지 않습니다",
                "Wrong email or password",
                "メールアドレスまたはパスワードが正しくありません"
            ),
        )
    };
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE email = $1")
            .bind(req.email.trim().to_lowercase())
            .fetch_optional(&st.db)
            .await?;
    let key = row.as_ref().map(|r| r.0.to_string());
    if key.as_deref().is_some_and(|k| !st.logins.attempt(k)) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            &tr!(
                "로그인 시도가 너무 많습니다. 15분 뒤에 다시 시도하세요",
                "Too many login attempts. Try again in 15 minutes",
                "ログイン試行が多すぎます。15分後にもう一度お試しください"
            ),
        ));
    }
    if !auth::verify_password(&req.password, row.as_ref().map(|r| r.1.as_str())) {
        return Err(wrong());
    }
    st.logins.clear(key.as_deref().unwrap_or_default());
    Ok(with_cookie(
        auth::start_session(&st, row.unwrap().0).await?,
        StatusCode::NO_CONTENT,
    ))
}

async fn logout(State(st): State<AppState>, user: CurrentUser) -> Result<Response, ApiError> {
    auth::end_session(&st, &user.token).await?;
    Ok(with_cookie(auth::clear_cookie(), StatusCode::NO_CONTENT))
}

#[derive(Serialize, sqlx::FromRow)]
struct WorkspaceRow {
    id: Uuid,
    name: String,
    role: String,
}

#[derive(Serialize)]
struct Me {
    id: Uuid,
    email: String,
    name: String,
    /// the language picked on any device (null: never picked)
    lang: Option<String>,
    workspaces: Vec<WorkspaceRow>,
}

async fn me(State(st): State<AppState>, user: CurrentUser) -> Result<Json<Me>, ApiError> {
    let (email, name, lang): (String, String, Option<String>) =
        sqlx::query_as("SELECT email, name, lang FROM users WHERE id = $1")
            .bind(user.id)
            .fetch_one(&st.db)
            .await?;
    let workspaces = sqlx::query_as(
        "SELECT w.id, w.name, m.role FROM workspaces w JOIN memberships m ON m.workspace_id = w.id
         WHERE m.user_id = $1 ORDER BY w.created_at",
    )
    .bind(user.id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(Me {
        id: user.id,
        email,
        name,
        lang,
        workspaces,
    }))
}

#[derive(Deserialize)]
struct MeUpdate {
    lang: String,
}

async fn update_me(
    State(st): State<AppState>,
    user: CurrentUser,
    Json(req): Json<MeUpdate>,
) -> Result<StatusCode, ApiError> {
    if !matches!(req.lang.as_str(), "ko" | "en" | "ja") {
        return Err(bad(&tr!(
            "언어는 ko · en · ja 중 하나입니다",
            "Language must be ko, en or ja",
            "言語は ko・en・ja のいずれかです"
        )));
    }
    sqlx::query("UPDATE users SET lang = $2 WHERE id = $1")
        .bind(user.id)
        .bind(&req.lang)
        .execute(&st.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn workspace(State(st): State<AppState>, m: Member) -> Result<Json<WorkspaceRow>, ApiError> {
    let name: String = sqlx::query_scalar("SELECT name FROM workspaces WHERE id = $1")
        .bind(m.workspace_id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(WorkspaceRow {
        id: m.workspace_id,
        name,
        role: m.role,
    }))
}

#[derive(Deserialize)]
struct Confirm {
    #[serde(default)]
    password: String,
    #[serde(default)]
    name: String,
}

/// Owners delete the workspace and everything in it (teams, tasks, runs, skills, runners, log).
/// The body must carry the workspace's name, so it isn't done by a stray request.
async fn delete_workspace(
    State(st): State<AppState>,
    m: Member,
    Json(req): Json<Confirm>,
) -> Result<StatusCode, ApiError> {
    m.owner()?;
    let mut tx = st.db.begin().await?;
    let runners: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM runners WHERE workspace_id = $1")
        .bind(m.workspace_id)
        .fetch_all(&mut *tx)
        .await?;
    let n = sqlx::query("DELETE FROM workspaces WHERE id = $1 AND name = $2")
        .bind(m.workspace_id)
        .bind(req.name.trim())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            &tr!(
                "워크스페이스 이름이 맞지 않습니다",
                "Workspace name doesn't match",
                "ワークスペース名が一致しません"
            ),
        ));
    }
    tx.commit().await?;
    for r in runners {
        st.hub.kick(r);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Delete your own account, after the password. Workspaces where you are the only member go with
/// it; one where you are the only owner but others remain must get another owner first (409).
/// What you did stays in the workspaces you leave, without your name; runners you paired go.
async fn delete_account(
    State(st): State<AppState>,
    user: CurrentUser,
    Json(req): Json<Confirm>,
) -> Result<Response, ApiError> {
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&st.db)
        .await?;
    let key = user.id.to_string();
    if !st.logins.attempt(&key) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            &tr!(
                "비밀번호 시도가 너무 많습니다. 15분 뒤에 다시 시도하세요",
                "Too many password attempts. Try again in 15 minutes",
                "パスワードの試行が多すぎます。15分後にもう一度お試しください"
            ),
        ));
    }
    if !auth::verify_password(&req.password, Some(&hash)) {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            &tr!(
                "비밀번호가 맞지 않습니다",
                "Wrong password",
                "パスワードが正しくありません"
            ),
        ));
    }
    st.logins.clear(&key);
    let mut tx = st.db.begin().await?;
    // Lock the owner rows of every workspace I own, as removing a member does (`not_last_owner`),
    // so two owners deleting their accounts at once can't each count on the other staying.
    sqlx::query(
        "SELECT 1 FROM memberships WHERE role = 'owner' AND workspace_id IN
            (SELECT workspace_id FROM memberships WHERE user_id = $1 AND role = 'owner')
         ORDER BY workspace_id, user_id FOR UPDATE",
    )
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    // workspaces where I am the last owner (read after the lock, so it sees the other's commit)
    let sole: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT w.id, w.name, (SELECT count(*) FROM memberships x WHERE x.workspace_id = w.id AND x.user_id <> $1)
         FROM memberships m JOIN workspaces w ON w.id = m.workspace_id
         WHERE m.user_id = $1 AND m.role = 'owner'
           AND NOT EXISTS (SELECT 1 FROM memberships o WHERE o.workspace_id = w.id AND o.role = 'owner' AND o.user_id <> $1)
         FOR UPDATE OF w",
    )
    .bind(user.id)
    .fetch_all(&mut *tx)
    .await?;
    let shared: Vec<&str> = sole
        .iter()
        .filter(|w| w.2 > 0)
        .map(|w| w.1.as_str())
        .collect();
    if !shared.is_empty() {
        return Err(ApiError(StatusCode::CONFLICT, {
            let ws = shared.join(", ");
            tr!(
                    "다른 멤버가 있는 워크스페이스의 마지막 소유자입니다: {ws}. 다른 사람을 소유자로 정하거나 워크스페이스를 지운 뒤 다시 하세요",
                    "You're the last owner of workspaces that have other members: {ws}. Make someone else an owner or delete the workspace, then try again",
                    "他のメンバーがいるワークスペースの最後のオーナーです: {ws}。他の人をオーナーにするか、ワークスペースを削除してからもう一度お試しください"
                )
        }));
    }
    let alone: Vec<Uuid> = sole.iter().map(|w| w.0).collect();
    let runners: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM runners WHERE created_by = $1 OR workspace_id = ANY($2)",
    )
    .bind(user.id)
    .bind(&alone)
    .fetch_all(&mut *tx)
    .await?;
    crate::work::drop_runners(&mut tx, &runners).await?;
    sqlx::query("DELETE FROM workspaces WHERE id = ANY($1)")
        .bind(&alone)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    for r in runners {
        st.hub.kick(r);
    }
    Ok(with_cookie(auth::clear_cookie(), StatusCode::NO_CONTENT))
}
