//! What this PC can do: installed CLIs and their skills. Sent to the server in `hello` (Step 3).
use crate::exec;
use corvia_core::agent::frontmatter;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// Agent CLIs, plus `gh` for opening pull requests.
pub const CLIS: [&str; 4] = ["claude", "codex", "agy", "gh"];

/// (cli, skill folder under $HOME)
// ponytail: fixed known locations; make configurable when a CLI moves them.
const SKILL_DIRS: [(&str, &str); 4] = [
    ("claude", ".claude/skills"),
    ("codex", ".agents/skills"),
    ("codex", ".codex/skills"),
    ("agy", ".gemini/antigravity-cli/builtin/skills"),
];

#[derive(Debug)]
pub struct Skill {
    pub cli: &'static str,
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// (cli, version) for each installed CLI.
pub async fn clis() -> Vec<(&'static str, String)> {
    let mut found = vec![];
    for cli in CLIS {
        if let Ok(v) = exec::run(cli, &["--version".into()], Duration::from_secs(15), None).await {
            found.push((cli, v.lines().next().unwrap_or("").to_string()));
        }
    }
    found
}

pub fn skills(home: &Path) -> Vec<Skill> {
    let mut out = vec![];
    for (cli, rel) in SKILL_DIRS {
        let mut files = vec![];
        find_skill_files(&home.join(rel), 3, &mut files);
        for path in files {
            let Some((kv, _)) = fs::read_to_string(&path)
                .ok()
                .as_deref()
                .and_then(frontmatter)
            else {
                continue;
            };
            let dir = path.parent().unwrap();
            out.push(Skill {
                cli,
                name: kv
                    .get("name")
                    .cloned()
                    .unwrap_or_else(|| dir.file_name().unwrap().to_string_lossy().into()),
                description: kv.get("description").cloned().unwrap_or_default(),
                path: dir.to_path_buf(),
            });
        }
    }
    out
}

fn find_skill_files(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let skill = dir.join("SKILL.md");
    if skill.is_file() {
        out.push(skill);
        return;
    }
    if depth == 0 {
        return;
    }
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            find_skill_files(&e.path(), depth - 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_nested_skills() {
        let home = std::env::temp_dir().join(format!("corvia-scan-{}", std::process::id()));
        let a = home.join(".claude/skills/a");
        let b = home.join(".agents/skills/group/x/b");
        for (d, text) in [
            (&a, "---\nname: alpha\ndescription: A\n---\n"),
            (&b, "---\ndescription: B\n---\n"),
        ] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("SKILL.md"), text).unwrap();
        }
        let mut found: Vec<_> = super::skills(&home)
            .into_iter()
            .map(|s| (s.cli, s.name, s.description))
            .collect();
        found.sort();
        std::fs::remove_dir_all(&home).unwrap();
        assert_eq!(
            found,
            [
                ("claude", "alpha".into(), "A".into()),
                ("codex", "b".into(), "B".into())
            ]
        );
    }
}
