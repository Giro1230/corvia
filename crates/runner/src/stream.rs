//! Each CLI's streaming JSON (claude/agy `stream-json`, codex `--json`) turned into one shape:
//! live text for people to watch, and the final answer.
use serde_json::Value;
use std::path::Path;

#[derive(Default, Debug)]
pub struct Stream {
    /// What the agent has written and done so far (tool lines start with `▸`).
    pub live: String,
    result: Option<String>,
    last_message: Option<String>,
    error: Option<String>,
}

/// Keep live text bounded; people watch the tail.
const LIVE_MAX: usize = 20_000;

impl Stream {
    /// Feeds one stdout line. Returns true when the live text changed.
    pub fn feed(&mut self, cli: &str, line: &str) -> bool {
        let Ok(j) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        let before = self.live.len();
        match cli {
            "claude" => self.claude(&j),
            "codex" => self.codex(&j),
            _ => self.agy(&j),
        }
        if self.live.len() > LIVE_MAX {
            let cut = self.live.len() - LIVE_MAX;
            let cut = (cut..self.live.len())
                .find(|&i| self.live.is_char_boundary(i))
                .unwrap();
            self.live.drain(..cut);
        }
        self.live.len() != before
    }

    /// The final answer once the CLI exited successfully.
    pub fn finish(self) -> Result<String, String> {
        if let Some(e) = self.error {
            return Err(e);
        }
        self.result
            .or(self.last_message)
            .ok_or_else(|| "CLI ended without an answer".into())
    }

    fn line(&mut self, s: &str) {
        if !self.live.is_empty() && !self.live.ends_with('\n') {
            self.live.push('\n');
        }
        self.live.push_str(s.trim_end());
        self.live.push('\n');
    }

    fn tool(&mut self, name: &str, target: Option<&str>) {
        let target = target.map(short).unwrap_or_default();
        self.line(&format!("▸ {name} {target}"));
    }

    fn claude(&mut self, j: &Value) {
        match j["type"].as_str() {
            Some("assistant") => {
                for block in j["message"]["content"].as_array().into_iter().flatten() {
                    match block["type"].as_str() {
                        Some("text") => self.line(block["text"].as_str().unwrap_or("")),
                        Some("tool_use") => {
                            let input = &block["input"];
                            let target = [
                                "file_path",
                                "command",
                                "pattern",
                                "path",
                                "url",
                                "description",
                            ]
                            .iter()
                            .find_map(|k| input[*k].as_str());
                            self.tool(block["name"].as_str().unwrap_or("tool"), target);
                        }
                        _ => {}
                    }
                }
            }
            Some("result") => {
                let text = j["result"].as_str().unwrap_or("").to_string();
                if j["is_error"].as_bool() == Some(true) {
                    self.error = Some(text);
                } else {
                    self.result = Some(text);
                }
            }
            _ => {}
        }
    }

    fn codex(&mut self, j: &Value) {
        let item = &j["item"];
        match (j["type"].as_str(), item["type"].as_str()) {
            (Some("item.completed"), Some("agent_message")) => {
                let text = item["text"].as_str().unwrap_or("").to_string();
                self.line(&text);
                self.last_message = Some(text);
            }
            (Some("item.started"), Some("command_execution")) => {
                self.tool("$", item["command"].as_str())
            }
            (Some("item.completed"), Some("file_change")) => {
                for c in item["changes"].as_array().into_iter().flatten() {
                    self.tool("edit", c["path"].as_str());
                }
            }
            (Some("turn.failed") | Some("error"), _) => {
                let msg = j["error"]["message"]
                    .as_str()
                    .or(j["message"].as_str())
                    .unwrap_or("codex failed");
                self.error = Some(msg.to_string());
            }
            _ => {}
        }
    }

    fn agy(&mut self, j: &Value) {
        if let Some(r) = j.get("result").filter(|_| j["event"] == "result") {
            let text = r["response"].as_str().unwrap_or("").to_string();
            if r["status"].as_str().is_some_and(|s| s != "SUCCESS") {
                self.error = Some(if text.is_empty() {
                    format!("agy: {}", r["status"])
                } else {
                    text
                });
            } else {
                self.result = Some(text);
            }
            return;
        }
        let u = &j["step_update"];
        match (u["step_type"].as_str(), u["state"].as_str()) {
            (Some("tool"), Some("ACTIVE")) => {
                let p = &u["tool_info"]["parameters"];
                let target = [
                    "Path",
                    "AbsolutePath",
                    "CommandLine",
                    "Command",
                    "Query",
                    "Url",
                ]
                .iter()
                .find_map(|k| p[*k].as_str());
                self.tool(u["tool_name"].as_str().unwrap_or("tool"), target);
            }
            (Some("agent_response"), _) => {
                if let Some(d) = u["text_delta"].as_str() {
                    self.live.push_str(d); // streamed a few characters at a time
                }
            }
            _ => {}
        }
    }
}

