//! Office presets (team + skills), and seeding new workspaces with the dev office.
//! The dev team files also drive `corvia runner --local`.
use corvia_core::agent::{parse_agent, Agent};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub struct Preset {
    pub key: &'static str,
    agents: &'static [(&'static str, &'static str)],
}

pub const PRESETS: [Preset; 3] = [
    Preset {
        key: "dev",
        agents: &[
            (
                "orchestrator",
                include_str!("../../../agents/orchestrator.md"),
            ),
            ("researcher", include_str!("../../../agents/researcher.md")),
            ("coder", include_str!("../../../agents/coder.md")),
            ("reviewer", include_str!("../../../agents/reviewer.md")),
        ],
    },
    Preset {
        key: "docs",
        agents: &[
            (
                "orchestrator",
                include_str!("../../../offices/docs/orchestrator.md"),
            ),
            (
                "researcher",
                include_str!("../../../offices/docs/researcher.md"),
            ),
            ("writer", include_str!("../../../offices/docs/writer.md")),
            ("editor", include_str!("../../../offices/docs/editor.md")),
        ],
    },
    Preset {
        key: "research",
        agents: &[
            (
                "orchestrator",
                include_str!("../../../offices/research/orchestrator.md"),
            ),
            (
                "searcher",
                include_str!("../../../offices/research/searcher.md"),
            ),
            (
                "analyst",
                include_str!("../../../offices/research/analyst.md"),
            ),
            (
                "critic",
                include_str!("../../../offices/research/critic.md"),
            ),
        ],
    },
];

impl Preset {
    /// Shown in the request's language, and saved as the office name when seeding.
    pub fn name(&self) -> String {
        match self.key {
            "dev" => tr!("개발 오피스", "Dev office", "開発オフィス"),
            "docs" => tr!("문서 오피스", "Docs office", "ドキュメントオフィス"),
            _ => tr!("리서치 오피스", "Research office", "リサーチオフィス"),
        }
    }

    pub fn description(&self) -> String {
        match self.key {
            "dev" => tr!(
                "코드 수정 · 리뷰",
                "Code changes · review",
                "コード修正・レビュー"
            ),
            "docs" => tr!(
                "회의록 · 보고서 작성",
                "Meeting notes · reports",
                "議事録・レポート作成"
            ),
            _ => tr!(
                "자료 비교 · 근거 정리",
                "Compare sources · organize evidence",
                "資料比較・根拠の整理"
            ),
        }
    }

    pub fn agents(&self) -> Vec<Agent> {
        self.agents
            .iter()
            .map(|(n, t)| parse_agent(n, t).expect("bundled agent template"))
            .collect()
    }
}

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

pub async fn insert_agent(
    db: &mut PgConnection,
    workspace_id: Uuid,
    office_id: Uuid,
    a: &Agent,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO agents (workspace_id, office_id, name, description, cli, model, skills, timeout_secs, persona, review, character)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) ON CONFLICT (office_id, name) DO NOTHING",
    )
    .bind(workspace_id)
    .bind(office_id)
    .bind(&a.name)
    .bind(&a.description)
    .bind(&a.cli)
    .bind(&a.model)
    .bind(&a.skills)
    .bind(a.timeout_secs.map(|t| t as i32))
    .bind(&a.persona)
    .bind(a.review)
    .bind(&a.character)
    .execute(db)
    .await?;
    Ok(())
}

/// Creates an office with `agents`. Returns its id; a duplicate name is a unique violation.
pub async fn create_office(
    db: &mut PgConnection,
    workspace_id: Uuid,
    name: &str,
    template: Option<&str>,
    agents: &[Agent],
) -> Result<Uuid, sqlx::Error> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO offices (workspace_id, name, template) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(template)
    .fetch_one(&mut *db)
    .await?;
    for a in agents {
        insert_agent(db, workspace_id, id, a).await?;
    }
    Ok(id)
}

/// Seeds workspaces that never got the default skills / dev office. Deleting them later
/// won't bring them back (each has its own flag).
pub async fn seed(db: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let pending: Vec<Uuid> =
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

    let pending: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM workspaces WHERE NOT agents_seeded FOR UPDATE")
            .fetch_all(&mut *tx)
            .await?;
    let dev = &PRESETS[0];
    for ws in pending {
        create_office(&mut tx, ws, &dev.name(), Some(dev.key), &dev.agents()).await?;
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
    fn presets_parse_and_use_bundled_skills() {
        for p in &super::PRESETS {
            let agents = p.agents();
            assert!(
                agents.iter().any(|a| a.name == "orchestrator"),
                "{} has no orchestrator",
                p.key
            );
            assert!(
                agents.iter().any(|a| a.review),
                "{} has no review agent",
                p.key
            );
            for a in &agents {
                for skill in &a.skills {
                    assert!(
                        super::SKILLS.iter().any(|(n, _, _)| n == skill),
                        "{} uses unbundled skill {skill}",
                        a.name
                    );
                }
            }
        }
    }
}
