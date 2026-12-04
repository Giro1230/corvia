//! `corvia runner login` and `corvia runner`: pair with a Corvia server, then run what it dispatches.
use crate::{git, run, scan};
use corvia_core::{
    agent::{frontmatter, Agent},
    i18n::LANG,
    protocol::{ApplyAction, CliInfo, ProjectInfo, RunEvent, RunnerMsg, ServerMsg, SkillInfo},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Error as WsError, Message},
};

#[derive(Serialize, Deserialize, Default)]
pub struct Config {
    pub server: String,
    pub token: String,
    /// Allowlist: project name -> local repo. Only these folders are ever touched.
    #[serde(default)]
    pub projects: BTreeMap<String, PathBuf>,
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// `CORVIA_RUNNER_CONFIG`, else `~/.config/corvia/runner.json`. Set it to run several runners on one PC.
pub fn config_path() -> PathBuf {
    std::env::var_os("CORVIA_RUNNER_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config/corvia/runner.json"))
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

pub fn load_config() -> Result<Config, String> {
    let path = config_path();
    let text = fs::read_to_string(&path).map_err(|_| {
        format!(
            "not paired yet: run `corvia runner login <server-url> <code>` ({})",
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
        h.insert("x-corvia-runner-name", name);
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
                let projects = load_config().map(|c| c.projects).unwrap_or_default();
                save_config(&Config {
                    server: server.trim_end_matches('/').to_string(),
                    token,
                    projects,
                })?;
                return Ok(config_path());
            }
        }
    }
    Err("server closed the connection without pairing".into())
}

fn slug(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    s.trim_matches('-').chars().take(32).collect()
}

/// `corvia runner project add <path> [name]`. Returns the name used.
pub async fn add_project(path: &Path, name: Option<&str>) -> Result<String, String> {
    let root = git::repo_root(path).await?;
    let name = slug(
        name.unwrap_or(
            &root
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        ),
    );
    if name.is_empty() {
        return Err(
            "project name is empty; pass one: corvia runner project add <path> <name>".into(),
        );
    }
    let mut cfg = load_config()?;
    cfg.projects.insert(name.clone(), root);
    save_config(&cfg)?;
    Ok(name)
}

pub fn remove_project(name: &str) -> Result<(), String> {
    let mut cfg = load_config()?;
    cfg.projects
        .remove(name)
        .ok_or(format!("no project named {name}"))?;
    save_config(&cfg)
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
                    "{e}\nrun `corvia runner login` again if this runner was removed"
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
        RunEvent::StepProgress { .. } => {}
        RunEvent::StepDone { output, .. } => {
            println!("  [{run_id}] step done ({} chars)", output.len())
        }
        RunEvent::Failed { error } => println!("  [{run_id}] failed: {error}"),
        RunEvent::Changes { branch, stat, .. } => {
            println!(
                "  [{run_id}] changes on {branch}: {}",
                stat.lines().last().unwrap_or("")
            )
        }
        RunEvent::Done => println!("  [{run_id}] done"),
    }
}

fn canceled() -> String {
    tr!("취소됨", "Canceled", "キャンセルされました")
}

/// What this PC offers to runs: allowed projects and installed skills.
struct Local {
    projects: BTreeMap<String, PathBuf>,
    skills: HashMap<String, PathBuf>,
}

/// Runs the server asked to stop: the running one is signalled, not-yet-started ones skipped.
#[derive(Default)]
struct Cancels {
    current: Option<(String, oneshot::Sender<()>)>,
    pending: HashSet<String>,
}

fn cancel(cancels: &Mutex<Cancels>, run_id: String) {
    let mut c = cancels.lock().unwrap();
    if c.current.as_ref().is_some_and(|(id, _)| *id == run_id) {
        let (_, tx) = c.current.take().unwrap();
        let _ = tx.send(());
        println!("  [{run_id}] canceling");
    } else {
        c.pending.insert(run_id);
    }
}

