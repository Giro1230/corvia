//! One run: the orchestrator plans, then each step runs on its agent's CLI.
use crate::cli;
use crew_core::{
    agent::{plan_prompt, step_prompt, system_prompt, Agent},
    plan::parse_plan,
    protocol::RunEvent,
};
use std::{collections::BTreeMap, path::Path};

/// `cwd`: the project worktree agents may edit, or None for a text-only run.
pub async fn orchestrate(
    agents: &BTreeMap<String, Agent>,
    task: &str,
    cwd: Option<&Path>,
    skill_doc: impl Fn(&str) -> Result<String, String>,
    mut on: impl FnMut(RunEvent),
) -> Result<(), String> {
    let orch = agents.get("orchestrator").ok_or("no orchestrator agent")?;
    let team: Vec<&Agent> = agents
        .values()
        .filter(|a| a.name != "orchestrator")
        .collect();

    let plan_text = cli::ask(
        orch,
        &plan_prompt(&system_prompt(orch, &skill_doc)?, &team, task),
        cwd,
    )
    .await?;
    on(RunEvent::Plan {
        text: plan_text.clone(),
    });
    let plan = parse_plan(&plan_text, |n| {
        n != "orchestrator" && agents.contains_key(n)
    });
    if plan.is_empty() {
        return Err("orchestrator returned no `agent: instruction` lines".into());
    }

    let mut prev = String::new();
    for (idx, (name, instruction)) in plan.into_iter().enumerate() {
        let idx = idx as u32;
        let a = &agents[&name];
        on(RunEvent::StepStart {
            idx,
            agent: name,
            instruction: instruction.clone(),
        });
        prev = cli::ask(
            a,
            &step_prompt(&system_prompt(a, &skill_doc)?, task, &prev, &instruction),
            cwd,
        )
        .await?;
        on(RunEvent::StepDone {
            idx,
            output: prev.clone(),
        });
    }
    Ok(())
}
