//! Pair a runner over a real WebSocket, dispatch a task to it, report events back.
mod common;
use common::{call, setup_admin};
use crew_core::protocol::{CliInfo, RunEvent, RunnerMsg, ServerMsg};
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
        },
    )
    .await;
    let ServerMsg::Dispatch {
        run_id,
        task,
        agents,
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
