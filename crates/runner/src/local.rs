//! `corvia runner --local`: run a task on this PC without a server.
use corvia_core::{agent::parse_agent, agent::Agent, protocol::RunEvent};
use std::{collections::BTreeMap, fs, path::Path};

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

pub async fn run(dir: &Path, task: &str, on: impl Fn(RunEvent) + Sync) -> Result<(), String> {
    let agents = load_agents(&dir.join("agents"))?;
    let skill = |n: &str| {
        fs::read_to_string(dir.join("skills").join(format!("{n}.md")))
            .map_err(|e| format!("skills/{n}.md: {e}"))
    };
    crate::run::orchestrate(&agents, task, skill, &crate::run::Cli { cwd: None }, on).await
}
