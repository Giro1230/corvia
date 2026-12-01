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

/// Like `run`, but hands each stdout line to `on_line` as it arrives.
pub async fn run_lines(
    program: &str,
    args: &[String],
    limit: Duration,
    cwd: Option<&Path>,
    mut on_line: impl FnMut(&str),
) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
    let mut cmd = Command::new(program);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut stderr = child.stderr.take().unwrap();
    let errors = tokio::spawn(async move {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s).await;
        s
    });
    // Dropping this (timeout or cancel) drops the child, which kills it.
    let work = async move {
        while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
            on_line(&line);
        }
        child.wait().await.map_err(|e| e.to_string())
    };
    let status = match tokio::time::timeout(limit, work).await {
        Err(_) => return Err(format!("{program}: timed out after {}s", limit.as_secs())),
        Ok(r) => r.map_err(|e| format!("{program}: {e}"))?,
    };
    if !status.success() {
        let err = errors.await.unwrap_or_default();
        return Err(format!("{program} failed ({status}):\n{}", err.trim()));
    }
    Ok(())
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

        let mut seen = vec![];
        run_lines("sh", &sh("echo a; echo b"), s, None, |l| {
            seen.push(l.to_string())
        })
        .await
        .unwrap();
        assert_eq!(seen, ["a", "b"]);
        assert!(run_lines("sh", &sh("echo x >&2; exit 1"), s, None, |_| {})
            .await
            .unwrap_err()
            .contains('x'));
        let t0 = std::time::Instant::now();
        assert!(run_lines(
            "sh",
            &sh("sleep 5"),
            Duration::from_millis(200),
            None,
            |_| {}
        )
        .await
        .is_err());
        assert!(t0.elapsed() < Duration::from_secs(2));

        let t = std::time::Instant::now();
        let err = run("sh", &sh("sleep 5"), Duration::from_millis(200), None)
            .await
            .unwrap_err();
        assert!(err.contains("timed out") && t.elapsed() < Duration::from_secs(2));
    }
}
