//! Audit log: one row per successful change request in a workspace (method + route + path
//! parameters, never the body), written by a layer so handlers don't each have to.
use crate::{auth::Member, ApiError, AppState};
use axum::{
    extract::{MatchedPath, Request, State},
    http::Method,
    middleware::Next,
    response::Response,
    routing::get,
    Json, Router,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new().route("/w/{workspace_id}/audit", get(list))
}

/// Left in the request by `record`; the `Member` extractor fills in who is acting where.
#[derive(Clone, Default)]
pub struct Actor(Arc<Mutex<Option<(Uuid, Uuid)>>>);

impl Actor {
    pub fn set(&self, workspace: Uuid, user: Uuid) {
        *self.0.lock().unwrap() = Some((workspace, user));
    }
}

/// Route layer: after a non-GET request that a workspace member made succeeds, log it.
pub async fn record(
    State(st): State<AppState>,
    path: Option<MatchedPath>,
    mut req: Request,
    next: Next,
) -> Response {
    if req.method() == Method::GET {
        return next.run(req).await;
    }
    let actor = Actor::default();
    req.extensions_mut().insert(actor.clone());
    let method = req.method().clone();
    let real = req.uri().path().to_string();
    let res = next.run(req).await;
    let who = *actor.0.lock().unwrap();
    if let (true, Some((ws, user)), Some(route)) = (res.status().is_success(), who, path) {
        let (action, params) = describe(&method, route.as_str(), &real);
        if UNLOGGED.contains(&action.as_str()) {
            return res;
        }
        // a failed log write doesn't undo the change already made; it is reported
        if let Err(e) = write(&st.db, ws, Some(user), &action, params).await {
            eprintln!("audit: {e}");
        }
    }
    res
}

/// Not logged: a POST that changes nothing (the import preview; saving is `POST /skills`), and
/// deleting the workspace, which takes its log with it.
const UNLOGGED: &[&str] = &["POST /skills/import", "DELETE "];

/// `POST /api/w/{workspace_id}/agents/{name}` + the real path → (`POST /agents/{name}`, {"name": ...}).
fn describe(method: &Method, route: &str, real: &str) -> (String, serde_json::Value) {
    let mut params = serde_json::Map::new();
    // from the end: inside `nest` the matched route and the URI may differ in the prefix
    for (r, p) in route.rsplit('/').zip(real.rsplit('/')) {
        if let Some(k) = r.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
            if k != "workspace_id" {
                params.insert(k.into(), p.into());
            }
        }
    }
    let short = route
        .split_once("/{workspace_id}")
        .map_or(route, |(_, rest)| rest);
    (format!("{method} {short}"), params.into())
}

pub async fn write(
    db: impl sqlx::PgExecutor<'_>,
    workspace: Uuid,
    actor: Option<Uuid>,
    action: &str,
    params: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log (workspace_id, actor, action, params) VALUES ($1, $2, $3, $4)",
    )
    .bind(workspace)
    .bind(actor)
    .bind(action)
    .bind(params)
    .execute(db)
    .await
    .map(|_| ())
}

#[derive(Serialize, sqlx::FromRow)]
struct Entry {
    id: i64,
    actor: Option<String>,
    action: String,
    params: serde_json::Value,
    at: f64,
}

/// Newest 200, owners only.
// ponytail: no paging or pruning; add a `before` cursor when a workspace outgrows 200 rows to read.
async fn list(State(st): State<AppState>, m: Member) -> Result<Json<Vec<Entry>>, ApiError> {
    m.owner()?;
    let rows = sqlx::query_as(
        "SELECT a.id, u.name AS actor, a.action, a.params, extract(epoch FROM a.at)::float8 AS at
         FROM audit_log a LEFT JOIN users u ON u.id = a.actor
         WHERE a.workspace_id = $1 ORDER BY a.id DESC LIMIT 200",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_route() {
        let (a, p) = describe(
            &Method::PUT,
            "/api/w/{workspace_id}/agents/{name}",
            "/api/w/abc/agents/reviewer",
        );
        assert_eq!(a, "PUT /agents/{name}");
        assert_eq!(p, serde_json::json!({ "name": "reviewer" }));
    }
}
