//! Needs Postgres: DATABASE_URL=postgres://corvia:corvia@127.0.0.1:5433/corvia (docker compose up -d db)
mod common;
use common::call;
use corvia_server::{app, AppState};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn setup_login_and_tenant_isolation(db: PgPool) {
    let app = app(
        AppState::new(db.clone(), false, "s3cret".into()),
        "/nonexistent",
    );

    // security headers on every response
    let res = tower::ServiceExt::oneshot(
        app.clone(),
        axum::http::Request::get("/api/setup")
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("img-src 'self' data:") && csp.contains("default-src 'self'"));

    // first run
    assert_eq!(
        call(&app, "GET", "/api/setup", None, None).await.2["needs_setup"],
        true
    );
    assert_eq!(call(&app, "GET", "/api/me", None, None).await.0, 401);
    let short = json!({"email": "a@x.io", "name": "A", "password": "short", "workspace": "W", "token": "s3cret"});
    assert_eq!(
        call(&app, "POST", "/api/setup", None, Some(short)).await.0,
        400
    );

    // without the setup token nobody can claim admin
    let mut admin = json!({"email": "Admin@X.io", "name": "Admin", "password": "correct horse", "workspace": "Dev", "token": "guess"});
    assert_eq!(
        call(&app, "POST", "/api/setup", None, Some(admin.clone()))
            .await
            .0,
        403
    );
    assert_eq!(
        call(&app, "POST", "/api/setup", None, Some(json!({})))
            .await
            .0,
        422
    );
    assert_eq!(
        call(&app, "GET", "/api/setup", None, None).await.2["needs_setup"],
        true
    );
    admin["token"] = json!(" s3cret ");
    let (status, cookie, _) = call(&app, "POST", "/api/setup", None, Some(admin.clone())).await;
    assert_eq!(status, 201);
    let cookie = cookie.unwrap();
    assert_eq!(
        call(&app, "POST", "/api/setup", None, Some(admin)).await.0,
        409
    );
    assert_eq!(
        call(&app, "GET", "/api/setup", None, None).await.2["needs_setup"],
        false
    );

    // me + own workspace
    let me = call(&app, "GET", "/api/me", Some(&cookie), None).await.2;
    assert_eq!(me["email"], "admin@x.io");
    let ws = me["workspaces"][0]["id"].as_str().unwrap().to_string();
    let (status, _, body) = call(&app, "GET", &format!("/api/w/{ws}"), Some(&cookie), None).await;
    assert_eq!(
        (status, body["name"].as_str(), body["role"].as_str()),
        (200, Some("Dev"), Some("owner"))
    );

    // another user's workspace is invisible (404, not 403)
    let other: uuid::Uuid =
        sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Other') RETURNING id")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        call(&app, "GET", &format!("/api/w/{other}"), Some(&cookie), None)
            .await
            .0,
        404
    );
    assert_eq!(
        call(&app, "GET", "/api/w/not-a-uuid", Some(&cookie), None)
            .await
            .0,
        404
    );

    // login
    let wrong = json!({"email": "admin@x.io", "password": "nope nope"});
    assert_eq!(
        call(&app, "POST", "/api/login", None, Some(wrong)).await.0,
        401
    );
    let unknown = json!({"email": "ghost@x.io", "password": "correct horse"});
    assert_eq!(
        call(&app, "POST", "/api/login", None, Some(unknown))
            .await
            .0,
        401
    );
    let right = json!({"email": " ADMIN@x.io ", "password": "correct horse"});
    let (status, cookie2, _) = call(&app, "POST", "/api/login", None, Some(right)).await;
    assert_eq!(status, 204);
    let cookie2 = cookie2.unwrap();

    // five wrong passwords lock the account out, even for the right one
    for _ in 0..5 {
        let wrong = json!({"email": "admin@x.io", "password": "guess"});
        assert_eq!(
            call(&app, "POST", "/api/login", None, Some(wrong)).await.0,
            401
        );
    }
    let right = json!({"email": "ADMIN@x.io", "password": "correct horse"});
    assert_eq!(
        call(&app, "POST", "/api/login", None, Some(right)).await.0,
        429
    );
    // unknown emails are never counted: always just wrong
    for _ in 0..6 {
        let ghost = json!({"email": "ghost@x.io", "password": "guess"});
        assert_eq!(
            call(&app, "POST", "/api/login", None, Some(ghost)).await.0,
            401
        );
    }

    // logout kills only that session
    assert_eq!(
        call(&app, "POST", "/api/logout", Some(&cookie2), None)
            .await
            .0,
        204
    );
    assert_eq!(
        call(&app, "GET", "/api/me", Some(&cookie2), None).await.0,
        401
    );
    assert_eq!(
        call(&app, "GET", "/api/me", Some(&cookie), None).await.0,
        200
    );
}
