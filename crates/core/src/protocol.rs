//! Server <-> runner messages over WebSocket (JSON text frames).
//! Runner authenticates with `Authorization: Bearer <runner token>`,
//! or `Authorization: Pair <code>` once to obtain that token.
use crate::agent::Agent;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CliInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillInfo {
    pub cli: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunnerMsg {
    Hello {
        version: String,
        clis: Vec<CliInfo>,
        skills: Vec<SkillInfo>,
    },
    Event {
        run_id: String,
        event: RunEvent,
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
    StepDone {
        idx: u32,
        output: String,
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