/// One dispatched run. With a project, agents work in a fresh worktree and the
/// result is committed on `corvia/<id>` and reported as `Changes` for review.
/// What the server dispatched for one run.
struct Job {
    run_id: String,
    task: String,
    agents: Vec<Agent>,
    project: Option<String>,
    /// Workspace skills: name -> document.
    skills: BTreeMap<String, String>,
}

async fn execute(
    job: Job,
    local: &Local,
    send: &(impl Fn(RunEvent) + Sync),
    cancel: &mut oneshot::Receiver<()>,
) -> Result<(), String> {
    let Job {
        run_id,
        task,
        agents,
        project,
        skills: ws_skills,
    } = job;
    let (run_id, task, project) = (run_id.as_str(), task.as_str(), project.as_deref());
    let agents: BTreeMap<String, Agent> = agents.into_iter().map(|a| (a.name.clone(), a)).collect();
    let skill = |n: &str| match ws_skills.get(n) {
        Some(body) => Ok(body.clone()),
        None => installed_skill(&local.skills, n),
    };
    let Some(name) = project else {
        let cli = run::Cli { cwd: None };
        // Losing the select drops the run, which kills its CLI (kill_on_drop).
        return tokio::select! {
            r = run::orchestrate(&agents, task, skill, &cli, send) => r,
            _ = cancel => Err(canceled()),
        };
    };
    let repo = local
        .projects
        .get(name)
        .ok_or(format!("project `{name}` is not registered on this runner"))?;
    let wt = git::prepare(repo, run_id).await?;
    let cli = run::Cli { cwd: Some(&wt.dir) };
    let result = tokio::select! {
        r = run::orchestrate(&agents, task, skill, &cli, send) => r,
        _ = cancel => Err(canceled()),
    };
    if let Err(e) = result {
        git::abandon(repo, &wt).await;
        return Err(e);
    }
    let title: String = task.lines().next().unwrap_or("").chars().take(72).collect();
    if let Some(c) = git::finish(repo, &wt, &format!("corvia: {title}\n\nrun {run_id}")).await? {
        send(RunEvent::Changes {
            branch: c.branch,
            base_branch: c.base_branch,
            base_commit: c.base_commit,
            stat: c.stat,
            diff: c.diff,
        });
    }
    Ok(())
}

