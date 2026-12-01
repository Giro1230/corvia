//! Pair a runner over a real WebSocket, dispatch a task to it, report events back.
mod common;
use common::{call, setup_admin};
use crew_core::protocol::{ApplyAction, CliInfo, ProjectInfo, RunEvent, RunnerMsg, ServerMsg};
use crew_server::{app, AppState};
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
    crew_server::prepare(&db).await.unwrap();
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
        ..
    } = recv(&mut runner).await
    else {
        panic!("expected dispatch")
    };
    assert_eq!(task, "do it");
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
    crew_server::prepare(&db).await.unwrap();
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
        branch: "crew/abcd1234".into(),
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
        (Some("crew/abcd1234"), Some("+print('hello')"))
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
        branch,
        base_branch,
        ..
    } = recv(&mut runner).await
    else {
        panic!()
    };
    assert_eq!(
        (action, branch.as_str(), base_branch.as_str()),
        (ApplyAction::Merge, "crew/abcd1234", "main")
    );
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
