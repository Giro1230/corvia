use std::{path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

/// Run a program, return trimmed stdout. The child is killed if `limit` passes.
pub async fn run(
    program: &str,
    args: &[String],
    limit: Duration,
    cwd: Option<&Path>,
) -> Result<String, String> {
    let mut cmd = Command::new(program);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let out = cmd
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(limit, out).await {
        Err(_) => Err(format!("{program}: timed out after {}s", limit.as_secs())),
        Ok(Err(e)) => Err(format!("{program}: {e}")),
        Ok(Ok(o)) if !o.status.success() => Err(format!(
            "{program} failed ({}):\n{}",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Ok(Ok(o)) => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Vec<String> {
        vec!["-c".into(), script.into()]
    }

    #[tokio::test]
    async fn output_error_and_timeout() {
        let s = Duration::from_secs(5);
        assert_eq!(run("sh", &sh("echo ' hi '"), s, None).await.unwrap(), "hi");
        assert!(run("sh", &sh("echo boom >&2; exit 3"), s, None)
            .await
            .unwrap_err()
            .contains("boom"));
        assert!(run("no-such-cli-xyz", &[], s, None).await.is_err());

        let t = std::time::Instant::now();
        let err = run("sh", &sh("sleep 5"), Duration::from_millis(200), None)
            .await
            .unwrap_err();
        assert!(err.contains("timed out") && t.elapsed() < Duration::from_secs(2));
    }
}