async fn session(cfg: &Config) -> Result<(), (bool, String)> {
    let retry = |e: WsError| (false, e.to_string());
    let ws = connect(&cfg.server, &format!("Bearer {}", cfg.token)).await?;
    let (mut sink, mut stream) = ws.split();

    let clis = scan::clis().await;
    let skills = scan::skills(&home());
    // all at once: the server waits 30s for the hello
    let models = futures_util::future::join_all(clis.iter().map(|(c, _)| scan::models(c))).await;
    println!(
        "connected to {} — clis: {}",
        cfg.server,
        clis.iter().map(|(c, _)| *c).collect::<Vec<_>>().join(", ")
    );
    let mut projects = vec![];
    for (name, path) in &cfg.projects {
        let branch = crate::exec::run(
            "git",
            &[
                "-C".into(),
                path.display().to_string(),
                "rev-parse".into(),
                "--abbrev-ref".into(),
                "HEAD".into(),
            ],
            Duration::from_secs(10),
            None,
        )
        .await
        .unwrap_or_default();
        projects.push(ProjectInfo {
            name: name.clone(),
            path: path.display().to_string(),
            branch,
        });
    }
    let hello = RunnerMsg::Hello {
        projects,
        version: env!("CARGO_PKG_VERSION").into(),
        clis: clis
            .iter()
            .zip(models)
            .map(|((n, v), models)| CliInfo {
                name: n.to_string(),
                version: v.clone(),
                models,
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

    // Jobs (runs and applies) execute one at a time; dropping the worker (disconnect) kills the running CLI.
    // Nothing runs yet on this connection: clear worktrees of runs a past disconnect cut off.
    let swept = crate::git::sweep(cfg.projects.values()).await;
    if swept > 0 {
        println!("  removed {swept} worktree(s) left by interrupted runs");
    }
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<RunnerMsg>();
    let (job_tx, mut job_rx) = mpsc::unbounded_channel::<ServerMsg>();
    let local = Local {
        projects: cfg.projects.clone(),
        skills: skill_paths,
    };
    let cancels: Arc<Mutex<Cancels>> = Arc::default();
    let worker_cancels = cancels.clone();
    let worker = tokio::spawn(async move {
        let cancels = worker_cancels;
        while let Some(job) = job_rx.recv().await {
            match job {
                ServerMsg::Dispatch {
                    run_id,
                    task,
                    agents,
                    project,
                    skills,
                    lang,
                } => {
                    if cancels.lock().unwrap().pending.remove(&run_id) {
                        println!("  [{run_id}] canceled before it started");
                        continue;
                    }
                    let (cancel_tx, mut cancel_rx) = oneshot::channel();
                    cancels.lock().unwrap().current = Some((run_id.clone(), cancel_tx));
                    println!(
                        "▶ run {run_id}{}",
                        project
                            .as_deref()
                            .map(|p| format!(" in {p}"))
                            .unwrap_or_default()
                    );
                    let send = |event: RunEvent| {
                        log_event(&run_id, &event);
                        let _ = out_tx.send(RunnerMsg::Event {
                            run_id: run_id.clone(),
                            event,
                        });
                    };
                    let job = Job {
                        run_id: run_id.clone(),
                        task,
                        agents,
                        project,
                        skills,
                    };
                    let result = LANG
                        .scope(lang, execute(job, &local, &send, &mut cancel_rx))
                        .await;
                    cancels.lock().unwrap().current = None;
                    send(match result {
                        Ok(()) => RunEvent::Done,
                        Err(error) => RunEvent::Failed { error },
                    });
                }
                ServerMsg::Apply {
                    run_id,
                    action,
                    project,
                    base_branch,
                    title,
                    body,
                    lang,
                } => {
                    let result = LANG
                        .scope(lang, async {
                            match local.projects.get(&project) {
                                None => Err(tr!(
                                    "이 러너에 프로젝트 `{project}`가 등록되어 있지 않습니다",
                                    "Project `{project}` isn't registered on this runner",
                                    "このランナーにプロジェクト `{project}` が登録されていません"
                                )),
                                Some(repo) => match action {
                                    ApplyAction::Merge => {
                                        git::merge(repo, &run_id, &base_branch).await
                                    }
                                    ApplyAction::Discard => git::discard(repo, &run_id).await,
                                    ApplyAction::Pr => {
                                        git::open_pr(repo, &run_id, &base_branch, &title, &body)
                                            .await
                                    }
                                },
                            }
                        })
                        .await;
                    let (ok, message) = match result {
                        Ok(m) => (true, m),
                        Err(e) => (false, e),
                    };
                    println!("  [{run_id}] {action:?}: {message}");
                    let _ = out_tx.send(RunnerMsg::ApplyResult {
                        run_id,
                        action,
                        ok,
                        message,
                    });
                }
                ServerMsg::Paired { .. } | ServerMsg::Cancel { .. } => {}
            }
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
                    match serde_json::from_str::<ServerMsg>(&t) {
                        Ok(ServerMsg::Cancel { run_id }) => cancel(&cancels, run_id),
                        Ok(job) => {
                            let _ = job_tx.send(job);
                        }
                        Err(_) => {}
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
            super::ws_url("https://corvia.example").unwrap(),
            "wss://corvia.example/api/runner/ws"
        );
        assert!(super::ws_url("corvia.example").is_err());
    }

    #[test]
    fn skill_body_without_frontmatter() {
        let dir = std::env::temp_dir().join(format!("corvia-skill-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "---\nname: s\n---\nDo it well.\n").unwrap();
        let paths = [("s".to_string(), dir.clone())].into();
        assert_eq!(super::installed_skill(&paths, "s").unwrap(), "Do it well.");
        assert!(super::installed_skill(&paths, "missing").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
