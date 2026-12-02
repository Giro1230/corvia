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
        .route("/me", get(me))
        .route("/w/{workspace_id}", get(workspace))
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
            "설정 토큰이 맞지 않습니다 (서버 로그의 first-run setup 줄 확인)",
        ));
    }
    let email = req.email.trim().to_lowercase();
    let (name, workspace) = (req.name.trim(), req.workspace.trim());
    if !email.contains('@') || name.is_empty() || workspace.is_empty() {
        return Err(bad("이메일, 이름, 워크스페이스 이름을 입력하세요"));
    }
    if req.password.chars().count() < 8 {
        return Err(bad("비밀번호는 8자 이상이어야 합니다"));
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
            "이미 설정이 끝난 서버입니다",
        ));
    }
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, name, password_hash) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&email)
    .bind(name)
    .bind(&hash)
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
            "이메일 또는 비밀번호가 맞지 않습니다",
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
            "로그인 시도가 너무 많습니다. 15분 뒤에 다시 시도하세요",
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
    workspaces: Vec<WorkspaceRow>,
}

async fn me(State(st): State<AppState>, user: CurrentUser) -> Result<Json<Me>, ApiError> {
    let (email, name): (String, String) =
        sqlx::query_as("SELECT email, name FROM users WHERE id = $1")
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
        workspaces,
    }))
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
