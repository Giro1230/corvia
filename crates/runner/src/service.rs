//! `corvia runner install`: the runner as a background service of the signed-in user, so no
//! terminal has to stay open. It starts at login and again if it stops. macOS: a launchd agent;
//! Linux: a systemd user unit. The service gets this shell's PATH, so it finds the same CLIs.
// ponytail: one service per user; several runners on one PC (CORVIA_RUNNER_CONFIG) still run by hand.
use crate::remote::{config_path, home, load_config};
use std::{fs, path::PathBuf, process::Command};

const LABEL: &str = "dev.corvia.runner";
const UNIT: &str = "corvia-runner.service";

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{cmd} {}: {}", args.join(" "), text.trim()))
    }
}

/// Where the service writes what the runner prints.
pub fn log_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Logs/corvia-runner.log")
    } else {
        home().join(".local/state/corvia/runner.log")
    }
}

fn file() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join(format!("Library/LaunchAgents/{LABEL}.plist"))
    } else {
        home().join(format!(".config/systemd/user/{UNIT}"))
    }
}

fn target() -> Result<String, String> {
    Ok(format!("gui/{}/{LABEL}", run("id", &["-u"])?.trim()))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// What the service runs: this binary, `runner`, with this shell's PATH and config file.
fn exe() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.canonicalize().unwrap_or(exe).display().to_string())
}

fn env() -> [(&'static str, String); 2] {
    [
        ("PATH", std::env::var("PATH").unwrap_or_default()),
        ("CORVIA_RUNNER_CONFIG", config_path().display().to_string()),
    ]
}

pub fn install() -> Result<String, String> {
    load_config()?; // paired first, or the service would only fail over and over
    let (exe, env) = (exe()?, env());
    let log = log_path();
    fs::create_dir_all(log.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::create_dir_all(file().parent().unwrap()).map_err(|e| e.to_string())?;
    if cfg!(target_os = "macos") {
        let vars: String = env
            .iter()
            .map(|(k, v)| format!("    <key>{k}</key><string>{}</string>\n", xml(v)))
            .collect();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key><array><string>{}</string><string>runner</string></array>
  <key>EnvironmentVariables</key>
  <dict>
{vars}  </dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ProcessType</key><string>Background</string>
  <key>StandardOutPath</key><string>{log}</string>
  <key>StandardErrorPath</key><string>{log}</string>
</dict>
</plist>
"#,
            xml(&exe),
            log = xml(&log.display().to_string()),
        );
        fs::write(file(), plist).map_err(|e| e.to_string())?;
        let target = target()?;
        let _ = run("launchctl", &["bootout", &target]); // an older install
        let domain = target.rsplit_once('/').unwrap().0;
        run(
            "launchctl",
            &["bootstrap", domain, &file().display().to_string()],
        )?;
    } else if cfg!(target_os = "linux") {
        let vars: String = env
            .iter()
            .map(|(k, v)| format!("Environment=\"{k}={}\"\n", v.replace('"', "\\\"")))
            .collect();
        let unit = format!(
            "[Unit]\nDescription=Corvia runner\nAfter=network-online.target\n\n\
             [Service]\nExecStart=\"{exe}\" runner\n{vars}Restart=always\nRestartSec=5\n\
             StandardOutput=append:{log}\nStandardError=append:{log}\n\n\
             [Install]\nWantedBy=default.target\n",
            log = log.display()
        );
        fs::write(file(), unit).map_err(|e| e.to_string())?;
        run("systemctl", &["--user", "daemon-reload"])?;
        run("systemctl", &["--user", "enable", UNIT])?;
        run("systemctl", &["--user", "restart", UNIT])?;
    } else {
        return Err(
            "`corvia runner install` works on macOS and Linux; elsewhere run `corvia runner`"
                .into(),
        );
    }
    Ok(format!(
        "the runner now runs in the background and starts again at login.\n\
         status: corvia runner status\nlog:    {}\nremove: corvia runner uninstall",
        log.display()
    ))
}

pub fn uninstall() -> Result<String, String> {
    if !file().exists() {
        return Ok("not installed".into());
    }
    if cfg!(target_os = "macos") {
        let _ = run("launchctl", &["bootout", &target()?]);
    } else {
        let _ = run("systemctl", &["--user", "disable", "--now", UNIT]);
    }
    fs::remove_file(file()).map_err(|e| e.to_string())?;
    Ok("removed: the runner no longer runs in the background".into())
}

pub fn installed() -> bool {
    file().exists()
}

/// Picks up a changed config (e.g. a new project) if the service is installed.
pub fn restart() -> Result<(), String> {
    if cfg!(target_os = "macos") {
        run("launchctl", &["kickstart", "-k", &target()?]).map(drop)
    } else {
        run("systemctl", &["--user", "restart", UNIT]).map(drop)
    }
}

pub fn status() -> Result<String, String> {
    if !installed() {
        return Ok("not installed: `corvia runner install` runs it in the background".into());
    }
    let state = if cfg!(target_os = "macos") {
        let out = run("launchctl", &["print", &target()?]).unwrap_or_default();
        let field = |k: &str| {
            out.lines()
                .find_map(|l| l.trim().strip_prefix(k).map(|v| v.trim().to_string()))
        };
        match (field("state ="), field("pid =")) {
            (Some(s), Some(pid)) => format!("{s} (pid {pid})"),
            (Some(s), None) => s,
            _ => "not loaded".into(),
        }
    } else {
        run("systemctl", &["--user", "is-active", UNIT]).unwrap_or_else(|e| e)
    };
    let log = log_path();
    let tail: Vec<String> = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .rev()
        .take(5)
        .map(String::from)
        .collect();
    let tail: Vec<String> = tail.into_iter().rev().collect();
    Ok(format!(
        "service: {}\nlog:     {}\n{}",
        state.trim(),
        log.display(),
        tail.join("\n")
    ))
}
