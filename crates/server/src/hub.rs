//! Connected runners: the WebSocket endpoint they dial, dispatch of queued runs, and run events.
use crate::{
    auth,
    i18n::{Lang, LANG},
    ApiError, AppState,
};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use corvia_core::{
    agent::Agent,
    protocol::{ApplyAction, RunEvent, RunnerMsg, ServerMsg},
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
    projects: Vec<String>,
    tx: mpsc::UnboundedSender<ServerMsg>,
}

/// runner_id -> its live connection.
#[derive(Default)]
pub struct Hub {
    conns: Mutex<HashMap<Uuid, Conn>>,
}

impl Hub {
    pub fn any_online(&self, workspace_id: Uuid) -> bool {
        self.conns
            .lock()
            .unwrap()
            .values()
            .any(|c| c.workspace_id == workspace_id)
    }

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

    fn get(&self, runner_id: Uuid) -> Option<Conn> {
        self.conns.lock().unwrap().get(&runner_id).cloned()
    }

    /// Sends to a connected runner; false if it is offline.
    pub fn send(&self, runner_id: Uuid, msg: ServerMsg) -> bool {
        self.get(runner_id).is_some_and(|c| c.tx.send(msg).is_ok())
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
            .get("x-corvia-runner-name")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("runner")
            .chars()
            .take(64)
            .collect();
        let token = auth::new_token();
        // one statement: the code is used up, and the runner is added only while whoever made
        // the code is still a member (removing them and pairing can't interleave)
        sqlx::query_scalar::<_, Uuid>(
            "WITH c AS (DELETE FROM pairing_codes WHERE code_hash = $1 AND expires_at > now()
                        RETURNING workspace_id, created_by)
             INSERT INTO runners (workspace_id, name, token_hash, created_by)
             SELECT workspace_id, $2, $3, created_by FROM c
             WHERE created_by IS NULL OR EXISTS (SELECT 1 FROM memberships m
                   WHERE m.user_id = c.created_by AND m.workspace_id = c.workspace_id)
             RETURNING id",
        )
        .bind(auth::token_hash(&normalize_code(code)))
        .bind(name.trim())
        .bind(auth::token_hash(&token))
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(|| unauthorized("invalid or expired pairing code"))?;
        return Ok(ws.on_upgrade(move |mut socket| async move {
            let msg = serde_json::to_string(&ServerMsg::Paired { token }).unwrap();
            let _ = socket.send(Message::Text(msg.into())).await;
            let _ = socket.send(Message::Close(None)).await;
        }));
    }

    let token = authz
        .strip_prefix("Bearer ")
        .ok_or_else(|| unauthorized("runner token required"))?;
    let (runner_id, ws_id, name): (Uuid, Uuid, String) = sqlx::query_as(
        // a runner works only while whoever paired it is still a member
        "SELECT id, workspace_id, name FROM runners r WHERE token_hash = $1
             AND (created_by IS NULL OR EXISTS (SELECT 1 FROM memberships m
                  WHERE m.user_id = r.created_by AND m.workspace_id = r.workspace_id))",
    )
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
        projects,
    } = hello
    else {
        return Err("first message must be hello".into());
    };
    let info = serde_json::json!({ "version": version, "clis": clis, "skills": skills, "projects": projects });
    let db_err = |e: sqlx::Error| e.to_string();
    sqlx::query("UPDATE runners SET info = $2, last_seen_at = now() WHERE id = $1")
        .bind(runner_id)
        .bind(info)
        .execute(&st.db)
        .await
        .map_err(db_err)?;
    // A runner that (re)connects has dropped whatever it was running before.
    fail_running(
        &mut *st.db.acquire().await.map_err(db_err)?,
        Some(runner_id),
        "runner reconnected",
    )
    .await
    .map_err(db_err)?;

    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMsg>();
    let conn_id = Uuid::new_v4();
    let clis = clis.into_iter().map(|c| c.name).collect();
    let projects = projects.into_iter().map(|p| p.name).collect();
    st.hub.conns.lock().unwrap().insert(
        runner_id,
        Conn {
            id: conn_id,
            workspace_id,
            name,
            clis,
            projects,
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
                Ok(Ok(Some(RunnerMsg::ApplyResult { run_id, action, ok, message }))) => {
                    let Ok(run_id) = run_id.parse() else { continue };
                    if let Err(e) = apply_result(&st.db, runner_id, run_id, action, ok, &message).await {
                        eprintln!("run {run_id}: {e}");
                    }
                }
                Ok(Ok(_)) => {}
            }
        }
    };
    writer.abort();
    if st.hub.remove_if(runner_id, conn_id) {
        if let Ok(mut c) = st.db.acquire().await {
            let _ = fail_running(&mut c, Some(runner_id), "runner disconnected").await;
        }
        let _ = sqlx::query("UPDATE runners SET last_seen_at = now() WHERE id = $1")
            .bind(runner_id)
            .execute(&st.db)
            .await;
    }
    result.or_else(|e| if e == "closed" { Ok(()) } else { Err(e) })
}

