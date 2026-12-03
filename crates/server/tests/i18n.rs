//! Needs Postgres: DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia (docker compose up -d db)
mod common;
use axum::{body::Body, http::Request, Router};
use common::setup_admin;
use corvia_server::{app, AppState};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

async fn call_in(
    app: &Router,
    lang: Option<&str>,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Value,
) -> (u16, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(l) = lang {
        req = req.header("accept-language", l);
    }
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test(migrations = "./migrations")]
async fn errors_follow_accept_language(db: PgPool) {
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, ws) = setup_admin(&router, "t").await;

    let wrong = json!({"email": "a@x.io", "password": "nope nope"});
    for (lang, want) in [
        (None, "이메일 또는 비밀번호가 맞지 않습니다"),
        (
            Some("ja,en;q=0.8"),
            "メールアドレスまたはパスワードが正しくありません",
        ),
        (Some("en-US"), "Wrong email or password"),
    ] {
        let (status, body) =
            call_in(&router, lang, "POST", "/api/login", None, wrong.clone()).await;
        assert_eq!((status, body["error"].as_str()), (401, Some(want)));
    }

    // a validation message with a captured value
    let agents = format!("/api/w/{ws}/agents");
    let bad = json!({"name": "x", "cli": "nope", "persona": "p"});
    let (status, body) = call_in(&router, Some("en"), "POST", &agents, Some(&cookie), bad).await;
    assert_eq!(status, 400);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .starts_with("CLI must be one of "),
        "{body}"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn account_keeps_its_language(db: PgPool) {
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, _) = setup_admin(&router, "t").await;
    let me = |r| call_in(r, None, "GET", "/api/me", Some(&cookie), Value::Null);
    assert_eq!(me(&router).await.1["lang"], "ko"); // set up without Accept-Language

    let set = |l: &str| json!({ "lang": l });
    let (status, _) = call_in(&router, None, "PATCH", "/api/me", Some(&cookie), set("ja")).await;
    assert_eq!(status, 204);
    assert_eq!(me(&router).await.1["lang"], "ja");

    let (status, _) = call_in(&router, None, "PATCH", "/api/me", Some(&cookie), set("fr")).await;
    assert_eq!(status, 400);
    let (status, _) = call_in(&router, None, "PATCH", "/api/me", None, set("en")).await;
    assert_eq!(status, 401);
}
