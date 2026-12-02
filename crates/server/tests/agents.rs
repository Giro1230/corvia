mod common;
use common::{call, setup_admin};
use corvia_server::{app, AppState};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn edit_team(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());
    let agents = format!("/api/w/{ws}/agents");

    let list = call(&router, "GET", &agents, c, None).await.2;
    assert_eq!(list[0]["name"], "orchestrator"); // listed first
    assert_eq!(list.as_array().unwrap().len(), 4);

    // create, duplicate, invalid
    let qa = json!({"name": "qa", "cli": "codex", "model": "gpt-6", "persona": "테스트만 쓴다", "skills": ["tdd"]});
    let (status, _, body) = call(&router, "POST", &agents, c, Some(qa.clone())).await;
    assert_eq!((status, body["version"].as_i64()), (201, Some(1)));
    assert_eq!(call(&router, "POST", &agents, c, Some(qa)).await.0, 409);
    let bad = json!({"name": "x", "cli": "claude", "model": "--yolo", "persona": "p"});
    let (status, _, body) = call(&router, "POST", &agents, c, Some(bad)).await;
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("모델"));

    // update bumps version, name comes from the path
    let edit = json!({"name": "ignored", "cli": "claude", "persona": "새 페르소나", "skills": []});
    let body = call(&router, "PUT", &format!("{agents}/qa"), c, Some(edit))
        .await
        .2;
    assert_eq!(
        (
            body["name"].as_str(),
            body["cli"].as_str(),
            body["version"].as_i64()
        ),
        (Some("qa"), Some("claude"), Some(2))
    );
    assert_eq!(
        call(&router, "GET", &format!("{agents}/qa"), c, None)
            .await
            .2["persona"],
        "새 페르소나"
    );
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{agents}/ghost"),
            c,
            Some(json!({"name": "", "cli": "claude", "persona": "p"}))
        )
        .await
        .0,
        404
    );

    // history: both versions, newest first; going back to 1 saves it as version 3
    let v = call(&router, "GET", &format!("{agents}/qa/versions"), c, None)
        .await
        .2;
    let seen: Vec<(i64, &str)> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["version"].as_i64().unwrap(),
                x["agent"]["cli"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(seen, [(2, "claude"), (1, "codex")]);
    let back = call(
        &router,
        "POST",
        &format!("{agents}/qa/versions/1/restore"),
        c,
        None,
    )
    .await
    .2;
    assert_eq!(
        (
            back["cli"].as_str(),
            back["model"].as_str(),
            back["skills"][0].as_str(),
            back["version"].as_i64()
        ),
        (Some("codex"), Some("gpt-6"), Some("tdd"), Some(3))
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("{agents}/qa/versions/9/restore"),
            c,
            None
        )
        .await
        .0,
        404
    );
    // seeded agents have their first version too
    assert_eq!(
        call(
            &router,
            "GET",
            &format!("{agents}/orchestrator/versions"),
            c,
            None
        )
        .await
        .2[0]["version"],
        1
    );

    // delete; orchestrator is protected
    assert_eq!(
        call(
            &router,
            "DELETE",
            &format!("{agents}/orchestrator"),
            c,
            None
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(&router, "DELETE", &format!("{agents}/qa"), c, None)
            .await
            .0,
        204
    );
    assert_eq!(
        call(&router, "GET", &format!("{agents}/qa"), c, None)
            .await
            .0,
        404
    );

    // another workspace's agents are unreachable
    let other: uuid::Uuid =
        sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('o') RETURNING id")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        call(&router, "GET", &format!("/api/w/{other}/agents"), c, None)
            .await
            .0,
        404
    );
    assert_eq!(
        call(
            &router,
            "DELETE",
            &format!("/api/w/{other}/agents/coder"),
            c,
            None
        )
        .await
        .0,
        404
    );

    // installed skills come from runner hellos; workspace skills were seeded
    sqlx::query("INSERT INTO runners (workspace_id, name, token_hash, info) VALUES ($1::uuid, 'pc', 'h', $2)")
        .bind(&ws)
        .bind(json!({"skills": [{"cli": "claude", "name": "tdd", "description": "tests first"}]}))
        .execute(&db)
        .await
        .unwrap();
    let lib = call(&router, "GET", &format!("/api/w/{ws}/skills"), c, None)
        .await
        .2;
    assert_eq!(
        lib["installed"],
        json!([{"name": "tdd", "description": "tests first", "cli": "claude", "runners": ["pc"]}])
    );
    let names: Vec<_> = lib["workspace"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["code-style", "review-checklist"]);
}