/// Fails running runs (of one runner, or all) and their running steps.
pub async fn fail_running(
    db: &mut sqlx::PgConnection,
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
    .execute(&mut *db)
    .await?;
    // An interrupted merge/discard goes back to review so it can be retried.
    sqlx::query(
        "UPDATE runs SET status = 'review', result = $2
         WHERE status = 'applying' AND ($1::uuid IS NULL OR runner_id = $1)",
    )
    .bind(runner_id)
    .bind(why)
    .execute(&mut *db)
    .await?;
    Ok(())
}

pub async fn load_agents(db: &PgPool, office_id: Uuid) -> Result<Vec<Agent>, sqlx::Error> {
    Ok(crate::agents::load(db, office_id)
        .await?
        .into_iter()
        .map(|a| a.agent)
        .collect())
}

async fn fail_queued(db: &PgPool, run_id: Uuid, error: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE runs SET status = 'failed', error = $2, finished_at = now() WHERE id = $1 AND status = 'queued'")
        .bind(run_id)
        .bind(error)
        .execute(db)
        .await?;
    Ok(())
}

/// Sends queued runs of the workspace to connected runners. A project run goes only to
/// the runner that owns the project (it waits while that runner is offline).
/// Agents whose CLI the runner lacks are left out (and noted); no orchestrator means the run fails.
pub async fn dispatch_pending(st: &AppState, workspace_id: Uuid) -> Result<(), sqlx::Error> {
    type Queued = (
        Uuid,
        String,
        Option<Uuid>,
        Option<String>,
        Option<Uuid>,
        sqlx::types::Json<BTreeMap<String, crate::work::Override>>,
        String,
    );
    let queued: Vec<Queued> = sqlx::query_as(
        "SELECT r.id, t.body, t.project_runner_id, t.project_name,
                COALESCE(t.office_id, (SELECT id FROM offices WHERE workspace_id = $1 ORDER BY created_at LIMIT 1)),
                t.overrides, t.lang
         FROM runs r JOIN tasks t ON t.id = r.task_id
         WHERE r.workspace_id = $1 AND r.status = 'queued' ORDER BY r.created_at",
    )
    .bind(workspace_id)
    .fetch_all(&st.db)
    .await?;
    // each office's team, loaded once
    let mut teams: HashMap<Uuid, Vec<Agent>> = HashMap::new();

    for (run_id, task, project_runner, project, office, overrides, lang) in queued {
        let row = (run_id, task, project_runner, project, office, overrides);
        // failures and prompts in the language the task was written in
        LANG.scope(
            Lang::from_code(&lang),
            dispatch_one(st, workspace_id, &mut teams, row),
        )
        .await?;
    }
    Ok(())
}

type Row = (
    Uuid,
    String,
    Option<Uuid>,
    Option<String>,
    Option<Uuid>,
    sqlx::types::Json<BTreeMap<String, crate::work::Override>>,
);

