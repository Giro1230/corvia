//! Crew server: REST API + static web. AGPL-3.0-only.
mod agents;
mod api;
mod auth;
mod hub;
mod offices;
mod skills;
mod templates;
mod work;

use axum::http::{header, HeaderValue};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Router,
};
use sqlx::PgPool;
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

/// Same-origin only. Agent output is untrusted text: even if markup slipped through,
/// the browser loads no outside scripts, images or connections.
const CSP: &str = "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; \
                   connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub secure_cookie: bool,
    /// One-time secret required by first-run setup, so whoever reaches an
    /// un-set-up server first can't claim admin. Printed to the server log.
    pub setup_token: std::sync::Arc<str>,
    /// Runners connected to this server process.
    pub hub: std::sync::Arc<hub::Hub>,
    /// Failed logins per email (`api::login`).
    pub logins: std::sync::Arc<Throttle>,
}

/// Login attempts per key: `MAX` within `WINDOW` (from the first) shuts the key out until the
/// window ends; a success clears it. Holds at most `CAP` keys (see `attempt`).
// ponytail: in memory, one server process; a restart forgets it. Move to the DB with several processes.
#[derive(Default)]
pub struct Throttle(std::sync::Mutex<std::collections::HashMap<String, (u32, std::time::Instant)>>);

impl Throttle {
    pub const MAX: u32 = 5;
    pub const WINDOW: std::time::Duration = std::time::Duration::from_secs(15 * 60);
    const CAP: usize = 10_000;

    /// Takes one attempt for `key`, or false when they are used up. Taken before the password
    /// is checked and under one lock, so requests sent in parallel can't get past `MAX`.
    pub fn attempt(&self, key: &str) -> bool {
        let now = std::time::Instant::now();
        let mut m = self.0.lock().unwrap();
        if m.len() >= Self::CAP && !m.contains_key(key) {
            m.retain(|_, (_, since)| since.elapsed() < Self::WINDOW);
            if m.len() >= Self::CAP {
                // make room by dropping the key with the fewest attempts, never a locked one:
                // filling the map must not reset someone's lockout. All locked → refuse the newcomer.
                let (k, n) = m
                    .iter()
                    .min_by_key(|(_, (n, _))| *n)
                    .map(|(k, (n, _))| (k.clone(), *n))
                    .unwrap();
                if n >= Self::MAX {
                    return false;
                }
                m.remove(&k);
            }
        }
        let e = m.entry(key.to_string()).or_insert((0, now));
        if e.1.elapsed() >= Self::WINDOW {
            *e = (0, now);
        }
        if e.0 >= Self::MAX {
            return false;
        }
        e.0 += 1;
        true
    }

    pub fn clear(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
    }
}

#[cfg(test)]
mod throttle_tests {
    use super::Throttle;

    #[test]
    fn attempts_and_cap() {
        let t = Throttle::default();
        assert!((0..Throttle::MAX).all(|_| t.attempt("a")));
        assert!(!t.attempt("a") && t.attempt("b"));
        t.clear("a");
        assert!(t.attempt("a"));
        // a full map never drops a locked key
        for _ in 1..Throttle::MAX {
            t.attempt("a");
        }
        for i in 0..Throttle::CAP {
            t.attempt(&i.to_string());
        }
        assert!(t.0.lock().unwrap().len() <= Throttle::CAP);
        assert!(!t.attempt("a"));
    }
}

impl AppState {
    pub fn new(db: PgPool, secure_cookie: bool, setup_token: std::sync::Arc<str>) -> Self {
        Self {
            db,
            secure_cookie,
            setup_token,
            hub: Default::default(),
            logins: Default::default(),
        }
    }
}

/// `CREW_SETUP_TOKEN` if given, else random.
pub fn setup_token(from_env: Option<String>) -> std::sync::Arc<str> {
    from_env
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string())
        .into()
}

pub async fn needs_setup(db: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)")
        .fetch_one(db)
        .await
}

pub fn app(state: AppState, web_dir: &str) -> Router {
    let spa = ServeDir::new(web_dir).fallback(ServeFile::new(format!("{web_dir}/index.html")));
    Router::new()
        .nest(
            "/api",
            api::routes()
                .merge(work::routes())
                .merge(agents::routes())
                .merge(skills::routes())
                .merge(offices::routes()),
        )
        .fallback_service(spa)
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .with_state(state)
}

/// Run on server start: migrations, default teams, and fail runs a previous process left running.
// ponytail: one server process owns all runner connections; several processes need a shared hub.
pub async fn prepare(db: &PgPool) -> Result<(), String> {
    sqlx::migrate!("./migrations")
        .run(db)
        .await
        .map_err(|e| format!("migrate: {e}"))?;
    templates::seed(db)
        .await
        .map_err(|e| format!("seed: {e}"))?;
    hub::fail_running(db, None, "server restarted")
        .await
        .map_err(|e| format!("runs: {e}"))
}

/// Error returned by handlers: status + message as JSON `{ "error": ... }`.
#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

impl ApiError {
    pub fn new(code: StatusCode, msg: &str) -> Self {
        Self(code, msg.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, axum::Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        eprintln!("db error: {e}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "서버 오류가 발생했습니다",
        )
    }
}
