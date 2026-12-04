//! Server <-> runner messages over WebSocket (JSON text frames).
//! Runner authenticates with `Authorization: Bearer <runner token>`,
//! or `Authorization: Pair <code>` once to obtain that token.
use crate::agent::Agent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CliInfo {
    pub name: String,
    pub version: String,
    /// Model names this CLI accepts; empty when it can't tell (or from an older runner).
    #[serde(default)]
    pub models: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillInfo {
    pub cli: String,
    pub name: String,
    pub description: String,
}

/// A git repo the runner's owner allowed (`corvia runner project add`).
/// The server only ever refers to projects by name; the runner maps name -> path itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub name: String,
    pub path: String,
    pub branch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyAction {
    /// Merge the run's branch into the branch it started from.
    Merge,
    /// Delete the run's branch.
    Discard,
    /// Push the run's branch to `origin` and open a pull request with `gh`.
    Pr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunnerMsg {
    Hello {
        version: String,
        clis: Vec<CliInfo>,
        skills: Vec<SkillInfo>,
        #[serde(default)]
        projects: Vec<ProjectInfo>,
    },
    Event {
        run_id: String,
        event: RunEvent,
    },
    ApplyResult {
        run_id: String,
        action: ApplyAction,
        ok: bool,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Paired {
        token: String,
    },
    Dispatch {
        run_id: String,
        task: String,
        agents: Vec<Agent>,
        /// Project name; agents then edit files in a worktree of it.
        #[serde(default)]
        project: Option<String>,
        /// Workspace skills the team uses: name -> document. Preferred over installed skills.
        #[serde(default)]
        skills: std::collections::BTreeMap<String, String>,
        /// The task's language: prompt headings and the runner's messages use it.
        #[serde(default)]
        lang: crate::i18n::Lang,
    },
    /// Stop a run: kill its CLI and clean up its worktree (or skip it if not started).
    Cancel {
        run_id: String,
    },
    /// The runner derives the branch from `run_id` itself; it never takes a branch name.
    Apply {
        run_id: String,
        action: ApplyAction,
        project: String,
        base_branch: String,
        /// PR title and body (only for `Pr`).
        #[serde(default)]
        title: String,
        #[serde(default)]
        body: String,
        /// The language of whoever asked: the runner's messages use it.
        #[serde(default)]
        lang: crate::i18n::Lang,
    },
}

/// Progress of one run, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunEvent {
    Plan {
        text: String,
    },
    StepStart {
        idx: u32,
        agent: String,
        instruction: String,
    },
    /// While a step runs: everything it has written and done so far (replaces the last one).
    StepProgress {
        idx: u32,
        text: String,
    },
    StepDone {
        idx: u32,
        output: String,
    },
    /// Project runs only, before `Done`: what the agents changed, committed on `branch`.
    Changes {
        branch: String,
        base_branch: String,
        base_commit: String,
        stat: String,
        diff: String,
    },
    Failed {
        error: String,
    },
    Done,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format() {
        let m = RunnerMsg::Event {
            run_id: "r1".into(),
            event: RunEvent::StepDone {
                idx: 2,
                output: "ok".into(),
            },
        };
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(
            json,
            r#"{"type":"event","run_id":"r1","event":{"kind":"step_done","idx":2,"output":"ok"}}"#
        );
        assert_eq!(serde_json::from_str::<RunnerMsg>(&json).unwrap(), m);
    }
}
