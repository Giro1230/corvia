//! Default "dev office" team, seeded once into every workspace.
//! The same files drive `crew runner --local`.
use crew_core::agent::{parse_agent, system_prompt, Agent};
use sqlx::PgPool;

const DEV_TEAM: [(&str, &str); 4] = [
    (
        "orchestrator",
        include_str!("../../../agents/orchestrator.md"),
    ),
    ("researcher", include_str!("../../../agents/researcher.md")),
    ("coder", include_str!("../../../agents/coder.md")),
    ("reviewer", include_str!("../../../agents/reviewer.md")),
];

const SKILLS: [(&str, &str); 2] = [
    ("code-style", include_str!("../../../skills/code-style.md")),
    (
        "review-checklist",
        include_str!("../../../skills/review-checklist.md"),
    ),
];

/// Template agent with its bundled skill docs folded into the persona.
// ponytail: runners only know their own installed skills until the skill library (Step 7).
fn template(name: &str, text: &str) -> Agent {
    let mut a = parse_agent(name, text).expect("bundled agent template");
    let doc = |n: &str| {
        SKILLS
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.to_string())
            .ok_or(format!("no bundled skill {n}"))
    };
    a.persona = system_prompt(&a, doc).expect("bundled skill");
    a.skills.clear();
    a
}

/// Seeds workspaces that never got the default team. Deleting agents later won't bring them back.
pub async fn seed_agents(db: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let pending: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM workspaces WHERE NOT agents_seeded FOR UPDATE")
            .fetch_all(&mut *tx)
            .await?;
    for ws in pending {
        for (name, text) in DEV_TEAM {
            let a = template(name, text);
            sqlx::query(
                "INSERT INTO agents (workspace_id, name, description, cli, model, skills, timeout_secs, persona, review)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (workspace_id, name) DO NOTHING",
            )
            .bind(ws)
            .bind(&a.name)
            .bind(&a.description)
            .bind(&a.cli)
            .bind(&a.model)
            .bind(&a.skills)
            .bind(a.timeout_secs.map(|t| t as i32))
            .bind(&a.persona)
            .bind(a.review)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE workspaces SET agents_seeded = true WHERE id = $1")
            .bind(ws)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_templates_parse() {
        for (name, text) in super::DEV_TEAM {
            let a = super::template(name, text);
            assert!(a.skills.is_empty());
            if name == "coder" {
                assert!(a.persona.contains("# Skill: code-style"));
            }
        }
    }
}
