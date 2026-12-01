//! Connected runners: the WebSocket endpoint they dial, dispatch of queued runs, and run events.
use crate::{auth, ApiError, AppState};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use crew_core::{
    agent::Agent,
    protocol::{RunEvent, RunnerMsg, ServerMsg},
};
use futures_util::{stream::SplitStream, SinkExt, StreamExt};
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Mutex,
    time::Duration,
};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone)]
struct Conn {
    id: Uuid,
    workspace_id: Uuid,
    name: String,
    clis: Vec<String>,
    tx: mpsc::UnboundedSender<ServerMsg>,
}

/// runner_id -> its live connection.
#[derive(Default)]
pub struct Hub {
    conns: Mutex<HashMap<Uuid, Conn>>,
}

impl Hub {
    pub fn is_online(&self, runner_id: Uuid) -> bool {
        self.conns.lock().unwrap().contains_key(&runner_id)
    }

    /// Drops the connection; its writer ends and the socket closes.
    pub fn kick(&self, runner_id: Uuid) {
        self.conns.lock().unwrap().remove(&runner_id);
    }

    // ponytail: first connected runner of the workspace; balance by load when a team runs several.
    fn pick(&self, workspace_id: Uuid) -> Option<(Uuid, Conn)> {
        let conns = self.conns.lock().unwrap();
        conns
            .iter()
            .find(|(_, c)| c.workspace_id == workspace_id)
            .map(|(id, c)| (*id, c.clone()))
    }

    /// Removes the entry only if it is still this connection (the runner may have reconnected).
    fn remove_if(&self, runner_id: Uuid, conn_id: Uuid) -> bool {
        let mut conns = self.conns.lock().unwrap();
        let ours = conns.get(&runner_id).is_some_and(|c| c.id == conn_id);
        if ours {
            conns.remove(&runner_id);
        }
        ours
    }
}

const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// 8 chars, 40 random bits. Valid 10 minutes, single use.
pub fn new_pairing_code() -> String {
    let b = Uuid::new_v4().into_bytes();
    // skip bytes 6 and 8: they carry the UUID version/variant bits
    [0, 1, 2, 3, 4, 5, 10, 11]
        .iter()
        .map(|&i| CODE_ALPHABET[(b[i] % 32) as usize] as char)
        .collect()
}

pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// `GET /api/runner/ws`, authenticated by `Authorization: Bearer <token>` or `Pair <code>`.
pub async fn runner_ws(
    State(st): State<AppState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let authz = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let unauthorized = |m: &str| ApiError::new(StatusCode::UNAUTHORIZED, m);

    if let Some(code) = authz.strip_prefix("Pair ") {
        let name: String = headers
            .get("x-crew-runner-name")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("runner")
            .chars()
            .take(64)
            .collect();
        let ws_id: Uuid = sqlx::query_scalar(
            "DELETE FROM pairing_codes WHERE code_hash = $1 AND expires_at > now() RETURNING workspace_id",
        )
        .bind(auth::token_hash(&normalize_code(code)))
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(|| unauthorized("invalid or expired pairing code"))?;
        let token = auth::new_token();
        sqlx::query("INSERT INTO runners (workspace_id, name, token_hash) VALUES ($1, $2, $3)")
            .bind(ws_id)
            .bind(name.trim())
            .bind(auth::token_hash(&token))
            .execute(&st.db)
            .await?;
        return Ok(ws.on_upgrade(move |mut socket| async move {
            let msg = serde_json::to_string(&ServerMsg::Paired { token }).unwrap();
            let _ = socket.send(Message::Text(msg.into())).await;
            let _ = socket.send(Message::Close(None)).await;
        }));
    }

    let token = authz
        .strip_prefix("Bearer ")
        .ok_or_else(|| unauthorized("runner token required"))?;
    let (runner_id, ws_id, name): (Uuid, Uuid, String) =
        sqlx::query_as("SELECT id, workspace_id, name FROM runners WHERE token_hash = $1")
            .bind(auth::token_hash(token))
            .fetch_optional(&st.db)
            .await?
            .ok_or_else(|| unauthorized("unknown runner token"))?;
    Ok(ws.on_upgrade(move |socket| async move {
        if let Err(e) = serve(st, runner_id, ws_id, name, socket).await {
            eprintln!("runner {runner_id}: {e}");
        }
    }))
}

async fn next_msg(stream: &mut SplitStream<WebSocket>) -> Result<Option<RunnerMsg>, String> {
    match stream.next().await {
        None | Some(Ok(Message::Close(_))) => Err("closed".into()),
        Some(Err(e)) => Err(e.to_string()),
        Some(Ok(Message::Text(t))) => serde_json::from_str(&t)
            .map(Some)
            .map_err(|e| format!("bad message: {e}")),
        Some(Ok(_)) => Ok(None), // ping / pong: still counts as alive
    }
}

