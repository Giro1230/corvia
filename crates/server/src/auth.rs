//! Passwords (argon2), cookie sessions, and the extractors that guard routes.
use crate::{ApiError, AppState};
use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use axum::{
    extract::{FromRequestParts, Path},
    http::{header, request::Parts, StatusCode},
};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use uuid::Uuid;

pub const COOKIE: &str = "corvia_session";
pub const SESSION_DAYS: i32 = 30;

pub fn hash_password(pw: &str) -> String {
    Argon2::default()
        .hash_password(pw.as_bytes())
        .expect("argon2")
        .to_string()
}

/// Verifies against a dummy hash when the user does not exist, so timing doesn't reveal emails.
pub fn verify_password(pw: &str, hash: Option<&str>) -> bool {
    static DUMMY: LazyLock<String> = LazyLock::new(|| hash_password("dummy-password"));
    let h = PasswordHash::new(hash.unwrap_or(&DUMMY)).expect("stored hash");
    Argon2::default().verify_password(pw.as_bytes(), &h).is_ok() && hash.is_some()
}

pub(crate) fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// 244 random bits from two v4 UUIDs (OS RNG). Used for sessions and runner tokens.
pub(crate) fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Creates a session row, returns the Set-Cookie value.
pub async fn start_session(st: &AppState, user_id: Uuid) -> Result<String, ApiError> {
    let token = new_token();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, now() + make_interval(days => $3))")
        .bind(token_hash(&token))
        .bind(user_id)
        .bind(SESSION_DAYS)
        .execute(&st.db)
        .await?;
    let secure = if st.secure_cookie { "; Secure" } else { "" };
    Ok(format!(
        "{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{secure}",
        SESSION_DAYS * 86400
    ))
}

pub async fn end_session(st: &AppState, token: &str) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(token_hash(token))
        .execute(&st.db)
        .await?;
    Ok(())
}

pub fn clear_cookie() -> String {
    format!("{COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

pub fn session_token(parts: &Parts) -> Option<String> {
    parts
        .headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(&format!("{COOKIE}="))
                .map(str::to_string)
        })
        .filter(|t| !t.is_empty())
}

/// Logged-in user. Rejects with 401.
pub struct CurrentUser {
    pub id: Uuid,
    pub token: String,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let unauthorized = || {
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                &tr!(
                    "로그인이 필요합니다",
                    "Please log in",
                    "ログインしてください"
                ),
            )
        };
        let token = session_token(parts).ok_or_else(unauthorized)?;
        let id: Uuid = sqlx::query_scalar(
            "SELECT user_id FROM sessions WHERE token_hash = $1 AND expires_at > now()",
        )
        .bind(token_hash(&token))
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(unauthorized)?;
        Ok(Self { id, token })
    }
}

/// Logged-in user who belongs to the workspace in the path `/w/{workspace_id}/...`.
/// Every workspace-scoped handler takes this, so tenant checks can't be forgotten.
/// Non-members get 404 (not 403) so workspace ids can't be probed.
pub struct Member {
    pub workspace_id: Uuid,
    pub user_id: Uuid,
    pub role: String,
}

impl Member {
    /// Managing who is in the workspace is for owners.
    pub fn owner(&self) -> Result<(), ApiError> {
        if self.role == "owner" {
            Ok(())
        } else {
            Err(ApiError::new(
                StatusCode::FORBIDDEN,
                &tr!(
                    "워크스페이스 소유자만 할 수 있습니다",
                    "Only workspace owners can do this",
                    "ワークスペースのオーナーのみ実行できます"
                ),
            ))
        }
    }
}

impl FromRequestParts<AppState> for Member {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let user = CurrentUser::from_request_parts(parts, st).await?;
        let not_found = || {
            ApiError::new(
                StatusCode::NOT_FOUND,
                &tr!(
                    "워크스페이스를 찾을 수 없습니다",
                    "Workspace not found",
                    "ワークスペースが見つかりません"
                ),
            )
        };
        let Path(params): Path<std::collections::HashMap<String, String>> =
            Path::from_request_parts(parts, st)
                .await
                .map_err(|_| not_found())?;
        let workspace_id: Uuid = params
            .get("workspace_id")
            .and_then(|s| s.parse().ok())
            .ok_or_else(not_found)?;
        let role: String = sqlx::query_scalar(
            "SELECT role FROM memberships WHERE user_id = $1 AND workspace_id = $2",
        )
        .bind(user.id)
        .bind(workspace_id)
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(not_found)?;
        if let Some(a) = parts.extensions.get::<crate::audit::Actor>() {
            a.set(workspace_id, user.id);
        }
        Ok(Self {
            workspace_id,
            user_id: user.id,
            role,
        })
    }
}