async fn dispatch_one(
    st: &AppState,
    workspace_id: Uuid,
    teams: &mut HashMap<Uuid, Vec<Agent>>,
    (run_id, task, project_runner, project, office, overrides): Row,
) -> Result<(), sqlx::Error> {
    let Some(office) = office else {
        fail_queued(
            &st.db,
            run_id,
            &tr!(
                "오피스가 없습니다",
                "The office no longer exists",
                "オフィスがありません"
            ),
        )
        .await?;
        return Ok(());
    };
    if let std::collections::hash_map::Entry::Vacant(e) = teams.entry(office) {
        e.insert(load_agents(&st.db, office).await?);
    }
    // this task's one-off settings over the office's team
    let mut agents = teams[&office].clone();
    for a in &mut agents {
        if let Some(o) = overrides.get(&a.name) {
            o.apply(a);
        }
    }
    let target = match (&project, project_runner) {
        (None, _) => st.hub.pick(workspace_id),
        (Some(_), Some(rid)) => st.hub.get(rid).map(|c| (rid, c)),
        (Some(_), None) => {
            fail_queued(
                &st.db,
                run_id,
                &tr!(
                    "프로젝트가 있던 러너가 제거되었습니다",
                    "The runner that had the project was removed",
                    "プロジェクトがあったランナーは削除されました"
                ),
            )
            .await?;
            return Ok(());
        }
    };
    let Some((runner_id, conn)) = target else {
        return Ok(()); // stays queued
    };
    if let Some(p) = &project {
        if !conn.projects.contains(p) {
            let r = &conn.name;
            let msg = tr!(
                "러너 {r}에 프로젝트 `{p}`가 등록되어 있지 않습니다",
                "Project `{p}` isn't registered on runner {r}",
                "ランナー {r} にプロジェクト `{p}` が登録されていません"
            );
            fail_queued(&st.db, run_id, &msg).await?;
            return Ok(());
        }
    }

    let (team, missing): (Vec<&Agent>, Vec<&Agent>) =
        agents.iter().partition(|a| conn.clis.contains(&a.cli));
    let notice = (!missing.is_empty()).then(|| {
        let names: Vec<_> = missing
            .iter()
            .map(|a| format!("{}({})", a.name, a.cli))
            .collect();
        let (r, names) = (&conn.name, names.join(", "));
        tr!(
            "러너 {r}에 없는 CLI라 제외: {names}",
            "Left out, runner {r} lacks their CLI: {names}",
            "ランナー {r} に CLI がないため除外: {names}"
        )
    });
    if !team.iter().any(|a| a.name == "orchestrator") {
        fail_queued(&st.db, run_id, &{
            let r = &conn.name;
            tr!(
                "orchestrator를 실행할 CLI가 러너 {r}에 없습니다",
                "Runner {r} has no CLI to run the orchestrator",
                "ランナー {r} に orchestrator を実行する CLI がありません"
            )
        })
        .await?;
        return Ok(());
    }
    let snapshot: BTreeMap<&str, &Agent> = team.iter().map(|a| (a.name.as_str(), *a)).collect();
    let claimed = sqlx::query(
            "UPDATE runs SET status = 'running', runner_id = $2, agents = $3, notice = $4, started_at = now()
             WHERE id = $1 AND status = 'queued'",
        )
        .bind(run_id)
        .bind(runner_id)
        .bind(serde_json::to_value(snapshot).unwrap())
        .bind(&notice)
        .execute(&st.db)
        .await?
        .rows_affected()
            == 1;
    if !claimed {
        return Ok(());
    }
    let names: Vec<&str> = team
        .iter()
        .flat_map(|a| a.skills.iter().map(String::as_str))
        .collect();
    let skills = crate::skills::bodies(&st.db, workspace_id, &names).await?;
    let agents = team.into_iter().cloned().collect();
    let msg = ServerMsg::Dispatch {
        run_id: run_id.to_string(),
        task,
        agents,
        project,
        skills,
        lang: crate::i18n::lang(),
    };
    if conn.tx.send(msg).is_err() {
        finish(
            &st.db,
            runner_id,
            run_id,
            "failed",
            Some(&tr!(
                "러너 연결이 끊겼습니다",
                "Runner disconnected",
                "ランナーとの接続が切れました"
            )),
        )
        .await?;
    }
    Ok(())
}

/// Ends a running run. `done` becomes `review` when the run left changes to look at.
async fn finish(
    db: &PgPool,
    runner_id: Uuid,
    run_id: Uuid,
    status: &str,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH f AS (
            UPDATE runs SET status = CASE WHEN $3 = 'done' AND branch IS NOT NULL THEN 'review' ELSE $3 END,
                            error = $4, finished_at = now()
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
        RunEvent::StepProgress { idx, text } => {
            sqlx::query(
                "UPDATE steps SET live = $4
                 WHERE run_id = $1 AND idx = $3 AND status = 'running' AND EXISTS (
                     SELECT 1 FROM runs WHERE id = $1 AND runner_id = $2 AND status = 'running')",
            )
            .bind(run_id)
            .bind(runner_id)
            .bind(idx as i32)
            .bind(text)
            .execute(db)
            .await?;
        }
        RunEvent::StepDone { idx, output } => {
            sqlx::query(
                "UPDATE steps SET output = $4, live = NULL, status = 'done', finished_at = now()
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
        RunEvent::Changes {
            branch,
            base_branch,
            base_commit,
            stat,
            diff,
        } => {
            sqlx::query(
                "UPDATE runs SET branch = $3, base_branch = $4, base_commit = $5, diff_stat = $6, diff = $7
                 WHERE id = $1 AND runner_id = $2 AND status = 'running'",
            )
            .bind(run_id)
            .bind(runner_id)
            .bind(branch)
            .bind(base_branch)
            .bind(base_commit)
            .bind(stat)
            .bind(diff)
            .execute(db)
            .await?;
        }
        RunEvent::Failed { error } => finish(db, runner_id, run_id, "failed", Some(&error)).await?,
        RunEvent::Done => finish(db, runner_id, run_id, "done", None).await?,
    }
    Ok(())
}

async fn apply_result(
    db: &PgPool,
    runner_id: Uuid,
    run_id: Uuid,
    action: ApplyAction,
    ok: bool,
    message: &str,
) -> Result<(), sqlx::Error> {
    let status = match (ok, action) {
        (false, _) => "review",
        (true, ApplyAction::Merge) => "applied",
        (true, ApplyAction::Discard) => "rejected",
        (true, ApplyAction::Pr) => "pr",
    };
    // Shown as a link in the web: only accept a plain https URL from the runner.
    let pr_url = (ok
        && action == ApplyAction::Pr
        && message.starts_with("https://")
        && !message.contains(char::is_whitespace))
    .then_some(message);
    sqlx::query(
        "UPDATE runs SET status = $3, result = $4, pr_url = COALESCE($5, pr_url)
         WHERE id = $1 AND runner_id = $2 AND status = 'applying'",
    )
    .bind(run_id)
    .bind(runner_id)
    .bind(status)
    .bind(message)
    .bind(pr_url)
    .execute(db)
    .await?;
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