async fn serve(
    st: AppState,
    runner_id: Uuid,
    workspace_id: Uuid,
    name: String,
    socket: WebSocket,
) -> Result<(), String> {
    let (mut sink, mut stream) = socket.split();

    let hello = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(m) = next_msg(&mut stream).await? {
                return Ok::<_, String>(m);
            }
        }
    })
    .await
    .map_err(|_| "no hello within 30s")??;
    let RunnerMsg::Hello {
        version,
        clis,
        skills,
    } = hello
    else {
        return Err("first message must be hello".into());
    };
    let info = serde_json::json!({ "version": version, "clis": clis, "skills": skills });
    let db_err = |e: sqlx::Error| e.to_string();
    sqlx::query("UPDATE runners SET info = $2, last_seen_at = now() WHERE id = $1")
        .bind(runner_id)
        .bind(info)
        .execute(&st.db)
        .await
        .map_err(db_err)?;
    // A runner that (re)connects has dropped whatever it was running before.
    fail_running(&st.db, Some(runner_id), "runner reconnected")
        .await
        .map_err(db_err)?;

    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMsg>();
    let conn_id = Uuid::new_v4();
    let clis = clis.into_iter().map(|c| c.name).collect();
    st.hub.conns.lock().unwrap().insert(
        runner_id,
        Conn {
            id: conn_id,
            workspace_id,
            name,
            clis,
            tx,
        },
    );
    if let Err(e) = dispatch_pending(&st, workspace_id).await {
        eprintln!("dispatch: {e}");
    }

    let mut writer = tokio::spawn(async move {
        let mut ping = tokio::time::interval(Duration::from_secs(30));
        loop {
            let msg = tokio::select! {
                m = rx.recv() => match m {
                    Some(m) => Message::Text(serde_json::to_string(&m).unwrap().into()),
                    None => break, // kicked
                },
                _ = ping.tick() => Message::Ping(Default::default()),
            };
            if sink.send(msg).await.is_err() {
                break;
            }
        }
        let _ = sink.send(Message::Close(None)).await;
    });

    let result = loop {
        tokio::select! {
            _ = &mut writer => break Ok(()),
            m = tokio::time::timeout(Duration::from_secs(75), next_msg(&mut stream)) => match m {
                Err(_) => break Err("no traffic for 75s".to_string()),
                Ok(Err(e)) => break Err(e),
                Ok(Ok(Some(RunnerMsg::Event { run_id, event }))) => {
                    let Ok(run_id) = run_id.parse() else { continue };
                    if let Err(e) = handle_event(&st.db, runner_id, run_id, event).await {
                        eprintln!("run {run_id}: {e}");
                    }
                }
                Ok(Ok(_)) => {}
            }
        }
    };
    writer.abort();
    if st.hub.remove_if(runner_id, conn_id) {
        let _ = fail_running(&st.db, Some(runner_id), "runner disconnected").await;
        let _ = sqlx::query("UPDATE runners SET last_seen_at = now() WHERE id = $1")
            .bind(runner_id)
            .execute(&st.db)
            .await;
    }
    result.or_else(|e| if e == "closed" { Ok(()) } else { Err(e) })
}

/// Fails running runs (of one runner, or all) and their running steps.
pub async fn fail_running(
    db: &PgPool,
    runner_id: Option<Uuid>,
    why: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH f AS (
            UPDATE runs SET status = 'failed', error = $2, finished_at = now()
            WHERE status = 'running' AND ($1::uuid IS NULL OR runner_id = $1) RETURNING id
         )
         UPDATE steps SET status = 'failed', finished_at = now()
         WHERE status = 'running' AND run_id IN (SELECT id FROM f)",
    )
    .bind(runner_id)
    .bind(why)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn load_agents(db: &PgPool, workspace_id: Uuid) -> Result<Vec<Agent>, sqlx::Error> {
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Vec<String>,
        Option<i32>,
        String,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT name, description, cli, model, skills, timeout_secs, persona
         FROM agents WHERE workspace_id = $1 ORDER BY name",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(name, description, cli, model, skills, timeout, persona)| Agent {
                name,
                cli,
                model,
                description,
                skills,
                timeout_secs: timeout.map(|t| t as u64),
                persona,
            },
        )
        .collect())
}

