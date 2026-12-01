mod common;
use common::{call, setup_admin};
use crew_server::{app, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;

fn names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn offices(db: PgPool) {
    crew_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());
    let offices = format!("/api/w/{ws}/offices");

    // a new workspace has the dev office, which is the default for agents and tasks
    let list = call(&router, "GET", &offices, c, None).await.2;
    assert_eq!(names(&list), ["개발 오피스"]);
    let dev = list[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        names(
            &call(&router, "GET", &format!("/api/w/{ws}/agents"), c, None)
                .await
                .2
        )
        .len(),
        4
    );

    // presets
    let presets = call(&router, "GET", &format!("{offices}/presets"), c, None)
        .await
        .2;
    assert_eq!(presets.as_array().unwrap().len(), 3);
    let (s, _, body) = call(
        &router,
        "POST",
        &offices,
        c,
        Some(json!({"name": "문서팀", "preset": "docs"})),
    )
    .await;
    assert_eq!(s, 201);
    let docs = body["id"].as_str().unwrap().to_string();
    let team = call(
        &router,
        "GET",
        &format!("/api/w/{ws}/agents?office={docs}"),
        c,
        None,
    )
    .await
    .2;
    assert_eq!(
        names(&team),
        ["orchestrator", "editor", "researcher", "writer"]
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &offices,
            c,
            Some(json!({"name": "문서팀", "preset": "docs"}))
        )
        .await
        .0,
        409
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &offices,
            c,
            Some(json!({"name": "x", "preset": "nope"}))
        )
        .await
        .0,
        400
    );

    // agents are per office: same name in two offices, edits stay in their office
    let qa = json!({"name": "qa", "cli": "claude", "persona": "p"});
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/w/{ws}/agents?office={docs}"),
            c,
            Some(qa.clone())
        )
        .await
        .0,
        201
    );
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("/api/w/{ws}/agents?office={dev}"),
            c,
            Some(qa)
        )
        .await
        .0,
        201
    );
    assert_eq!(
        call(
            &router,
            "DELETE",
            &format!("/api/w/{ws}/agents/qa?office={docs}"),
            c,
            None
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &router,
            "GET",
            &format!("/api/w/{ws}/agents/qa?office={dev}"),
            c,
            None
        )
        .await
        .0,
        200
    );

    // copy, empty office (orchestrator only)
    let (_, _, copy) = call(
        &router,
        "POST",
        &offices,
        c,
        Some(json!({"name": "복사본", "copy_of": docs})),
    )
    .await;
    let copy_team = call(
        &router,
        "GET",
        &format!("/api/w/{ws}/agents?office={}", copy["id"].as_str().unwrap()),
        c,
        None,
    )
    .await
    .2;
    assert_eq!(
        names(&copy_team),
        ["orchestrator", "editor", "researcher", "writer"]
    );
    let (_, _, empty) = call(&router, "POST", &offices, c, Some(json!({"name": "빈 팀"}))).await;
    let empty_team = call(
        &router,
        "GET",
        &format!(
            "/api/w/{ws}/agents?office={}",
            empty["id"].as_str().unwrap()
        ),
        c,
        None,
    )
    .await
    .2;
    assert_eq!(names(&empty_team), ["orchestrator"]);

    // a task records its office
    let body = json!({"body": "보고서 써줘", "office": docs});
    let id = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/tasks"),
        c,
        Some(body),
    )
    .await
    .2["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        call(&router, "GET", &format!("/api/w/{ws}/tasks/{id}"), c, None)
            .await
            .2["office"],
        "문서팀"
    );

    // export → import round trip (skills come along, existing skills untouched)
    let exported = call(&router, "GET", &format!("{offices}/{dev}/export"), c, None)
        .await
        .2;
    assert_eq!(exported["format"], "crew-office/1");
    assert_eq!(
        names(&exported["skills"]),
        ["code-style", "review-checklist"]
    );
    let (s, _, imported) = call(
        &router,
        "POST",
        &format!("{offices}/import"),
        c,
        Some(exported.clone()),
    )
    .await;
    assert_eq!(
        (s, imported["name"].as_str()),
        (201, Some("개발 오피스 (2)"))
    );
    let mut bad = exported.clone();
    bad["agents"][1]["model"] = json!("--yolo");
    assert_eq!(
        call(&router, "POST", &format!("{offices}/import"), c, Some(bad))
            .await
            .0,
        400
    );
    let mut no_orch = exported.clone();
    no_orch["agents"] = json!([exported["agents"][1]]);
    assert_eq!(
        call(
            &router,
            "POST",
            &format!("{offices}/import"),
            c,
            Some(no_orch)
        )
        .await
        .0,
        400
    );

    // rename, delete, never the last one, never another workspace's
    assert_eq!(
        call(
            &router,
            "PUT",
            &format!("{offices}/{docs}"),
            c,
            Some(json!({"name": "문서 오피스"}))
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(&router, "GET", &format!("/api/w/{ws}/tasks/{id}"), c, None)
            .await
            .2["office"],
        "문서 오피스"
    );
    let other: uuid::Uuid = sqlx::query_scalar(
        "WITH w AS (INSERT INTO workspaces (name) VALUES ('o') RETURNING id)
         INSERT INTO offices (workspace_id, name) SELECT id, 'x' FROM w RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        call(&router, "DELETE", &format!("{offices}/{other}"), c, None)
            .await
            .0,
        404
    );
    assert_eq!(
        call(
            &router,
            "GET",
            &format!("/api/w/{ws}/agents?office={other}"),
            c,
            None
        )
        .await
        .0,
        404
    );
    for o in names(&call(&router, "GET", &offices, c, None).await.2)
        .iter()
        .skip(1)
    {
        let list = call(&router, "GET", &offices, c, None).await.2;
        let id = list
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == o.as_str())
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            call(&router, "DELETE", &format!("{offices}/{id}"), c, None)
                .await
                .0,
            204
        );
    }
    assert_eq!(
        call(&router, "DELETE", &format!("{offices}/{dev}"), c, None)
            .await
            .0,
        409
    );
}
