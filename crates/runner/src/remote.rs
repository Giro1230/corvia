//! `crew runner login` and `crew runner`: pair with a Crew server, then run what it dispatches.
use crate::{run, scan};
use crew_core::{
    agent::{frontmatter, Agent},
    protocol::{CliInfo, RunEvent, RunnerMsg, ServerMsg, SkillInfo},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Error as WsError, Message},
};

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub server: String,
    pub token: String,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// `CREW_RUNNER_CONFIG`, else `~/.config/crew/runner.json`. Set it to run several runners on one PC.
pub fn config_path() -> PathBuf {
    std::env::var_os("CREW_RUNNER_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config/crew/runner.json"))
}

fn save_config(c: &Config) -> Result<(), String> {
    let path = config_path();
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600); // the token is a credential
    use std::io::Write;
    opts.open(&path)
        .and_then(|mut f| f.write_all(serde_json::to_string_pretty(c).unwrap().as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn load_config() -> Result<Config, String> {
    let path = config_path();
    let text = fs::read_to_string(&path).map_err(|_| {
        format!(
            "not paired yet: run `crew runner login <server-url> <code>` ({})",
            path.display()
        )
    })?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn ws_url(server: &str) -> Result<String, String> {
    let s = server.trim_end_matches('/');
    let base = if let Some(r) = s.strip_prefix("https://") {
        format!("wss://{r}")
    } else if let Some(r) = s.strip_prefix("http://") {
        format!("ws://{r}")
    } else {
        return Err("server url must start with http:// or https://".into());
    };
    Ok(format!("{base}/api/runner/ws"))
}

fn hostname() -> String {
    std::process::Command::new("hostname")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "runner".into())
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Err((fatal, message)): fatal means retrying won't help (bad token / code).
async fn connect(server: &str, authorization: &str) -> Result<Ws, (bool, String)> {
    let mut req = ws_url(server)
        .map_err(|e| (true, e))?
        .into_client_request()
        .map_err(|e| (true, e.to_string()))?;
    let h = req.headers_mut();
    h.insert(
        "authorization",
        HeaderValue::from_str(authorization).map_err(|e| (true, e.to_string()))?,
    );
    if let Ok(name) = HeaderValue::from_str(&hostname()) {
        h.insert("x-crew-runner-name", name);
    }
    match connect_async(req).await {
        Ok((ws, _)) => Ok(ws),
        Err(WsError::Http(res)) if res.status() == 401 => {
            let body = res
                .body()
                .as_deref()
                .map(String::from_utf8_lossy)
                .unwrap_or_default()
                .to_string();
            Err((true, format!("rejected by server (401) {body}")))
        }
        Err(e) => Err((false, e.to_string())),
    }
}

pub async fn login(server: &str, code: &str) -> Result<PathBuf, String> {
    let mut ws = connect(server, &format!("Pair {code}"))
        .await
        .map_err(|(_, e)| e)?;
    while let Some(msg) = ws.next().await {
        if let Message::Text(t) = msg.map_err(|e| e.to_string())? {
            if let Ok(ServerMsg::Paired { token }) = serde_json::from_str(&t) {
                save_config(&Config {
                    server: server.trim_end_matches('/').to_string(),
                    token,
                })?;
                return Ok(config_path());
            }
        }
    }
    Err("server closed the connection without pairing".into())
}

/// Connects and serves forever, reconnecting with backoff (2s → 30s).
pub async fn serve() -> Result<(), String> {
    let cfg = load_config()?;
    let mut backoff = 2;
    loop {
        let started = Instant::now();
        match session(&cfg).await {
            Ok(()) => eprintln!("disconnected"),
            Err((true, e)) => {
                return Err(format!(
                    "{e}\nrun `crew runner login` again if this runner was removed"
                ))
            }
            Err((false, e)) => eprintln!("connection error: {e}"),
        }
        if started.elapsed() > Duration::from_secs(60) {
            backoff = 2;
        }
        eprintln!("reconnecting in {backoff}s");
        tokio::time::sleep(Duration::from_secs(backoff)).await;
        backoff = (backoff * 2).min(30);
    }
}

fn installed_skill(paths: &HashMap<String, PathBuf>, name: &str) -> Result<String, String> {
    let dir = paths
        .get(name)
        .ok_or(format!("skill `{name}` is not installed on this runner"))?;
    let text =
        fs::read_to_string(dir.join("SKILL.md")).map_err(|e| format!("skill `{name}`: {e}"))?;
    Ok(frontmatter(&text).map(|(_, body)| body).unwrap_or(text))
}

fn log_event(run_id: &str, e: &RunEvent) {
    match e {
        RunEvent::Plan { .. } => println!("  [{run_id}] plan ready"),
        RunEvent::StepStart { agent, .. } => println!("  [{run_id}] {agent} working"),
        RunEvent::StepDone { output, .. } => {
            println!("  [{run_id}] step done ({} chars)", output.len())
        }
        RunEvent::Failed { error } => println!("  [{run_id}] failed: {error}"),
        RunEvent::Done => println!("  [{run_id}] done"),
    }
}

async fn session(cfg: &Config) -> Result<(), (bool, String)> {
    let retry = |e: WsError| (false, e.to_string());
    let ws = connect(&cfg.server, &format!("Bearer {}", cfg.token)).await?;
    let (mut sink, mut stream) = ws.split();

    let clis = scan::clis().await;
    let skills = scan::skills(&home());
    println!(
        "connected to {} — clis: {}",
        cfg.server,
        clis.iter().map(|(c, _)| *c).collect::<Vec<_>>().join(", ")
    );
    let hello = RunnerMsg::Hello {
        version: env!("CARGO_PKG_VERSION").into(),
        clis: clis
            .iter()
            .map(|(n, v)| CliInfo {
                name: n.to_string(),
                version: v.clone(),
            })
            .collect(),
        skills: skills
            .iter()
            .map(|s| SkillInfo {
                cli: s.cli.into(),
                name: s.name.clone(),
                description: s.description.clone(),
            })
            .collect(),
    };
    sink.send(Message::Text(serde_json::to_string(&hello).unwrap().into()))
        .await
        .map_err(retry)?;
    let skill_paths: HashMap<String, PathBuf> =
        skills.into_iter().map(|s| (s.name, s.path)).collect();

    // Runs execute one at a time on a worker; dropping it (disconnect) kills the running CLI.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<RunnerMsg>();
    let (job_tx, mut job_rx) = mpsc::unbounded_channel::<(String, String, Vec<Agent>)>();
    let worker = tokio::spawn(async move {
        while let Some((run_id, task, agents)) = job_rx.recv().await {
            println!("▶ run {run_id}");
            let agents: BTreeMap<String, Agent> =
                agents.into_iter().map(|a| (a.name.clone(), a)).collect();
            let send = |event: RunEvent| {
                log_event(&run_id, &event);
                let _ = out_tx.send(RunnerMsg::Event {
                    run_id: run_id.clone(),
                    event,
                });
            };
            let skill = |n: &str| installed_skill(&skill_paths, n);
            let result = run::orchestrate(&agents, &task, skill, send).await;
            send(match result {
                Ok(()) => RunEvent::Done,
                Err(error) => RunEvent::Failed { error },
            });
        }
    });

    let result = loop {
        tokio::select! {
            Some(m) = out_rx.recv() => {
                if let Err(e) = sink.send(Message::Text(serde_json::to_string(&m).unwrap().into())).await {
                    break Err(retry(e));
                }
            }
            m = stream.next() => match m {
                None | Some(Ok(Message::Close(_))) => break Ok(()),
                Some(Err(e)) => break Err(retry(e)),
                Some(Ok(Message::Text(t))) => {
                    if let Ok(ServerMsg::Dispatch { run_id, task, agents }) = serde_json::from_str(&t) {
                        let _ = job_tx.send((run_id, task, agents));
                    }
                }
                Some(Ok(_)) => {} // pings are answered by tungstenite
            }
        }
    };
    worker.abort();
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn ws_urls() {
        assert_eq!(
            super::ws_url("http://localhost:3000/").unwrap(),
            "ws://localhost:3000/api/runner/ws"
        );
        assert_eq!(
            super::ws_url("https://crew.example").unwrap(),
            "wss://crew.example/api/runner/ws"
        );
        assert!(super::ws_url("crew.example").is_err());
    }

    #[test]
    fn skill_body_without_frontmatter() {
        let dir = std::env::temp_dir().join(format!("crew-skill-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "---\nname: s\n---\nDo it well.\n").unwrap();
        let paths = [("s".to_string(), dir.clone())].into();
        assert_eq!(super::installed_skill(&paths, "s").unwrap(), "Do it well.");
        assert!(super::installed_skill(&paths, "missing").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
