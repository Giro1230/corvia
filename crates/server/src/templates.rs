//! Default "dev office" team and its skills, seeded once into every workspace.
//! The same files drive `crew runner --local`.
use crew_core::agent::parse_agent;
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

/// (name, description, document) — workspace skills, sent to runners with each run.
const SKILLS: [(&str, &str, &str); 2] = [
    (
        "code-style",
        "짧고 읽기 쉬운 코드 규칙",
        include_str!("../../../skills/code-style.md"),
    ),
    (
        "review-checklist",
        "버그 · 엣지 케이스 리뷰 순서",
        include_str!("../../../skills/review-checklist.md"),
    ),
];

/// Seeds workspaces that never got the default team / skills. Deleting them later won't
/// bring them back (each has its own flag).
pub async fn seed(db: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let pending: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM workspaces WHERE NOT skills_seeded FOR UPDATE")
            .fetch_all(&mut *tx)
            .await?;
    for ws in pending {
        for (name, description, body) in SKILLS {
            sqlx::query(
                "INSERT INTO skills (workspace_id, name, description, body) VALUES ($1, $2, $3, $4)
                 ON CONFLICT (workspace_id, name) DO NOTHING",
            )
            .bind(ws)
            .bind(name)
            .bind(description)
            .bind(body.trim())
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE workspaces SET skills_seeded = true WHERE id = $1")
            .bind(ws)
            .execute(&mut *tx)
            .await?;
    }

    let pending: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM workspaces WHERE NOT agents_seeded FOR UPDATE")
            .fetch_all(&mut *tx)
            .await?;
    for ws in pending {
        for (name, text) in DEV_TEAM {
            let a = parse_agent(name, text).expect("bundled agent template");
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
    fn team_skills_are_bundled() {
        for (name, text) in super::DEV_TEAM {
            let a = crew_core::agent::parse_agent(name, text).unwrap();
            for skill in &a.skills {
                assert!(
                    super::SKILLS.iter().any(|(n, _, _)| n == skill),
                    "{name} uses unbundled skill {skill}"
                );
            }
        }
    }
}
