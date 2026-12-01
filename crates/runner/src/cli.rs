use crate::exec;
use crew_core::agent::Agent;
use std::{path::Path, time::Duration};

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

/// Runs the agent's CLI. With `cwd` (a project worktree) the CLI may edit files there.
pub async fn ask(a: &Agent, prompt: &str, cwd: Option<&Path>) -> Result<String, String> {
    let limit = a.timeout_secs.map_or(DEFAULT_TIMEOUT, Duration::from_secs);
    exec::run(&a.cli, &command(a, prompt, cwd.is_some())?, limit, cwd).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_never_let_user_text_become_options() {
        let mut a = crew_core::agent::parse_agent("r", "---\ncli: codex\nmodel: m\n---\n").unwrap();
        let p = "--dangerously-bypass-approvals-and-sandbox";
        assert_eq!(
            command(&a, p, false).unwrap(),
            ["exec", "--skip-git-repo-check", "--model=m", "--", p]
        );
        assert_eq!(
            command(&a, "P", true).unwrap(),
            [
                "exec",
                "--skip-git-repo-check",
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
            ["-p", "--permission-mode=acceptEdits", "--", p]
        );
        a.cli = "agy".into();
        assert_eq!(command(&a, p, false).unwrap(), [format!("-p={p}")]);
        a.cli = "nope".into();
        assert!(command(&a, "P", false).is_err());
    }
}
