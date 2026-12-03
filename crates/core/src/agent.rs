use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Also the wire format sent to runners and the snapshot stored per step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Agent {
    pub name: String,
    pub cli: String,
    pub model: Option<String>,
    pub description: String,
    pub skills: Vec<String>,
    pub timeout_secs: Option<u64>,
    pub persona: String,
    /// Review role: a verdict that doesn't start with `LGTM` sends the work back to the
    /// agent of the previous step, then this agent checks again (see `run::orchestrate`).
    #[serde(default)]
    pub review: bool,
    /// How the agent looks in the office view: `key=value` pairs the web reads
    /// (e.g. `body=female hair=bob:black`). Runners ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
}

/// Appended by the runner to a review agent's prompt, so the verdict format doesn't
/// depend on how the persona was written.
pub fn review_rule() -> String {
    tr!(
        "\n\n## 판정 규칙\n문제가 없으면 첫 줄에 `LGTM`만 쓴다. 고칠 것이 있으면 `LGTM`을 쓰지 말고 고칠 점을 목록으로 쓴다.",
        "\n\n## Verdict rule\nIf nothing is wrong, write only `LGTM` on the first line. If something needs fixing, don't write `LGTM`; list what to fix.",
        "\n\n## 判定ルール\n問題がなければ 1 行目に `LGTM` とだけ書く。直すべき点があれば `LGTM` は書かず、直す点を箇条書きにする。"
    )
}

/// Did a review pass?
pub fn passed(review_output: &str) -> bool {
    review_output
        .trim_start()
        .trim_start_matches(['`', '*'])
        .to_uppercase()
        .starts_with("LGTM")
}

/// `---` key: value header + body. Handles CRLF and folded (`>` / `|`) values.
/// Used for agent files and CLI `SKILL.md` files.
pub fn frontmatter(text: &str) -> Option<(BTreeMap<String, String>, String)> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n")?;
    let (head, body) = rest.split_once("\n---")?;
    let mut kv: BTreeMap<String, String> = BTreeMap::new();
    let mut last: Option<String> = None;
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(v) = last.as_ref().and_then(|k| kv.get_mut(k)) {
                if !v.is_empty() {
                    v.push(' ');
                }
                v.push_str(line.trim());
            }
        } else if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            let v = if matches!(v, ">" | "|" | ">-" | "|-") {
                ""
            } else {
                v
            };
            kv.insert(
                k.trim().to_string(),
                v.trim_matches(['"', '\'']).to_string(),
            );
            last = Some(k.trim().to_string());
        }
    }
    let body = body.split_once('\n').map_or("", |(_, b)| b);
    Some((kv, body.trim().to_string()))
}

pub fn parse_agent(name: &str, text: &str) -> Result<Agent, String> {
    let (kv, persona) = frontmatter(text).ok_or("missing or unclosed --- header")?;
    let get = |k: &str| kv.get(k).filter(|v| !v.is_empty()).cloned();
    Ok(Agent {
        name: name.to_string(),
        cli: get("cli").ok_or("cli required")?,
        model: get("model"),
        description: get("description").unwrap_or_default(),
        skills: get("skills")
            .map(|s| {
                s.split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        timeout_secs: get("timeout")
            .map(|t| t.parse().map_err(|_| format!("bad timeout: {t}")))
            .transpose()?,
        persona,
        review: get("review").is_some_and(|v| v == "true"),
        character: get("character"),
    })
}

/// Persona + each skill document.
pub fn system_prompt(
    a: &Agent,
    skill_doc: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    let mut s = a.persona.clone();
    for skill in &a.skills {
        s += &format!("\n\n# Skill: {skill}\n{}", skill_doc(skill)?);
    }
    Ok(s)
}

pub fn plan_prompt(system: &str, team: &[&Agent], task: &str) -> String {
    let roster: String = team
        .iter()
        .map(|a| format!("- {}: {}\n", a.name, a.description))
        .collect();
    tr!(
        "{system}\n\n## 팀원\n{roster}\n## 작업\n{task}",
        "{system}\n\n## Team\n{roster}\n## Task\n{task}",
        "{system}\n\n## メンバー\n{roster}\n## タスク\n{task}"
    )
}

pub fn step_prompt(system: &str, task: &str, prev: &str, instruction: &str) -> String {
    let prev = if prev.is_empty() {
        tr!("(없음)", "(none)", "(なし)")
    } else {
        prev.to_string()
    };
    tr!(
        "{system}\n\n## 전체 작업\n{task}\n\n## 이전 단계 결과\n{prev}\n\n## 너의 지시\n{instruction}",
        "{system}\n\n## Whole task\n{task}\n\n## Result of the previous step\n{prev}\n\n## Your instruction\n{instruction}",
        "{system}\n\n## タスク全体\n{task}\n\n## 前のステップの結果\n{prev}\n\n## あなたへの指示\n{instruction}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agent() {
        let a = parse_agent(
            "r",
            "---\r\ncli: codex\r\nmodel: gpt-6\r\nskills: a, b\r\ntimeout: 60\r\n---\r\n깐깐함\r\n",
        )
        .unwrap();
        assert_eq!(a.cli, "codex");
        assert_eq!(a.model.as_deref(), Some("gpt-6"));
        assert_eq!(a.skills, ["a", "b"]);
        assert_eq!(a.timeout_secs, Some(60));
        assert_eq!(a.persona, "깐깐함");
        assert!(parse_agent("x", "no header").is_err());
        assert!(parse_agent("x", "---\nmodel: m\n---\n").is_err());
    }

    #[test]
    fn review_flag_and_verdict() {
        assert!(
            parse_agent("r", "---\ncli: codex\nreview: true\n---\np")
                .unwrap()
                .review
        );
        assert!(!parse_agent("r", "---\ncli: codex\n---\np").unwrap().review);
        assert!(passed("LGTM") && passed("  **lgtm** 좋습니다") && passed("`LGTM`"));
        assert!(!passed("- 버그: off-by-one") && !passed(""));
    }

    #[test]
    fn folded_skill_description() {
        let (kv, _) =
            frontmatter("---\nname: s\ndescription: >\n  line one\n  line two\n---\nbody").unwrap();
        assert_eq!(kv["description"], "line one line two");
    }
}
