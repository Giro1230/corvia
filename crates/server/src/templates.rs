//! Office presets (team + skills), and seeding new workspaces with the dev office.
//! The dev team files also drive `corvia runner --local`.
use corvia_core::agent::{parse_agent, Agent};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// A bundled file in Korean, English and Japanese: `<dir>/<name>.md`, `<dir>/en/…`, `<dir>/ja/…`.
macro_rules! md {
    ($dir:literal, $name:literal) => {
        [
            include_str!(concat!("../../../", $dir, "/", $name, ".md")),
            include_str!(concat!("../../../", $dir, "/en/", $name, ".md")),
            include_str!(concat!("../../../", $dir, "/ja/", $name, ".md")),
        ]
    };
}

/// The text for the current language.
fn pick<T: Copy>([ko, en, ja]: [T; 3]) -> T {
    match crate::i18n::lang() {
        crate::i18n::Lang::Ko => ko,
        crate::i18n::Lang::En => en,
        crate::i18n::Lang::Ja => ja,
    }
}

pub struct Preset {
    pub key: &'static str,
    agents: &'static [(&'static str, [&'static str; 3])],
}

pub const PRESETS: [Preset; 3] = [
    Preset {
        key: "dev",
        agents: &[
            ("orchestrator", md!("agents", "orchestrator")),
            ("researcher", md!("agents", "researcher")),
            ("coder", md!("agents", "coder")),
            ("reviewer", md!("agents", "reviewer")),
        ],
    },
    Preset {
        key: "docs",
        agents: &[
            ("orchestrator", md!("offices/docs", "orchestrator")),
            ("researcher", md!("offices/docs", "researcher")),
            ("writer", md!("offices/docs", "writer")),
            ("editor", md!("offices/docs", "editor")),
        ],
    },
    Preset {
        key: "research",
        agents: &[
            ("orchestrator", md!("offices/research", "orchestrator")),
            ("searcher", md!("offices/research", "searcher")),
            ("analyst", md!("offices/research", "analyst")),
            ("critic", md!("offices/research", "critic")),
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
            .map(|(n, t)| parse_agent(n, pick(*t)).expect("bundled agent template"))
            .collect()
    }
}

type Text = [&'static str; 3];
/// (name, description, document) — workspace skills, sent to runners with each run.
const SKILLS: [(&str, Text, Text); 2] = [
    (
        "code-style",
        [
            "짧고 읽기 쉬운 코드 규칙",
            "Rules for short, readable code",
            "短く読みやすいコードのルール",
        ],
        md!("skills", "code-style"),
    ),
    (
        "review-checklist",
        [
            "버그 · 엣지 케이스 리뷰 순서",
            "Review order for bugs · edge cases",
            "バグ・エッジケースのレビュー手順",
        ],
        md!("skills", "review-checklist"),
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
            .bind(pick(description))
            .bind(pick(body).trim())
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
