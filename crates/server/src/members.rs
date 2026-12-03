//! Team workspaces (R-6): who is in a workspace, their role, and invite links.
//! Owners invite, change roles and remove people; anyone can leave. A workspace keeps at least
//! one owner. An invite link works once, for seven days; only its hash is stored.
use crate::{
    auth::{self, CurrentUser, Member},
    ApiError, AppState,
};
use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/w/{workspace_id}/members", get(list))
        .route(
            "/w/{workspace_id}/members/{user_id}",
            put(set_role).delete(remove),
        )
        .route("/w/{workspace_id}/invites", get(invites).post(invite))
        .route("/w/{workspace_id}/invites/{id}", delete(cancel))
        .route("/invites/{token}", get(peek))
        .route("/invites/{token}/join", post(join))
        .route("/invites/{token}/signup", post(signup))
}

const ROLES: [&str; 2] = ["owner", "member"];

#[derive(Serialize, sqlx::FromRow)]
struct MemberRow {
    id: Uuid,
    name: String,
    email: String,
    role: String,
    joined_at: f64,
}

async fn list(State(st): State<AppState>, m: Member) -> Result<Json<Vec<MemberRow>>, ApiError> {
    let rows = sqlx::query_as(
        "SELECT u.id, u.name, u.email, ms.role, extract(epoch FROM ms.joined_at)::float8 AS joined_at
         FROM memberships ms JOIN users u ON u.id = ms.user_id
         WHERE ms.workspace_id = $1 ORDER BY ms.role = 'owner' DESC, u.name",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

fn bad(msg: &str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, msg)
}

/// Locks the workspace's owners and errors if `user` is the only one (so they can't step down or go).
async fn not_last_owner(
    tx: &mut sqlx::PgConnection,
    workspace: Uuid,
    user: Uuid,
) -> Result<(), ApiError> {
    let owners: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM memberships WHERE workspace_id = $1 AND role = 'owner' FOR UPDATE",
    )
    .bind(workspace)
    .fetch_all(&mut *tx)
    .await?;
    if owners == [user] {
        return Err(bad(&tr!(
            "소유자가 한 명뿐입니다. 다른 사람을 소유자로 바꾼 뒤에 하세요",
            "You're the only owner. Make someone else an owner first",
            "オーナーが1人だけです。先に他の人をオーナーにしてください"
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
struct RoleReq {
    role: String,
}

async fn set_role(
    State(st): State<AppState>,
    m: Member,
    Path((_, user)): Path<(Uuid, Uuid)>,
    Json(req): Json<RoleReq>,
) -> Result<StatusCode, ApiError> {
    m.owner()?;
    if !ROLES.contains(&req.role.as_str()) {
        return Err(bad(&tr!(
            "역할은 owner 또는 member",
            "Role must be owner or member",
            "役割は owner または member にしてください"
        )));
    }
    let mut tx = st.db.begin().await?;
    if req.role != "owner" {
        not_last_owner(&mut tx, m.workspace_id, user).await?;
    }
    let n =
        sqlx::query("UPDATE memberships SET role = $3 WHERE workspace_id = $1 AND user_id = $2")
            .bind(m.workspace_id)
            .bind(user)
            .bind(&req.role)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if n == 0 {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            &tr!(
                "멤버를 찾을 수 없습니다",
                "Member not found",
                "メンバーが見つかりません"
            ),
        ));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Owners remove anyone; anyone removes themselves (leaves).
async fn remove(
    State(st): State<AppState>,
    m: Member,
    Path((_, user)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    if user != m.user_id {
        m.owner()?;
    }
    let mut tx = st.db.begin().await?;
    not_last_owner(&mut tx, m.workspace_id, user).await?;
    let n = sqlx::query("DELETE FROM memberships WHERE workspace_id = $1 AND user_id = $2")
        .bind(m.workspace_id)
        .bind(user)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            &tr!(
                "멤버를 찾을 수 없습니다",
                "Member not found",
                "メンバーが見つかりません"
            ),
        ));
    }
    // runners they paired stop getting this workspace's work; so do their pairing codes
    sqlx::query("DELETE FROM pairing_codes WHERE workspace_id = $1 AND created_by = $2")
        .bind(m.workspace_id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    let runners: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM runners WHERE workspace_id = $1 AND created_by = $2")
            .bind(m.workspace_id)
            .bind(user)
            .fetch_all(&mut *tx)
            .await?;
    crate::work::drop_runners(&mut tx, &runners).await?;
    tx.commit().await?;
    for r in runners {
        st.hub.kick(r);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct InviteRow {
    id: Uuid,
    role: String,
    created_by: Option<String>,
    expires_at: f64,
}

/// An invite works only while whoever made it is still an owner here.
macro_rules! creator_owns {
    () => {
        "EXISTS (SELECT 1 FROM memberships o WHERE o.user_id = i.created_by
                 AND o.workspace_id = i.workspace_id AND o.role = 'owner')"
    };
}

/// Invites not used yet and not expired.
async fn invites(State(st): State<AppState>, m: Member) -> Result<Json<Vec<InviteRow>>, ApiError> {
    m.owner()?;
    let rows = sqlx::query_as(concat!(
        "SELECT i.id, i.role, u.name AS created_by, extract(epoch FROM i.expires_at)::float8 AS expires_at
         FROM invites i LEFT JOIN users u ON u.id = i.created_by
         WHERE i.workspace_id = $1 AND i.used_at IS NULL AND i.expires_at > now() AND ", creator_owns!(), "
         ORDER BY i.created_at DESC"
    ))
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

/// A new invite link. The token is shown once, in this response.
async fn invite(
    State(st): State<AppState>,
    m: Member,
    Json(req): Json<RoleReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    m.owner()?;
    if !ROLES.contains(&req.role.as_str()) {
        return Err(bad(&tr!(
            "역할은 owner 또는 member",
            "Role must be owner or member",
            "役割は owner または member にしてください"
        )));
    }
    let token = auth::new_token();
    sqlx::query(
        "INSERT INTO invites (token_hash, workspace_id, role, created_by) VALUES ($1, $2, $3, $4)",
    )
    .bind(auth::token_hash(&token))
    .bind(m.workspace_id)
    .bind(&req.role)
    .bind(m.user_id)
    .execute(&st.db)
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "token": token }))))
}

async fn cancel(
    State(st): State<AppState>,
    m: Member,
    Path((_, id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    m.owner()?;
    sqlx::query("DELETE FROM invites WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(m.workspace_id)
        .execute(&st.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn gone() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        &tr!(
            "초대 링크가 없거나, 이미 쓰였거나, 기한이 지났습니다",
            "This invite link doesn't exist, was already used, or has expired",
            "招待リンクが存在しないか、使用済みか、期限切れです"
        ),
    )
}

/// What an invite is for, before accepting it (no login needed: the link is the secret).
async fn peek(
    State(st): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let (workspace, role): (String, String) = sqlx::query_as(concat!(
        "SELECT w.name, i.role FROM invites i JOIN workspaces w ON w.id = i.workspace_id
         WHERE i.token_hash = $1 AND i.used_at IS NULL AND i.expires_at > now() AND ",
        creator_owns!()
    ))
    .bind(auth::token_hash(&token))
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(gone)?;
    Ok(Json(json!({ "workspace": workspace, "role": role })))
}

/// Uses up the invite (once, atomically) and adds `user`. Joining a workspace you are in keeps your role.
async fn accept(tx: &mut sqlx::PgConnection, token: &str, user: Uuid) -> Result<Uuid, ApiError> {
    let (workspace, role): (Uuid, String) = sqlx::query_as(concat!(
        "UPDATE invites i SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() AND ",
        creator_owns!(),
        "
         RETURNING workspace_id, role"
    ))
    .bind(auth::token_hash(token))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(gone)?;
    sqlx::query(
        "INSERT INTO memberships (user_id, workspace_id, role) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(user)
    .bind(workspace)
    .bind(&role)
    .execute(&mut *tx)
    .await?;
    crate::audit::write(
        &mut *tx,
        workspace,
        Some(user),
        "join",
        serde_json::json!({ "role": role }),
    )
    .await?;
    Ok(workspace)
}

/// Accept as the logged-in user.
async fn join(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(token): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut tx = st.db.begin().await?;
    let workspace = accept(&mut tx, &token, user.id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "workspace_id": workspace })))
}

#[derive(Deserialize)]
struct SignupReq {
    email: String,
    name: String,
    password: String,
}

/// Accept with a new account, then log in.
async fn signup(
    State(st): State<AppState>,
    Path(token): Path<String>,
    Json(req): Json<SignupReq>,
) -> Result<Response, ApiError> {
    let email = req.email.trim().to_lowercase();
    let name = req.name.trim();
    if !email.contains('@') || email.len() > 254 || name.is_empty() || name.chars().count() > 100 {
        return Err(bad(&tr!(
            "이메일과 이름을 입력하세요",
            "Enter an email and name",
            "メールアドレスと名前を入力してください"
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
    let user: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO users (email, name, password_hash, lang) VALUES ($1, $2, $3, $4)
         ON CONFLICT (email) DO NOTHING RETURNING id",
    )
    .bind(&email)
    .bind(name)
    .bind(&hash)
    .bind(crate::i18n::lang().code())
    .fetch_optional(&mut *tx)
    .await?;
    let user = user.ok_or_else(|| {
        ApiError::new(
            StatusCode::CONFLICT,
            &tr!(
                "이미 있는 계정입니다. 로그인한 뒤 링크를 다시 여세요",
                "This account already exists. Log in, then open the link again",
                "このアカウントはすでに存在します。ログインしてからリンクを開き直してください"
            ),
        )
    })?;
    accept(&mut tx, &token, user).await?;
    tx.commit().await?;
    let cookie = auth::start_session(&st, user).await?;
    Ok(([(header::SET_COOKIE, cookie)], StatusCode::CREATED).into_response())
}
