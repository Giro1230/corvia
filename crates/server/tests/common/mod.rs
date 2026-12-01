#![allow(dead_code)]
use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

pub async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (u16, Option<String>, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status().as_u16();
    let cookie = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        cookie,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Runs first-run setup; returns (session cookie, workspace id).
pub async fn setup_admin(app: &Router, token: &str) -> (String, String) {
    let body = json!({"email": "a@x.io", "name": "A", "password": "correct horse", "workspace": "Dev", "token": token});
    let (status, cookie, _) = call(app, "POST", "/api/setup", None, Some(body)).await;
    assert_eq!(status, 201);
    let cookie = cookie.unwrap();
    let me = call(app, "GET", "/api/me", Some(&cookie), None).await.2;
    (
        cookie,
        me["workspaces"][0]["id"].as_str().unwrap().to_string(),
    )
}
