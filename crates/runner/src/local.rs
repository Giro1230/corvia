//! `crew runner --local`: run a task on this PC without a server.
use crate::cli;
use crew_core::{
    agent::{parse_agent, plan_prompt, step_prompt, system_prompt, Agent},
    plan::parse_plan,
};
use std::{collections::BTreeMap, fs, path::Path};

/// What happened during a run. The server will receive these over WS (Step 3).
#[derive(Debug)]
pub enum Event<'a> {
    Plan(&'a str),
    StepStart {
        agent: &'a Agent,
        instruction: &'a str,
    },
    StepDone {
        agent: &'a Agent,
        output: &'a str,
    },
}

pub fn load_agents(dir: &Path) -> Result<BTreeMap<String, Agent>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut agents = BTreeMap::new();
    for p in entries.filter_map(|e| e.ok().map(|e| e.path())) {
        if p.extension().is_some_and(|x| x == "md") {
            let name = p.file_stem().unwrap().to_string_lossy().to_string();
            let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let agent = parse_agent(&name, &text).map_err(|e| format!("{}: {e}", p.display()))?;
            agents.insert(name, agent);
        }
    }
    Ok(agents)
}

pub async fn run(dir: &Path, task: &str, mut on: impl FnMut(Event)) -> Result<(), String> {
    let agents = load_agents(&dir.join("agents"))?;
    let orch = agents
        .get("orchestrator")
        .ok_or("agents/orchestrator.md required")?;
    let skill = |n: &str| {
        fs::read_to_string(dir.join("skills").join(format!("{n}.md")))
            .map_err(|e| format!("skills/{n}.md: {e}"))
    };
    let team: Vec<&Agent> = agents
        .values()
        .filter(|a| a.name != "orchestrator")
        .collect();

    let plan_text = cli::ask(
        orch,
        &plan_prompt(&system_prompt(orch, skill)?, &team, task),
    )
    .await?;
    on(Event::Plan(&plan_text));
    let plan = parse_plan(&plan_text, |n| {
        n != "orchestrator" && agents.contains_key(n)
    });
    if plan.is_empty() {
        return Err("orchestrator returned no `agent: instruction` lines".into());
    }

    let mut prev = String::new();
    for (name, instruction) in &plan {
        let a = &agents[name];
        on(Event::StepStart {
            agent: a,
            instruction,
        });
        prev = cli::ask(
            a,
            &step_prompt(&system_prompt(a, skill)?, task, &prev, instruction),
        )
        .await?;
        on(Event::StepDone {
            agent: a,
            output: &prev,
        });
    }
    Ok(())
}