/// A tool target for display: file paths shortened to the file name, long text cut.
fn short(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('/') && !s.contains(' ') {
        if let Some(name) = Path::new(s).file_name() {
            return name.to_string_lossy().into();
        }
    }
    let one_line = s.lines().next().unwrap_or("");
    let cut: String = one_line.chars().take(80).collect();
    if cut.len() < one_line.len() || s.lines().count() > 1 {
        format!("{cut}…")
    } else {
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(cli: &str, lines: &[&str]) -> (String, Result<String, String>) {
        let mut s = Stream::default();
        for l in lines {
            s.feed(cli, l);
        }
        (s.live.clone(), s.finish())
    }

    // Lines below are trimmed from real CLI output.
    #[test]
    fn claude() {
        let (live, out) = run(
            "claude",
            &[
                r#"{"type":"system","subtype":"init","cwd":"/x"}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"/tmp/w/hello.txt","content":"hi"}}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hello.txt에 hi를 써서 끝났습니다."}]}}"#,
                r#"{"type":"result","subtype":"success","is_error":false,"result":"hello.txt에 hi를 써서 끝났습니다."}"#,
            ],
        );
        assert_eq!(
            live,
            "▸ Write hello.txt\nhello.txt에 hi를 써서 끝났습니다.\n"
        );
        assert_eq!(out.unwrap(), "hello.txt에 hi를 써서 끝났습니다.");
        let (_, out) = run(
            "claude",
            &[r#"{"type":"result","is_error":true,"result":"rate limited"}"#],
        );
        assert_eq!(out.unwrap_err(), "rate limited");
    }

    #[test]
    fn codex() {
        let (live, out) = run(
            "codex",
            &[
                r#"{"type":"thread.started","thread_id":"t"}"#,
                r#"{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"쓰고 확인하겠습니다."}}"#,
                r#"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc \"cat hello.txt\"","status":"in_progress"}}"#,
                r#"{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":"`hi`를 작성했습니다."}}"#,
                r#"{"type":"turn.completed","usage":{}}"#,
            ],
        );
        assert_eq!(
            live,
            "쓰고 확인하겠습니다.\n▸ $ /bin/zsh -lc \"cat hello.txt\"\n`hi`를 작성했습니다.\n"
        );
        assert_eq!(out.unwrap(), "`hi`를 작성했습니다."); // the last message is the answer
        let (_, out) = run(
            "codex",
            &[r#"{"type":"turn.failed","error":{"message":"quota"}}"#],
        );
        assert_eq!(out.unwrap_err(), "quota");
    }

    #[test]
    fn agy() {
        let (live, out) = run(
            "agy",
            &[
                r#"{"event":"init","conversation_id":"c"}"#,
                r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"write_file","tool_info":{"name":"write_file","parameters":{"Path":"/tmp/w/hello.txt"}}}}"#,
                r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"hi를 작성 완"}}"#,
                r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"료했습니다."}}"#,
                r#"{"event":"result","result":{"status":"SUCCESS","response":"hi를 작성 완료했습니다."}}"#,
            ],
        );
        assert_eq!(live, "▸ write_file hello.txt\nhi를 작성 완료했습니다.");
        assert_eq!(out.unwrap(), "hi를 작성 완료했습니다.");
    }

    #[test]
    fn noise_and_limits() {
        let mut s = Stream::default();
        assert!(!s.feed("claude", "not json"));
        assert_eq!(s.finish().unwrap_err(), "CLI ended without an answer");
        let mut s = Stream::default();
        let big = "가".repeat(LIVE_MAX);
        s.feed("agy", &format!(r#"{{"event":"step_update","step_update":{{"step_type":"agent_response","text_delta":"{big}{big}"}}}}"#));
        assert!(s.live.len() <= LIVE_MAX);
        assert_eq!(short("line one\nline two"), "line one…");
    }
}
