use crate::exec;
use crew_core::agent::Agent;
use std::time::Duration;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);

/// Program and args for one non-interactive call of an agent's CLI.
// ponytail: prompt goes in argv (ARG_MAX ~1MB on macOS). claude/codex can read
// stdin if prompts ever get that big; agy cannot.
pub fn command(a: &Agent, prompt: &str) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = match a.cli.as_str() {
        "claude" => vec!["-p".into(), prompt.into()],
        "codex" => vec!["exec".into(), "--skip-git-repo-check".into(), prompt.into()],
        "agy" => vec![format!("-p={prompt}")], // agy needs the prompt attached to -p
        other => return Err(format!("unknown cli: {other}")),
    };
    if let Some(m) = &a.model {
        let flag = if a.cli == "codex" { "-m" } else { "--model" };
        let at = args.len() - 1;
        args.splice(at..at, [flag.to_string(), m.clone()]);
    }
    Ok(args)
}

pub async fn ask(a: &Agent, prompt: &str) -> Result<String, String> {
    let limit = a.timeout_secs.map_or(DEFAULT_TIMEOUT, Duration::from_secs);
    exec::run(&a.cli, &command(a, prompt)?, limit).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_goes_before_prompt() {
        let mut a = crew_core::agent::parse_agent("r", "---\ncli: codex\nmodel: m\n---\n").unwrap();
        assert_eq!(
            command(&a, "P").unwrap(),
            ["exec", "--skip-git-repo-check", "-m", "m", "P"]
        );
        a.cli = "agy".into();
        assert_eq!(command(&a, "P").unwrap(), ["--model", "m", "-p=P"]);
        a.cli = "nope".into();
        assert!(command(&a, "P").is_err());
    }
}
