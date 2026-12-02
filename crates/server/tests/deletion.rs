mod common;
use common::{call, setup_admin};
use corvia_server::{app, AppState};
use serde_json::json;
use sqlx::PgPool;

/// Deleting a workspace takes everything in it; deleting an account needs the password and
/// can't leave a workspace with members but no owner.
#[sqlx::test(migrations = "./migrations")]
async fn delete_workspace_and_accounts(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (owner, ws) = setup_admin(&router, "t").await;
    let a = Some(owner.as_str());
    let t = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/invites"),
        a,
        Some(json!({"role": "member"})),
    )
    .await
    .2["token"]
        .as_str()
        .unwrap()
        .to_string();
    let b = json!({"email": "b@x.io", "name": "B", "password": "long enough"});
    let bc = call(
        &router,
        "POST",
        &format!("/api/invites/{t}/signup"),
        None,
        Some(b),
    )
    .await
    .1
    .unwrap();
    let b = Some(bc.as_str());
    let b_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = 'b@x.io'")
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO runners (workspace_id, name, token_hash, created_by) VALUES ($1::uuid, 'b-pc', 'x', $2)")
        .bind(&ws)
        .bind(b_id)
        .execute(&db)
        .await
        .unwrap();
    let count = |q: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, i64>(q)
                .fetch_one(&db)
                .await
                .unwrap()
        }
    };

    let del = |c, body| call(&router, "DELETE", "/api/me", c, Some(body));
    assert_eq!(del(a, json!({"password": "wrong"})).await.0, 401);
    let busy = del(a, json!({"password": "correct horse"})).await;
    assert_eq!(
        (busy.0, busy.2["error"].as_str().unwrap().contains("Dev")),
        (409, true)
    );

    let wsp = format!("/api/w/{ws}");
    assert_eq!(
        call(&router, "DELETE", &wsp, b, Some(json!({"name": "Dev"})))
            .await
            .0,
        403
    );
    assert_eq!(
        call(&router, "DELETE", &wsp, a, Some(json!({"name": "dev"})))
            .await
            .0,
        400
    );

    // a member leaves by deleting the account: their runner goes, the session ends
    assert_eq!(del(b, json!({"password": "long enough"})).await.0, 204);
    assert_eq!(call(&router, "GET", "/api/me", b, None).await.0, 401);
    assert_eq!(count("SELECT count(*) FROM runners").await, 0);

    assert_eq!(
        call(&router, "DELETE", &wsp, a, Some(json!({"name": "Dev"})))
            .await
            .0,
        204
    );
    assert_eq!(count("SELECT count(*) FROM workspaces").await, 0);
    assert_eq!(count("SELECT count(*) FROM agents").await, 0);
    assert_eq!(
        call(&router, "GET", "/api/me", a, None).await.2["workspaces"],
        json!([])
    );
    assert_eq!(del(a, json!({"password": "correct horse"})).await.0, 204);
    assert_eq!(count("SELECT count(*) FROM users").await, 0);
}

/// The only member deletes the account: the workspace goes with it.
#[sqlx::test(migrations = "./migrations")]
async fn sole_member_takes_workspace(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (owner, _) = setup_admin(&router, "t").await;
    let r = call(
        &router,
        "DELETE",
        "/api/me",
        Some(&owner),
        Some(json!({"password": "correct horse"})),
    )
    .await;
    assert_eq!(r.0, 204);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM workspaces")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

/// Two owners delete their accounts at once while a member remains: one goes, the other must
/// hand over first, so the workspace never ends up with members but no owner.
#[sqlx::test(migrations = "./migrations")]
async fn owners_leaving_at_once_keep_one(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (owner, ws) = setup_admin(&router, "t").await;
    let mut cookies = vec![owner];
    for (email, role) in [("b@x.io", "owner"), ("c@x.io", "member")] {
        let t = call(
            &router,
            "POST",
            &format!("/api/w/{ws}/invites"),
            Some(&cookies[0]),
            Some(json!({ "role": role })),
        )
        .await
        .2["token"]
            .as_str()
            .unwrap()
            .to_string();
        let body = json!({"email": email, "name": email, "password": "long enough"});
        cookies.push(
            call(
                &router,
                "POST",
                &format!("/api/invites/{t}/signup"),
                None,
                Some(body),
            )
            .await
            .1
            .unwrap(),
        );
    }
    let (a, b) = tokio::join!(
        call(
            &router,
            "DELETE",
            "/api/me",
            Some(&cookies[0]),
            Some(json!({"password": "correct horse"}))
        ),
        call(
            &router,
            "DELETE",
            "/api/me",
            Some(&cookies[1]),
            Some(json!({"password": "long enough"}))
        ),
    );
    let mut codes = [a.0, b.0];
    codes.sort();
    assert_eq!(codes, [204, 409]);
    let owners: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships WHERE role = 'owner'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(owners, 1);
}
