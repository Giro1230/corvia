//! The inbox is derived from each task's latest run.
mod common;
use common::{call, setup_admin};
use corvia_server::{app, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;

/// A task whose single run has `status` and, optionally, a last review step saying `verdict`.
async fn task(db: &PgPool, ws: &str, body: &str, status: &str, verdict: Option<&str>) -> String {
    let id: uuid::Uuid = sqlx::query_scalar(
        "WITH t AS (INSERT INTO tasks (workspace_id, body) VALUES ($1::uuid, $2) RETURNING id),
              r AS (INSERT INTO runs (task_id, workspace_id, status) SELECT id, $1::uuid, $3 FROM t RETURNING id)
         SELECT id FROM t",
    )
    .bind(ws)
    .bind(body)
    .bind(status)
    .fetch_one(db)
    .await
    .unwrap();
    if let Some(v) = verdict {
        sqlx::query(
            "INSERT INTO steps (run_id, idx, agent_name, agent_snapshot, instruction, output, status)
             SELECT r.id, i, n, jsonb_build_object('review', i = 1), 'x', o, 'done'
             FROM runs r, (VALUES (0, 'coder', 'code'), (1, 'reviewer', $2)) AS s(i, n, o)
             WHERE r.task_id = $1",
        )
        .bind(id)
        .bind(v)
        .execute(db)
        .await
        .unwrap();
    }
    id.to_string()
}

fn find<'a>(list: &'a Value, id: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn inbox_flags_and_dismiss(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let router = app(AppState::new(db.clone(), false, "t".into()), "/nonexistent");
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());
    let tasks = format!("/api/w/{ws}/tasks");

    let passed = task(&db, &ws, "ok", "done", Some("`LGTM` 좋아요")).await;
    let rejected = task(&db, &ws, "bad", "done", Some("- 빈 리스트 처리 누락")).await;
    let failed = task(&db, &ws, "boom", "failed", None).await;
    let queued = task(&db, &ws, "wait", "queued", None).await;

    let list = call(&router, "GET", &tasks, c, None).await.2;
    assert_eq!(find(&list, &passed)["review_failed"], false);
    assert_eq!(find(&list, &rejected)["review_failed"], true);
    assert_eq!(find(&list, &queued)["waiting_runner"], true); // no runner online
    assert!(find(&list, &queued).get("project_runner_id").is_none());
    let detail = call(&router, "GET", &format!("{tasks}/{rejected}"), c, None)
        .await
        .2;
    assert_eq!(detail["review_failed"], true);

    // dismiss hides failures and failed reviews only
    for id in [&rejected, &failed] {
        assert_eq!(
            call(&router, "POST", &format!("{tasks}/{id}/dismiss"), c, None)
                .await
                .0,
            204
        );
    }
    for id in [&passed, &queued] {
        assert_eq!(
            call(&router, "POST", &format!("{tasks}/{id}/dismiss"), c, None)
                .await
                .0,
            409
        );
    }
    let list = call(&router, "GET", &tasks, c, None).await.2;
    assert_eq!(
        (
            find(&list, &rejected)["dismissed"].clone(),
            find(&list, &passed)["dismissed"].clone()
        ),
        (json!(true), json!(false))
    );

    // a re-run is a new latest run: the dismissal doesn't carry over
    assert_eq!(
        call(&router, "POST", &format!("{tasks}/{failed}/rerun"), c, None)
            .await
            .0,
        201
    );
    let list = call(&router, "GET", &tasks, c, None).await.2;
    assert_eq!(
        (
            find(&list, &failed)["status"].clone(),
            find(&list, &failed)["dismissed"].clone()
        ),
        (json!("queued"), json!(false))
    );
}
