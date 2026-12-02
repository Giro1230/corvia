mod common;
use common::{call, setup_admin};
use corvia_server::{app, AppState};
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
    corvia_server::prepare(&db).await.unwrap();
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
    assert_eq!(exported["format"], "corvia-office/1");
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

#[sqlx::test(migrations = "./migrations")]
async fn office_activity(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());
    let dev = call(&router, "GET", &format!("/api/w/{ws}/offices"), c, None)
        .await
        .2[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let url = format!("/api/w/{ws}/offices/{dev}/activity");

    let idle = call(&router, "GET", &url, c, None).await.2;
    assert_eq!(
        (
            idle["agents"].as_array().unwrap().len(),
            idle["working"].as_array().unwrap().len(),
            idle["queued"].as_i64()
        ),
        (4, 0, Some(0))
    );

    // one run planning, one with coder mid-step, one queued (no runner)
    for (body, status) in [
        ("plan me", "running"),
        ("code me", "running"),
        ("wait", "queued"),
    ] {
        sqlx::query(
            "WITH t AS (INSERT INTO tasks (workspace_id, body) VALUES ($1::uuid, $2) RETURNING id)
             INSERT INTO runs (task_id, workspace_id, status) SELECT id, $1::uuid, $3 FROM t",
        )
        .bind(&ws)
        .bind(body)
        .bind(status)
        .execute(&db)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO steps (run_id, idx, agent_name, instruction, live, status)
         SELECT r.id, 0, 'coder', '짜라', E'▸ Read calc.py\\n▸ Edit calc.py\\n', 'running'
         FROM runs r JOIN tasks t ON t.id = r.task_id WHERE t.body = 'code me'",
    )
    .execute(&db)
    .await
    .unwrap();

    let a = call(&router, "GET", &url, c, None).await.2;
    let mut working: Vec<(String, String)> = a["working"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["agent"].as_str().unwrap().into(),
                w["activity"].as_str().unwrap().into(),
            )
        })
        .collect();
    working.sort();
    assert_eq!(
        working,
        [
            ("coder".into(), "▸ Edit calc.py".into()),
            ("orchestrator".into(), "작업을 나누는 중".into())
        ]
    );
    assert_eq!(a["queued"], 1);
    assert!(a["working"][0].get("live").is_none()); // only the activity line goes out
    assert_eq!(a["steps"].as_array().unwrap().len(), 1);
    assert_eq!(
        (
            a["steps"][0]["agent"].as_str(),
            a["steps"][0]["done"].as_bool()
        ),
        (Some("coder"), Some(false))
    );

    // the coder finishes, the reviewer sends it back: the steps say so in order
    sqlx::query(
        "WITH c AS (UPDATE steps SET status = 'done', output = 'ok', live = NULL WHERE agent_name = 'coder' RETURNING run_id)
         INSERT INTO steps (run_id, idx, agent_name, agent_snapshot, instruction, output, status)
         SELECT run_id, 1, 'reviewer', '{\"review\": true}', '봐라', '- 빈 리스트 처리 누락', 'done' FROM c",
    )
    .execute(&db)
    .await
    .unwrap();
    let a = call(&router, "GET", &url, c, None).await.2;
    let seen: Vec<(&str, Option<&str>)> = a["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["agent"].as_str().unwrap(), s["verdict"].as_str()))
        .collect();
    assert_eq!(seen, [("coder", None), ("reviewer", Some("reject"))]);
}
