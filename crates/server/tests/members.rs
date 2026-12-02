mod common;
use common::{call, setup_admin};
use crew_server::{app, AppState};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn invite_roles_and_leaving(db: PgPool) {
    crew_server::prepare(&db).await.unwrap();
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
