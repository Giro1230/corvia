mod common;
use common::{call, setup_admin};
use corvia_server::{app, AppState};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn invite_roles_and_leaving(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (owner, ws) = setup_admin(&router, "t").await;
    let o = Some(owner.as_str());
    let members = format!("/api/w/{ws}/members");
    let invites = format!("/api/w/{ws}/invites");

    // an invite link: seen without login, used once by a new account
    let token = call(
        &router,
        "POST",
        &invites,
        o,
        Some(json!({"role": "member"})),
    )
    .await
    .2["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        call(&router, "POST", &invites, o, Some(json!({"role": "admin"})))
            .await
            .0,
        400
    );
    let peek = call(&router, "GET", &format!("/api/invites/{token}"), None, None).await;
    assert_eq!((peek.0, peek.2["workspace"].as_str()), (200, Some("Dev")));
    let short = json!({"email": "b@x.io", "name": "B", "password": "short"});
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/invites/{token}/signup"),
            None,
            Some(short)
        )
        .await
        .0,
        400
    );
    let taken = json!({"email": "A@x.io", "name": "A2", "password": "long enough"});
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/invites/{token}/signup"),
            None,
            Some(taken)
        )
        .await
        .0,
        409
    );
    let b = json!({"email": "b@x.io", "name": "B", "password": "long enough"});
    let (status, cookie, _) = call(
        &router,
        "POST",
        &format!("/api/invites/{token}/signup"),
        None,
        Some(b),
    )
    .await;
    assert_eq!(status, 201);
    let member = cookie.unwrap();
    let m = Some(member.as_str());
    let again = json!({"email": "c@x.io", "name": "C", "password": "long enough"});
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/invites/{token}/signup"),
            None,
            Some(again)
        )
        .await
        .0,
        404
    );
    // the failed signup above made no account
    let me = call(&router, "GET", "/api/me", m, None).await.2;
    assert_eq!(me["workspaces"][0]["role"], "member");

    // members see the team but can't manage it
    let list = call(&router, "GET", &members, m, None).await.2;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let (owner_id, member_id) = (
        list[0]["id"].as_str().unwrap().to_string(),
        list[1]["id"].as_str().unwrap().to_string(),
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &invites,
            m,
            Some(json!({"role": "member"}))
        )
        .await
        .0,
        403
    );
    assert_eq!(call(&router, "GET", &invites, m, None).await.0, 403);
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{members}/{owner_id}"),
            m,
            Some(json!({"role": "member"}))
        )
        .await
        .0,
        403
    );
    assert_eq!(
        call(&router, "DELETE", &format!("{members}/{owner_id}"), m, None)
            .await
            .0,
        403
    );

    // the only owner can't step down or leave; with a second owner they can
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{members}/{owner_id}"),
            o,
            Some(json!({"role": "member"}))
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(&router, "DELETE", &format!("{members}/{owner_id}"), o, None)
            .await
            .0,
        400
    );
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{members}/{member_id}"),
            o,
            Some(json!({"role": "owner"}))
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{members}/{owner_id}"),
            o,
            Some(json!({"role": "member"}))
        )
        .await
        .0,
        204
    );

    // an existing user joins with a link while logged in; leaving takes the workspace away
    let token = call(
        &router,
        "POST",
        &invites,
        m,
        Some(json!({"role": "member"})),
    )
    .await
    .2["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        call(&router, "GET", &invites, m, None)
            .await
            .2
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/invites/{token}/join"),
            o,
            None
        )
        .await
        .0,
        200
    ); // already in: no change
    assert_eq!(
        call(&router, "DELETE", &format!("{members}/{owner_id}"), o, None)
            .await
            .0,
        204
    );
    assert_eq!(call(&router, "GET", &members, o, None).await.0, 404);
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/invites/{token}/join"),
            o,
            None
        )
        .await
        .0,
        404
    ); // used up
}

/// Removing a member cuts off the runners they paired and the invites they made can't be used;
/// every change shows up in the owner's audit log.
#[sqlx::test(migrations = "./migrations")]
async fn removal_cuts_off_and_is_logged(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (owner, ws) = setup_admin(&router, "t").await;
    let o = Some(owner.as_str());
    let invites = format!("/api/w/{ws}/invites");
    let token = |c: Option<&str>, role: &'static str| {
        let (router, invites) = (router.clone(), invites.clone());
        let c = c.map(str::to_string);
        async move {
            let r = call(
                &router,
                "POST",
                &invites,
                c.as_deref(),
                Some(json!({ "role": role })),
            )
            .await;
            r.2["token"].as_str().unwrap().to_string()
        }
    };
    let t = token(o, "owner").await;
    let b = json!({"email": "b@x.io", "name": "B", "password": "long enough"});
    let (_, cookie, _) = call(
        &router,
        "POST",
        &format!("/api/invites/{t}/signup"),
        None,
        Some(b),
    )
    .await;
    let bc = cookie.unwrap();
    let bm = Some(bc.as_str());
    let b_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = 'b@x.io'")
        .fetch_one(&db)
        .await
        .unwrap();
    let pending = token(bm, "member").await;
    sqlx::query("INSERT INTO runners (workspace_id, name, token_hash, created_by) VALUES ($1::uuid, 'b-pc', 'x', $2)")
        .bind(&ws)
        .bind(b_id)
        .execute(&db)
        .await
        .unwrap();

    let gone = call(
        &router,
        "DELETE",
        &format!("/api/w/{ws}/members/{b_id}"),
        o,
        None,
    )
    .await;
    assert_eq!(gone.0, 204);
    let runners: i64 = sqlx::query_scalar("SELECT count(*) FROM runners")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(runners, 0);
    assert_eq!(
        call(
            &router,
            "GET",
            &format!("/api/invites/{pending}"),
            None,
            None
        )
        .await
        .0,
        404
    );
    assert!(call(&router, "GET", &invites, o, None)
        .await
        .2
        .as_array()
        .unwrap()
        .is_empty());

    let log = call(&router, "GET", &format!("/api/w/{ws}/audit"), o, None)
        .await
        .2;
    let actions: Vec<&str> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "DELETE /members/{user_id}",
            "POST /invites",
            "join",
            "POST /invites"
        ]
    );
    assert_eq!(log[0]["params"]["user_id"], b_id.to_string());
    assert_eq!(log[1]["actor"], "B");
}