/// Sends queued runs of the workspace to a connected runner, if any.
/// Agents whose CLI the runner lacks are left out (and noted); no orchestrator means the run fails.
pub async fn dispatch_pending(st: &AppState, workspace_id: Uuid) -> Result<(), sqlx::Error> {
    let Some((runner_id, conn)) = st.hub.pick(workspace_id) else {
        return Ok(());
    };
    let queued: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT r.id, t.body FROM runs r JOIN tasks t ON t.id = r.task_id
         WHERE r.workspace_id = $1 AND r.status = 'queued' ORDER BY r.created_at",
    )
    .bind(workspace_id)
    .fetch_all(&st.db)
    .await?;
    if queued.is_empty() {
        return Ok(());
    }

    let (team, missing): (Vec<Agent>, Vec<Agent>) = load_agents(&st.db, workspace_id)
        .await?
        .into_iter()
        .partition(|a| conn.clis.contains(&a.cli));
    let notice = (!missing.is_empty()).then(|| {
        let names: Vec<_> = missing
            .iter()
            .map(|a| format!("{}({})", a.name, a.cli))
            .collect();
        format!("러너 {}에 없는 CLI라 제외: {}", conn.name, names.join(", "))
    });
    let error = (!team.iter().any(|a| a.name == "orchestrator"))
        .then(|| format!("orchestrator를 실행할 CLI가 러너 {}에 없습니다", conn.name));
    let snapshot: BTreeMap<&str, &Agent> = team.iter().map(|a| (a.name.as_str(), a)).collect();
    let snapshot = serde_json::to_value(snapshot).unwrap();

    for (run_id, task) in queued {
        let status = if error.is_some() { "failed" } else { "running" };
        let claimed = sqlx::query(
            "UPDATE runs SET status = $2, runner_id = $3, agents = $4, notice = $5, error = $6, started_at = now(),
                 finished_at = CASE WHEN $2 = 'failed' THEN now() END
             WHERE id = $1 AND status = 'queued'",
        )
        .bind(run_id)
        .bind(status)
        .bind(runner_id)
        .bind(&snapshot)
        .bind(&notice)
        .bind(&error)
        .execute(&st.db)
        .await?
        .rows_affected()
            == 1;
        if !claimed || error.is_some() {
            continue;
        }
        let msg = ServerMsg::Dispatch {
            run_id: run_id.to_string(),
            task,
            agents: team.clone(),
        };
        if conn.tx.send(msg).is_err() {
            finish(
                &st.db,
                runner_id,
                run_id,
                "failed",
                Some("runner disconnected"),
            )
            .await?;
        }
    }
    Ok(())
}

async fn finish(
    db: &PgPool,
    runner_id: Uuid,
    run_id: Uuid,
    status: &str,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH f AS (
            UPDATE runs SET status = $3, error = $4, finished_at = now()
            WHERE id = $1 AND runner_id = $2 AND status = 'running' RETURNING id
         )
         UPDATE steps SET status = 'failed', finished_at = now()
         WHERE status = 'running' AND run_id IN (SELECT id FROM f)",
    )
    .bind(run_id)
    .bind(runner_id)
    .bind(status)
    .bind(error)
    .execute(db)
    .await?;
    Ok(())
}

/// Every write checks the run is still running on *this* runner,
/// so a runner can't touch runs of other runners or workspaces.
async fn handle_event(
    db: &PgPool,
    runner_id: Uuid,
    run_id: Uuid,
    event: RunEvent,
) -> Result<(), sqlx::Error> {
    match event {
        RunEvent::Plan { text } => {
            sqlx::query(
                "UPDATE runs SET plan = $3 WHERE id = $1 AND runner_id = $2 AND status = 'running'",
            )
            .bind(run_id)
            .bind(runner_id)
            .bind(text)
            .execute(db)
            .await?;
        }
        RunEvent::StepStart {
            idx,
            agent,
            instruction,
        } => {
            sqlx::query(
                "INSERT INTO steps (run_id, idx, agent_name, agent_snapshot, instruction)
                 SELECT id, $3, $4, agents -> $4, $5 FROM runs
                 WHERE id = $1 AND runner_id = $2 AND status = 'running'
                 ON CONFLICT DO NOTHING",
            )
            .bind(run_id)
            .bind(runner_id)
            .bind(idx as i32)
            .bind(agent)
            .bind(instruction)
            .execute(db)
            .await?;
        }
        RunEvent::StepDone { idx, output } => {
            sqlx::query(
                "UPDATE steps SET output = $4, status = 'done', finished_at = now()
                 WHERE run_id = $1 AND idx = $3 AND EXISTS (
                     SELECT 1 FROM runs WHERE id = $1 AND runner_id = $2 AND status = 'running')",
            )
            .bind(run_id)
            .bind(runner_id)
            .bind(idx as i32)
            .bind(output)
            .execute(db)
            .await?;
        }
        RunEvent::Failed { error } => finish(db, runner_id, run_id, "failed", Some(&error)).await?,
        RunEvent::Done => finish(db, runner_id, run_id, "done", None).await?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn pairing_codes() {
        let c = super::new_pairing_code();
        assert_eq!(c.len(), 8);
        assert!(c.bytes().all(|b| super::CODE_ALPHABET.contains(&b)));
        assert_eq!(super::normalize_code(" abcd-efgh "), "ABCDEFGH");
    }
}
