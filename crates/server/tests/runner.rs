//! Pair a runner over a real WebSocket, dispatch a task to it, report events back.
mod common;
use common::{call, setup_admin};
use corvia_core::protocol::{ApplyAction, CliInfo, ProjectInfo, RunEvent, RunnerMsg, ServerMsg};
use corvia_server::{app, AppState};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use sqlx::PgPool;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn dial(
    addr: &str,
    authorization: &str,
) -> Result<Ws, tokio_tungstenite::tungstenite::Error> {
    let mut req = format!("ws://{addr}/api/runner/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("authorization", authorization.parse().unwrap());
    connect_async(req).await.map(|(ws, _)| ws)
}

async fn recv(ws: &mut Ws) -> ServerMsg {
    loop {
        if let Message::Text(t) = ws.next().await.unwrap().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

async fn send(ws: &mut Ws, m: &RunnerMsg) {
    ws.send(Message::Text(serde_json::to_string(m).unwrap().into()))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn pair_dispatch_and_report(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let st = AppState::new(db.clone(), false, "t".into());
    let router = app(st.clone(), "/nonexistent");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = app(st, "/nonexistent");
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });

    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());

    // default team was seeded
    let agents = call(&router, "GET", &format!("/api/w/{ws}/agents"), c, None)
        .await
        .2;
    assert_eq!(agents.as_array().unwrap().len(), 4);

    // bad credentials are refused before upgrading
    assert!(dial(&addr, "Bearer nope").await.is_err());
    assert!(dial(&addr, "Pair WRONG-CODE").await.is_err());

    // pairing code works once
    let code = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/runners/pairing"),
        c,
        None,
    )
    .await
    .2["code"]
        .as_str()
        .unwrap()
        .to_lowercase();
    let mut pairing = dial(&addr, &format!("Pair {code}")).await.unwrap();
    let ServerMsg::Paired { token } = recv(&mut pairing).await else {
        panic!("expected paired")
    };
    assert!(dial(&addr, &format!("Pair {code}")).await.is_err());

    // queued before any runner is online
    let task = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/tasks"),
        c,
        Some(json!({"body": "do it"})),
    )
    .await
    .2;
    let task_url = format!("/api/w/{ws}/tasks/{}", task["id"].as_str().unwrap());
    assert_eq!(
        call(&router, "GET", &task_url, c, None).await.2["status"],
        "queued"
    );

    // runner with only claude connects → gets the run, without agy/codex agents
    let mut runner = dial(&addr, &format!("Bearer {token}")).await.unwrap();
    let clis = vec![CliInfo {
        name: "claude".into(),
        version: "1".into(),
        models: vec![],
    }];
    send(
        &mut runner,
        &RunnerMsg::Hello {
            version: "0".into(),
            clis,
            skills: vec![],
            projects: vec![],
        },
    )
    .await;
    let ServerMsg::Dispatch {
        run_id,
        task,
        agents,
        lang,
        ..
    } = recv(&mut runner).await
    else {
        panic!("expected dispatch")
    };
    assert_eq!(task, "do it");
    assert_eq!(lang, corvia_core::i18n::Lang::Ko); // the task was written without Accept-Language
    let mut names: Vec<_> = agents.iter().map(|a| a.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["coder", "orchestrator"]);

    let runners = call(&router, "GET", &format!("/api/w/{ws}/runners"), c, None)
        .await
        .2;
    assert_eq!(runners[0]["online"], true);

    for event in [
        RunEvent::Plan {
            text: "coder: write".into(),
        },
        RunEvent::StepStart {
            idx: 0,
            agent: "coder".into(),
            instruction: "write".into(),
        },
        RunEvent::StepProgress {
            idx: 0,
            text: "▸ Write main.rs".into(),
        },
    ] {
        send(
            &mut runner,
            &RunnerMsg::Event {
                run_id: run_id.clone(),
                event,
            },
        )
        .await;
    }
    // live text is visible while the step runs...
    let mut live = serde_json::Value::Null;
    for _ in 0..50 {
        live = call(&router, "GET", &task_url, c, None).await.2["steps"][0]["live"].clone();
        if !live.is_null() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(live, "▸ Write main.rs");
    for event in [
        RunEvent::StepDone {
            idx: 0,
            output: "fn main() {}".into(),
        },
        RunEvent::Done,
    ] {
        send(
            &mut runner,
            &RunnerMsg::Event {
                run_id: run_id.clone(),
                event,
            },
        )
        .await;
    }

    let mut detail = json!(null);
    for _ in 0..50 {
        detail = call(&router, "GET", &task_url, c, None).await.2;
        if detail["status"] == "done" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(detail["status"], "done");
    assert_eq!(detail["plan"], "coder: write");
    assert!(detail["notice"]
        .as_str()
        .unwrap()
        .contains("reviewer(codex)"));
    let step = &detail["steps"][0];
    assert_eq!(
        (step["agent_name"].as_str(), step["output"].as_str()),
        (Some("coder"), Some("fn main() {}"))
    );
    assert_eq!(step["agent_snapshot"]["cli"], "claude"); // config at run time is kept
    assert!(step["live"].is_null()); // ...and cleared once it is done

    // the runner remembers who paired it, and works only while they are a member here
    let by: Option<String> =
        sqlx::query_scalar("SELECT u.email FROM runners r JOIN users u ON u.id = r.created_by")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(by.as_deref(), Some("a@x.io"));
    sqlx::query("INSERT INTO users (email, name, password_hash) VALUES ('s@x.io', 'S', 'x')")
        .execute(&db)
        .await
        .unwrap();
    let swap = |email: &'static str| {
        sqlx::query("UPDATE runners SET created_by = (SELECT id FROM users WHERE email = $1)")
            .bind(email)
            .execute(&db)
    };
    swap("s@x.io").await.unwrap();
    assert!(dial(&addr, &format!("Bearer {token}")).await.is_err());
    swap("a@x.io").await.unwrap();

    // removing the runner disconnects it and its token stops working
    let runner_id = runners[0]["id"].as_str().unwrap();
    assert_eq!(
        call(
            &router,
            "DELETE",
            &format!("/api/w/{ws}/runners/{runner_id}"),
            c,
            None
        )
        .await
        .0,
        204
    );
    assert!(dial(&addr, &format!("Bearer {token}")).await.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn project_review_and_apply(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let st = AppState::new(db.clone(), false, "t".into());
    let router = app(st.clone(), "/nonexistent");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = app(st, "/nonexistent");
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());

    let code = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/runners/pairing"),
        c,
        None,
    )
    .await
    .2["code"]
        .as_str()
        .unwrap()
        .to_string();
    let mut pairing = dial(&addr, &format!("Pair {code}")).await.unwrap();
    let ServerMsg::Paired { token } = recv(&mut pairing).await else {
        panic!()
    };
    let mut runner = dial(&addr, &format!("Bearer {token}")).await.unwrap();
    let project = ProjectInfo {
        name: "app".into(),
        path: "/src/app".into(),
        branch: "main".into(),
    };
    let hello = RunnerMsg::Hello {
        version: "0".into(),
        clis: vec![CliInfo {
            name: "claude".into(),
            version: "1".into(),
            models: vec![],
        }],
        skills: vec![],
        projects: vec![project],
    };
    send(&mut runner, &hello).await;

    let mut projects = serde_json::Value::Null;
    for _ in 0..50 {
        // hello is processed asynchronously
        projects = call(&router, "GET", &format!("/api/w/{ws}/projects"), c, None)
            .await
            .2;
        if projects[0]["online"] == true {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(
        (
            projects[0]["name"].as_str(),
            projects[0]["online"].as_bool()
        ),
        (Some("app"), Some(true))
    );
    let runner_id = projects[0]["runner_id"].as_str().unwrap().to_string();
    let tasks = format!("/api/w/{ws}/tasks");

    // a project the runner doesn't have fails; a foreign runner id is rejected
    let body = json!({"body": "x", "project": {"runner_id": runner_id, "name": "nope"}});
    let id = call(&router, "POST", &tasks, c, Some(body)).await.2["id"]
        .as_str()
        .unwrap()
        .to_string();
    let detail = call(&router, "GET", &format!("{tasks}/{id}"), c, None)
        .await
        .2;
    assert_eq!(detail["status"], "failed");
    assert!(detail["error"].as_str().unwrap().contains("nope"));
    let body = json!({"body": "x", "project": {"runner_id": uuid::Uuid::new_v4(), "name": "app"}});
    assert_eq!(call(&router, "POST", &tasks, c, Some(body)).await.0, 400);

    // project run → dispatched with the project name → changes → review
    let body = json!({"body": "add hello", "project": {"runner_id": runner_id, "name": "app"}});
    let id = call(&router, "POST", &tasks, c, Some(body)).await.2["id"]
        .as_str()
        .unwrap()
        .to_string();
    let task_url = format!("{tasks}/{id}");
    let ServerMsg::Dispatch {
        run_id, project, ..
    } = recv(&mut runner).await
    else {
        panic!()
    };
    assert_eq!(project.as_deref(), Some("app"));
    let changes = RunEvent::Changes {
        branch: "corvia/abcd1234".into(),
        base_branch: "main".into(),
        base_commit: "c0ffee".into(),
        stat: " hello.py | 1 +".into(),
        diff: "+print('hello')".into(),
    };
    for event in [changes, RunEvent::Done] {
        send(
            &mut runner,
            &RunnerMsg::Event {
                run_id: run_id.clone(),
                event,
            },
        )
        .await;
    }
    let detail = wait_for(&router, &task_url, c, "review").await;
    assert_eq!(
        (detail["branch"].as_str(), detail["diff"].as_str()),
        (Some("corvia/abcd1234"), Some("+print('hello')"))
    );

    // approve → runner gets Apply; a failed merge returns to review with the reason
    let apply = format!("{task_url}/apply");
    assert_eq!(
        call(&router, "POST", &apply, c, Some(json!({"action": "merge"})))
            .await
            .0,
        202
    );
    assert_eq!(
        call(&router, "POST", &apply, c, Some(json!({"action": "merge"})))
            .await
            .0,
        409
    );
    let ServerMsg::Apply {
        action,
        base_branch,
        ..
    } = recv(&mut runner).await
    else {
        panic!()
    };
    assert_eq!((action, base_branch.as_str()), (ApplyAction::Merge, "main"));
    let fail = RunnerMsg::ApplyResult {
        run_id: run_id.clone(),
        action,
        ok: false,
        message: "dirty".into(),
    };
    send(&mut runner, &fail).await;
    let detail = wait_for(&router, &task_url, c, "review").await;
    assert_eq!(detail["result"], "dirty");

    assert_eq!(
        call(&router, "POST", &apply, c, Some(json!({"action": "merge"})))
            .await
            .0,
        202
    );
    let ServerMsg::Apply { .. } = recv(&mut runner).await else {
        panic!()
    };
    let ok = RunnerMsg::ApplyResult {
        run_id,
        action,
        ok: true,
        message: "merged".into(),
    };
    send(&mut runner, &ok).await;
    wait_for(&router, &task_url, c, "applied").await;
}

async fn wait_for(
    router: &axum::Router,
    url: &str,
    c: Option<&str>,
    status: &str,
) -> serde_json::Value {
    for _ in 0..50 {
        let d = call(router, "GET", url, c, None).await.2;
        if d["status"] == status {
            return d;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("task never reached {status}");
}

#[sqlx::test(migrations = "./migrations")]
async fn rerun_and_cancel(db: PgPool) {
    corvia_server::prepare(&db).await.unwrap();
    let st = AppState::new(db.clone(), false, "t".into());
    let router = app(st.clone(), "/nonexistent");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = app(st, "/nonexistent");
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let (cookie, ws) = setup_admin(&router, "t").await;
    let c = Some(cookie.as_str());
    let tasks = format!("/api/w/{ws}/tasks");
    let post = |url: String| {
        let router = router.clone();
        let cookie = cookie.clone();
        async move { call(&router, "POST", &url, Some(&cookie), None).await.0 }
    };

    // the seeded reviewer is a review agent
    let agents = call(&router, "GET", &format!("/api/w/{ws}/agents"), c, None)
        .await
        .2;
    let reviewer = agents
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "reviewer")
        .unwrap();
    assert_eq!(reviewer["review"], true);

    // a queued run (no runner yet) can be canceled and is never dispatched
    let queued = call(
        &router,
        "POST",
        &tasks,
        c,
        Some(json!({"body": "never runs"})),
    )
    .await
    .2["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(post(format!("{tasks}/{queued}/cancel")).await, 204);
    assert_eq!(
        call(&router, "GET", &format!("{tasks}/{queued}"), c, None)
            .await
            .2["status"],
        "canceled"
    );
    assert_eq!(post(format!("{tasks}/{queued}/cancel")).await, 409);

    let code = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/runners/pairing"),
        c,
        None,
    )
    .await
    .2["code"]
        .as_str()
        .unwrap()
        .to_string();
    let mut pairing = dial(&addr, &format!("Pair {code}")).await.unwrap();
    let ServerMsg::Paired { token } = recv(&mut pairing).await else {
        panic!()
    };
    let mut runner = dial(&addr, &format!("Bearer {token}")).await.unwrap();
    let clis = vec![CliInfo {
        name: "claude".into(),
        version: "1".into(),
        models: vec![],
    }];
    send(
        &mut runner,
        &RunnerMsg::Hello {
            version: "0".into(),
            clis,
            skills: vec![],
            projects: vec![],
        },
    )
    .await;

    let id = call(&router, "POST", &tasks, c, Some(json!({"body": "work"})))
        .await
        .2["id"]
        .as_str()
        .unwrap()
        .to_string();
    let task_url = format!("{tasks}/{id}");
    let ServerMsg::Dispatch { run_id: first, .. } = recv(&mut runner).await else {
        panic!("canceled task was dispatched")
    };
    assert_eq!(post(format!("{task_url}/rerun")).await, 409); // still running
    send(
        &mut runner,
        &RunnerMsg::Event {
            run_id: first.clone(),
            event: RunEvent::Done,
        },
    )
    .await;
    wait_for(&router, &task_url, c, "done").await;
    assert_eq!(post(format!("{task_url}/cancel")).await, 409); // nothing to cancel

    // re-run makes a second run; cancel it while running
    assert_eq!(post(format!("{task_url}/rerun")).await, 201);
    let ServerMsg::Dispatch { run_id: second, .. } = recv(&mut runner).await else {
        panic!()
    };
    assert_ne!(first, second);
    assert_eq!(post(format!("{task_url}/cancel")).await, 204);
    let ServerMsg::Cancel { run_id } = recv(&mut runner).await else {
        panic!("runner not told to cancel")
    };
    assert_eq!(run_id, second);

    // events the runner sends after the cancel don't revive the run
    let late = RunEvent::StepStart {
        idx: 0,
        agent: "coder".into(),
        instruction: "x".into(),
    };
    send(
        &mut runner,
        &RunnerMsg::Event {
            run_id: second.clone(),
            event: late,
        },
    )
    .await;
    send(
        &mut runner,
        &RunnerMsg::Event {
            run_id: second.clone(),
            event: RunEvent::Failed {
                error: "취소됨".into(),
            },
        },
    )
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let detail = call(&router, "GET", &task_url, c, None).await.2;
    assert_eq!(
        (
            detail["status"].as_str(),
            detail["steps"].as_array().unwrap().len()
        ),
        (Some("canceled"), 0)
    );
    let history: Vec<_> = detail["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["status"].as_str().unwrap())
        .collect();
    assert_eq!(history, ["done", "canceled"]);

    // an earlier run is still viewable
    let old = call(&router, "GET", &format!("{task_url}?run={first}"), c, None)
        .await
        .2;
    assert_eq!(old["status"], "done");
}

/// Server + admin + a paired runner with the given projects.
async fn start_with_runner(
    db: PgPool,
    projects: Vec<ProjectInfo>,
) -> (axum::Router, String, String, Ws) {
    corvia_server::prepare(&db).await.unwrap();
    let st = AppState::new(db, false, "t".into());
    let router = app(st.clone(), "/nonexistent");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server = app(st, "/nonexistent");
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let (cookie, ws) = setup_admin(&router, "t").await;
    let code = call(
        &router,
        "POST",
        &format!("/api/w/{ws}/runners/pairing"),
        Some(&cookie),
        None,
    )
    .await
    .2["code"]
        .as_str()
        .unwrap()
        .to_string();
    let mut pairing = dial(&addr, &format!("Pair {code}")).await.unwrap();
    let ServerMsg::Paired { token } = recv(&mut pairing).await else {
        panic!()
    };
    let mut runner = dial(&addr, &format!("Bearer {token}")).await.unwrap();
    let clis = vec![CliInfo {
        name: "claude".into(),
        version: "1".into(),
        models: vec![],
    }];
    send(
        &mut runner,
        &RunnerMsg::Hello {
            version: "0".into(),
            clis,
            skills: vec![],
            projects,
        },
    )
    .await;
    for _ in 0..50 {
        let r = call(
            &router,
            "GET",
            &format!("/api/w/{ws}/runners"),
            Some(&cookie),
            None,
        )
        .await
        .2;
        if r[0]["online"] == true {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    (router, cookie, ws, runner)
}

#[sqlx::test(migrations = "./migrations")]
async fn project_pull_request(db: PgPool) {
    let app_project = ProjectInfo {
        name: "app".into(),
        path: "/src/app".into(),
        branch: "main".into(),
    };
    let (router, cookie, ws, mut runner) = start_with_runner(db, vec![app_project]).await;
    let c = Some(cookie.as_str());
    let projects = call(&router, "GET", &format!("/api/w/{ws}/projects"), c, None)
        .await
        .2;
    let runner_id = projects[0]["runner_id"].as_str().unwrap().to_string();
    let body = json!({"body": "add hello\nwith details", "project": {"runner_id": runner_id, "name": "app"}});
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
    let task_url = format!("/api/w/{ws}/tasks/{id}");
    let ServerMsg::Dispatch { run_id, .. } = recv(&mut runner).await else {
        panic!()
    };
    let changes = RunEvent::Changes {
        branch: "corvia/x".into(),
        base_branch: "main".into(),
        base_commit: "c".into(),
        stat: " a | 1 +".into(),
        diff: "+a".into(),
    };
    for event in [changes, RunEvent::Done] {
        send(
            &mut runner,
            &RunnerMsg::Event {
                run_id: run_id.clone(),
                event,
            },
        )
        .await;
    }
    wait_for(&router, &task_url, c, "review").await;

    assert_eq!(
        call(
            &router,
            "POST",
            &format!("{task_url}/apply"),
            c,
            Some(json!({"action": "pr"}))
        )
        .await
        .0,
        202
    );
    let ServerMsg::Apply {
        action,
        title,
        body,
        ..
    } = recv(&mut runner).await
    else {
        panic!()
    };
    assert_eq!(
        (action, title.as_str()),
        (ApplyAction::Pr, "corvia: add hello")
    );
    assert!(body.contains("with details") && body.contains("a | 1 +") && body.contains(&run_id));

    // a non-URL "success" message is kept as text but never becomes the link
    let bogus = RunnerMsg::ApplyResult {
        run_id: run_id.clone(),
        action,
        ok: true,
        message: "javascript:alert(1)".into(),
    };
    send(&mut runner, &bogus).await;
    let d = wait_for(&router, &task_url, c, "pr").await;
    assert_eq!(d["pr_url"], serde_json::Value::Null);

    // re-run is allowed after a PR; the next PR's URL is stored
    assert_eq!(
        call(&router, "POST", &format!("{task_url}/rerun"), c, None)
            .await
            .0,
        201
    );
    let ServerMsg::Dispatch { run_id, .. } = recv(&mut runner).await else {
        panic!()
    };
    let changes = RunEvent::Changes {
        branch: "corvia/y".into(),
        base_branch: "main".into(),
        base_commit: "c".into(),
        stat: String::new(),
        diff: "+b".into(),
    };
    for event in [changes, RunEvent::Done] {
        send(
            &mut runner,
            &RunnerMsg::Event {
                run_id: run_id.clone(),
                event,
            },
        )
        .await;
    }
    wait_for(&router, &task_url, c, "review").await;
    call(
        &router,
        "POST",
        &format!("{task_url}/apply"),
        c,
        Some(json!({"action": "pr"})),
    )
    .await;
    let ServerMsg::Apply { .. } = recv(&mut runner).await else {
        panic!()
    };
    let url = "https://github.com/acme/app/pull/7";
    send(
        &mut runner,
        &RunnerMsg::ApplyResult {
            run_id,
            action: ApplyAction::Pr,
            ok: true,
            message: url.into(),
        },
    )
    .await;
    assert_eq!(wait_for(&router, &task_url, c, "pr").await["pr_url"], url);
}

#[sqlx::test(migrations = "./migrations")]
async fn workspace_skills_travel_with_runs(db: PgPool) {
    let (router, cookie, ws, mut runner) = start_with_runner(db, vec![]).await;
    let c = Some(cookie.as_str());
    let skills = format!("/api/w/{ws}/skills");

    // CRUD + validation
    let tdd = json!({"name": "tdd", "description": "tests first", "body": "테스트를 먼저 쓴다."});
    assert_eq!(
        call(&router, "POST", &skills, c, Some(tdd.clone())).await.0,
        201
    );
    assert_eq!(call(&router, "POST", &skills, c, Some(tdd)).await.0, 409);
    for bad in [
        json!({"name": "Bad Name", "body": "x"}),
        json!({"name": "import", "body": "x"}),
        json!({"name": "x", "body": " "}),
    ] {
        assert_eq!(call(&router, "POST", &skills, c, Some(bad)).await.0, 400);
    }
    let edit = json!({"name": "ignored", "description": "d", "body": "테스트를 먼저, 작게 쓴다."});
    assert_eq!(
        call(&router, "PUT", &format!("{skills}/tdd"), c, Some(edit))
            .await
            .0,
        204
    );
    assert_eq!(
        call(&router, "GET", &format!("{skills}/tdd"), c, None)
            .await
            .2["body"],
        "테스트를 먼저, 작게 쓴다."
    );
    // the server only fetches from GitHub
    let evil = json!({"url": "https://169.254.169.254/latest/meta-data/SKILL.md"});
    assert_eq!(
        call(&router, "POST", &format!("{skills}/import"), c, Some(evil))
            .await
            .0,
        400
    );

    // coder uses code-style (seeded) and now tdd; the dispatch carries both documents
    let agents = format!("/api/w/{ws}/agents");
    let mut coder = call(&router, "GET", &format!("{agents}/coder"), c, None)
        .await
        .2;
    coder["skills"] = json!(["code-style", "tdd", "only-on-some-runner"]);
    assert_eq!(
        call(&router, "PUT", &format!("{agents}/coder"), c, Some(coder))
            .await
            .0,
        200
    );
    call(
        &router,
        "POST",
        &format!("/api/w/{ws}/tasks"),
        c,
        Some(json!({"body": "x"})),
    )
    .await;
    let ServerMsg::Dispatch { skills: sent, .. } = recv(&mut runner).await else {
        panic!()
    };
    assert_eq!(sent.keys().collect::<Vec<_>>(), ["code-style", "tdd"]); // installed-only skills aren't sent
    assert_eq!(sent["tdd"], "테스트를 먼저, 작게 쓴다.");

    assert_eq!(
        call(&router, "DELETE", &format!("{skills}/tdd"), c, None)
            .await
            .0,
        204
    );
    assert_eq!(
        call(&router, "GET", &format!("{skills}/tdd"), c, None)
            .await
            .0,
        404
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn one_off_overrides(db: PgPool) {
    // the runner has only claude: the seeded reviewer (codex) is left out unless moved for this task
    let (router, cookie, ws, mut runner) = start_with_runner(db, vec![]).await;
    let c = Some(cookie.as_str());
    let tasks = format!("/api/w/{ws}/tasks");
    for bad in [
        json!({"body": "x", "overrides": {"ghost": {"cli": "claude"}}}),
        json!({"body": "x", "overrides": {"reviewer": {"cli": "bash"}}}),
        json!({"body": "x", "overrides": {"reviewer": {"model": "--yolo"}}}),
    ] {
        assert_eq!(call(&router, "POST", &tasks, c, Some(bad)).await.0, 400);
    }
    let body = json!({"body": "x", "overrides": {"reviewer": {"cli": "claude"}, "coder": {"model": "opus"}}});
    assert_eq!(call(&router, "POST", &tasks, c, Some(body)).await.0, 201);
    let ServerMsg::Dispatch { agents, .. } = recv(&mut runner).await else {
        panic!()
    };
    let get = |n: &str| agents.iter().find(|a| a.name == n).unwrap();
    assert_eq!(
        (
            get("reviewer").cli.as_str(),
            get("reviewer").model.as_deref()
        ),
        ("claude", None)
    );
    assert_eq!(get("coder").model.as_deref(), Some("opus"));
    // the office's own settings are untouched
    let reviewer = call(
        &router,
        "GET",
        &format!("/api/w/{ws}/agents/reviewer"),
        c,
        None,
    )
    .await
    .2;
    assert_ne!(reviewer["cli"], "claude");
}
