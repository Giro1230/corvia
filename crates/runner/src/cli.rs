use crate::{exec, stream::Stream};
use corvia_core::agent::Agent;
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// At most this often a step's live text goes to the server.
const PROGRESS_EVERY: Duration = Duration::from_millis(700);

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);

/// Program args for one non-interactive call of an agent's CLI.
/// `edit` lets the CLI change files in its working directory (a run's worktree).
///
/// The prompt starts with user-editable persona text and the model is user-editable,
/// so neither may ever parse as a CLI option: values are attached (`--model=x`) and
/// the prompt follows `--` (agy: attached to `-p=`).
// ponytail: prompt goes in argv (ARG_MAX ~1MB on macOS). claude/codex can read
// stdin if prompts ever get that big; agy cannot.
pub fn command(a: &Agent, prompt: &str, edit: bool) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = match a.cli.as_str() {
        "claude" => vec!["-p".into()],
        "codex" => vec!["exec".into(), "--skip-git-repo-check".into()],
        "agy" => vec![],
        other => return Err(format!("unknown cli: {other}")),
    };
    // streaming JSON, so progress can be shown while the CLI works (parsed in `stream`)
    match a.cli.as_str() {
        "claude" => args.extend(["--output-format=stream-json".into(), "--verbose".into()]),
        "codex" => args.push("--json".into()),
        _ => args.push("--output-format=stream-json".into()),
    }
    if let Some(m) = &a.model {
        args.push(format!("--model={m}"));
    }
    if edit {
        let (flag, value) = match a.cli.as_str() {
            "claude" => ("--permission-mode", "acceptEdits"),
            "codex" => ("--sandbox", "workspace-write"),
            _ => ("--mode", "accept-edits"),
        };
        args.push(format!("{flag}={value}"));
    }
    if a.cli == "agy" {
        args.push(format!("-p={prompt}"));
    } else {
        args.extend(["--".into(), prompt.into()]);
    }
    Ok(args)
}

/// Runs the agent's CLI and returns its final answer. With `cwd` (a project worktree)
/// the CLI may edit files there. `progress` gets the live text, throttled.
pub async fn ask(
    a: &Agent,
    prompt: &str,
    cwd: Option<&Path>,
    progress: &(dyn Fn(String) + Sync),
) -> Result<String, String> {
    let limit = a.timeout_secs.map_or(DEFAULT_TIMEOUT, Duration::from_secs);
    let mut stream = Stream::default();
    let mut last: Option<Instant> = None;
    exec::run_lines(
        &a.cli,
        &command(a, prompt, cwd.is_some())?,
        limit,
        cwd,
        |line| {
            if stream.feed(&a.cli, line) && last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
                last = Some(Instant::now());
                progress(stream.live.clone());
            }
        },
    )
    .await?;
    stream.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_never_let_user_text_become_options() {
        let mut a =
            corvia_core::agent::parse_agent("r", "---\ncli: codex\nmodel: m\n---\n").unwrap();
        let p = "--dangerously-bypass-approvals-and-sandbox";
        assert_eq!(
            command(&a, p, false).unwrap(),
            [
                "exec",
                "--skip-git-repo-check",
                "--json",
                "--model=m",
                "--",
                p
            ]
        );
        assert_eq!(
            command(&a, "P", true).unwrap(),
            [
                "exec",
                "--skip-git-repo-check",
                "--json",
                "--model=m",
                "--sandbox=workspace-write",
                "--",
                "P"
            ]
        );
        a.cli = "claude".into();
        a.model = None;
        assert_eq!(
            command(&a, p, true).unwrap(),
            [
                "-p",
                "--output-format=stream-json",
                "--verbose",
                "--permission-mode=acceptEdits",
                "--",
                p
            ]
        );
        a.cli = "agy".into();
        assert_eq!(
            command(&a, p, false).unwrap(),
            ["--output-format=stream-json".to_string(), format!("-p={p}")]
        );
        a.cli = "nope".into();
        assert!(command(&a, "P", false).is_err());
    }
}
