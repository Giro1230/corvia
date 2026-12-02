//! Skill library. Workspace skills live here and travel with each run that uses them,
//! so every runner can use them. Installed skills are what runners reported (read-only).
use crate::{agents::slug_ok, auth::Member, ApiError, AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use corvia_core::agent::frontmatter;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/w/{workspace_id}/skills", get(list).post(create))
        .route("/w/{workspace_id}/skills/import", post(import))
        .route("/w/{workspace_id}/skills/search", get(search))
        .route("/w/{workspace_id}/skills/search/files", get(repo_files))
        .route(
            "/w/{workspace_id}/skills/{name}",
            get(one).put(update).delete(remove),
        )
}

#[derive(Serialize, sqlx::FromRow)]
struct Skill {
    name: String,
    description: String,
    body: String,
    source: Option<String>,
    updated_at: f64,
}

#[derive(Serialize, Default)]
struct InstalledSkill {
    name: String,
    description: String,
    cli: String,
    runners: Vec<String>,
}

#[derive(Serialize)]
struct Library {
    workspace: Vec<Skill>,
    installed: Vec<InstalledSkill>,
}

async fn list(State(st): State<AppState>, m: Member) -> Result<Json<Library>, ApiError> {
    let workspace = sqlx::query_as(
        "SELECT name, description, '' AS body, source, extract(epoch FROM updated_at)::float8 AS updated_at
         FROM skills WHERE workspace_id = $1 ORDER BY name",
    )
    .bind(m.workspace_id)
    .fetch_all(&st.db)
    .await?;
    let rows: Vec<(String, Value)> =
        sqlx::query_as("SELECT name, info FROM runners WHERE workspace_id = $1")
            .bind(m.workspace_id)
            .fetch_all(&st.db)
            .await?;
    let mut installed: BTreeMap<String, InstalledSkill> = BTreeMap::new();
    for (runner, info) in rows {
        for s in info["skills"].as_array().into_iter().flatten() {
            let Some(name) = s["name"].as_str() else {
                continue;
            };
            let e = installed
                .entry(name.to_string())
                .or_insert_with(|| InstalledSkill {
                    name: name.to_string(),
                    description: s["description"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(200)
                        .collect(),
                    cli: s["cli"].as_str().unwrap_or("").to_string(),
                    runners: vec![],
                });
            if !e.runners.contains(&runner) {
                e.runners.push(runner.clone());
            }
        }
    }
    Ok(Json(Library {
        workspace,
        installed: installed.into_values().collect(),
    }))
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "스킬을 찾을 수 없습니다")
}

async fn one(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
) -> Result<Json<Skill>, ApiError> {
    let skill = sqlx::query_as(
        "SELECT name, description, body, source, extract(epoch FROM updated_at)::float8 AS updated_at
         FROM skills WHERE workspace_id = $1 AND name = $2",
    )
    .bind(m.workspace_id)
    .bind(&name)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(not_found)?;
    Ok(Json(skill))
}

#[derive(Deserialize)]
struct Input {
    name: String,
    #[serde(default)]
    description: String,
    body: String,
    #[serde(default)]
    source: Option<String>,
}

const MAX_BODY: usize = 50_000;

fn validate(mut i: Input) -> Result<Input, ApiError> {
    let bad = |m: &str| ApiError::new(StatusCode::BAD_REQUEST, m);
    i.name = i.name.trim().to_string();
    if !slug_ok(&i.name, 64, "") || i.name == "import" {
        return Err(bad("스킬 이름은 영문 소문자 · 숫자 · - · _ 로 64자 이내"));
    }
    i.description = i.description.trim().chars().take(300).collect();
    i.body = i.body.trim().to_string();
    if i.body.is_empty() || i.body.chars().count() > MAX_BODY {
        return Err(bad("스킬 내용은 1~50000자"));
    }
    i.source = i
        .source
        .filter(|s| s.starts_with("https://raw.githubusercontent.com/"));
    Ok(i)
}

async fn create(
    State(st): State<AppState>,
    m: Member,
    Json(i): Json<Input>,
) -> Result<StatusCode, ApiError> {
    let i = validate(i)?;
    let res = sqlx::query("INSERT INTO skills (workspace_id, name, description, body, source) VALUES ($1, $2, $3, $4, $5)")
        .bind(m.workspace_id)
        .bind(&i.name)
        .bind(&i.description)
        .bind(&i.body)
        .bind(&i.source)
        .execute(&st.db)
        .await;
    match res {
        Err(e) if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") => Err(
            ApiError::new(StatusCode::CONFLICT, "같은 이름의 스킬이 이미 있습니다"),
        ),
        r => r.map(|_| StatusCode::CREATED).map_err(Into::into),
    }
}

async fn update(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
    Json(mut i): Json<Input>,
) -> Result<StatusCode, ApiError> {
    i.name = name;
    let i = validate(i)?;
    let n = sqlx::query(
        "UPDATE skills SET description = $3, body = $4, source = COALESCE($5, source), updated_at = now()
         WHERE workspace_id = $1 AND name = $2",
    )
    .bind(m.workspace_id)
    .bind(&i.name)
    .bind(&i.description)
    .bind(&i.body)
    .bind(&i.source)
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(st): State<AppState>,
    m: Member,
    Path((_, name)): Path<(Uuid, String)>,
) -> Result<StatusCode, ApiError> {
    let n = sqlx::query("DELETE FROM skills WHERE workspace_id = $1 AND name = $2")
        .bind(m.workspace_id)
        .bind(&name)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The raw file a GitHub skill address points at. Only github.com / raw.githubusercontent.com
/// addresses are accepted, and the result is always on raw.githubusercontent.com: the server
/// fetches it, so it must not be steerable to other hosts (SSRF).
pub fn raw_url(url: &str) -> Result<String, String> {
    let url = url.trim().trim_end_matches('/');
    let path = if let Some(p) = url.strip_prefix("https://raw.githubusercontent.com/") {
        p.to_string()
    } else if let Some(p) = url.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = p.split('/').collect();
        // owner/repo/(blob|tree)/ref[/path...]
        if parts.len() < 4 || !matches!(parts[2], "blob" | "tree") {
            return Err("파일이나 폴더 주소를 넣으세요 (…/blob/… 또는 …/tree/…)".into());
        }
        let mut path = [&parts[..2], &parts[3..]].concat().join("/");
        if parts[2] == "tree" || !path.ends_with(".md") {
            path.push_str("/SKILL.md");
        }
        path
    } else {
        return Err("GitHub 주소(https://github.com/… 또는 https://raw.githubusercontent.com/…)만 가져올 수 있습니다".into());
    };
    let segments: Vec<&str> = path.split('/').collect();
    let safe = segments.len() >= 4
        && segments
            .iter()
            .all(|s| !s.is_empty() && *s != "." && *s != "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
        && path.ends_with(".md");
    if !safe {
        return Err("지원하지 않는 GitHub 주소입니다".into());
    }
    Ok(format!("https://raw.githubusercontent.com/{path}"))
}

#[derive(Deserialize)]
struct ImportReq {
    url: String,
}

#[derive(Serialize)]
struct Preview {
    name: String,
    description: String,
    body: String,
    source: String,
}

const MAX_FETCH: usize = 200_000;

/// Fetches a SKILL.md from GitHub and returns a preview; nothing is saved until the user
/// saves it. Only the document is imported (no scripts).
async fn import(_m: Member, Json(req): Json<ImportReq>) -> Result<Json<Preview>, ApiError> {
    let bad = |m: String| ApiError(StatusCode::BAD_REQUEST, m);
    let source = raw_url(&req.url).map_err(bad)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .user_agent("corvia")
        .build()
        .map_err(|e| bad(e.to_string()))?;
    let mut res = client
        .get(&source)
        .send()
        .await
        .map_err(|e| bad(format!("가져오기 실패: {e}")))?;
    if !res.status().is_success() {
        return Err(bad(format!(
            "가져오기 실패: HTTP {} ({source})",
            res.status()
        )));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| bad(e.to_string()))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_FETCH {
            return Err(bad("파일이 너무 큽니다 (200KB 초과)".into()));
        }
    }
    let text = String::from_utf8(bytes).map_err(|_| bad("텍스트 파일이 아닙니다".into()))?;
    let (kv, body) = frontmatter(&text).unwrap_or_default();
    let body = if kv.is_empty() {
        text.trim().to_string()
    } else {
        body
    };
    let folder = source.rsplit('/').nth(1).unwrap_or("skill");
    let name = kv.get("name").map(String::as_str).unwrap_or(folder);
    let name: String = name
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(64)
        .collect();
    Ok(Json(Preview {
        name,
        description: kv.get("description").cloned().unwrap_or_default(),
        body,
        source,
    }))
}

/// A search result: a SKILL.md file (`path`, `url` to import), or, without a token, a repository
/// to look inside (`repo_files`).
#[derive(Serialize, Debug, PartialEq)]
struct Hit {
    repo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stars: Option<u64>,
}

#[derive(Deserialize)]
struct SearchQ {
    q: String,
}

#[derive(Deserialize)]
struct RepoQ {
    repo: String,
}

/// `owner/name` as GitHub allows it; it becomes part of an api.github.com path.
fn repo_ok(repo: &str) -> bool {
    let parts: Vec<&str> = repo.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 100
                && *p != "."
                && *p != ".."
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
}

/// GET from api.github.com only (the path is ours; user text goes in query values).
/// `CORVIA_GITHUB_TOKEN`, when the server has it, lifts the request limits and allows code search.
/// The token may reach private repositories, so every caller keeps only public results.
async fn github(path: &str, query: &[(&str, &str)]) -> Result<Value, ApiError> {
    let bad = |m: String| ApiError(StatusCode::BAD_GATEWAY, m);
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .user_agent("corvia")
        .build()
        .map_err(|e| bad(e.to_string()))?;
    let query: Vec<String> = query
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect();
    let mut req = client
        .get(format!("https://api.github.com{path}?{}", query.join("&")))
        .header("Accept", "application/vnd.github+json");
    if let Some(t) = token() {
        req = req.bearer_auth(t);
    }
    let mut res = req
        .send()
        .await
        .map_err(|e| bad(format!("GitHub 연결 실패: {e}")))?;
    match res.status().as_u16() {
        200 => {}
        403 | 429 => {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "GitHub 요청 한도에 걸렸습니다. 잠시 뒤에 다시 하거나, 서버에 CORVIA_GITHUB_TOKEN을 설정하세요",
            ))
        }
        404 => return Err(ApiError::new(StatusCode::NOT_FOUND, "GitHub에서 찾을 수 없습니다")),
        s => return Err(bad(format!("GitHub 응답 HTTP {s}"))),
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| bad(e.to_string()))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > 5_000_000 {
            return Err(bad("GitHub 응답이 너무 큽니다".into()));
        }
    }
    serde_json::from_slice(&bytes).map_err(|e| bad(e.to_string()))
}

/// Percent-encodes a query value: everything but unreserved characters.
fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn token() -> Option<String> {
    std::env::var("CORVIA_GITHUB_TOKEN")
        .ok()
        .filter(|t| !t.is_empty())
}

/// Search GitHub for skills: SKILL.md files when the server has a token (code search needs
/// one), otherwise repositories.
async fn search(_m: Member, Query(q): Query<SearchQ>) -> Result<Json<Value>, ApiError> {
    let q = q.q.trim();
    if q.is_empty() || q.chars().count() > 100 {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "검색어는 1~100자"));
    }
    let code = token().is_some();
    let hits = if code {
        let v = github(
            "/search/code",
            &[("q", &format!("{q} filename:SKILL.md")), ("per_page", "20")],
        )
        .await?;
        code_hits(&v)
    } else {
        let v = github(
            "/search/repositories",
            &[
                ("q", &format!("{q} skills")),
                ("sort", "stars"),
                ("per_page", "10"),
            ],
        )
        .await?;
        repo_hits(&v)
    };
    Ok(Json(serde_json::json!({ "files": code, "hits": hits })))
}

/// The SKILL.md files in a repository (its default branch).
async fn repo_files(_m: Member, Query(q): Query<RepoQ>) -> Result<Json<Vec<Hit>>, ApiError> {
    if !repo_ok(&q.repo) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "저장소는 owner/name 형식",
        ));
    }
    // the server's token may see private repositories; members only get public ones
    let info = github(&format!("/repos/{}", q.repo), &[]).await?;
    if info["private"] != Value::Bool(false) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "GitHub에서 찾을 수 없습니다",
        ));
    }
    let v = github(
        &format!("/repos/{}/git/trees/HEAD", q.repo),
        &[("recursive", "1")],
    )
    .await?;
    Ok(Json(tree_hits(&q.repo, &v)))
}

fn code_hits(v: &Value) -> Vec<Hit> {
    let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter(|i| i["repository"]["private"] == Value::Bool(false)) // public only (see `github`)
        .filter_map(|i| {
            let url = i["html_url"].as_str()?;
            raw_url(url).ok()?; // only what the import accepts
            Some(Hit {
                repo: i["repository"]["full_name"].as_str()?.into(),
                path: i["path"].as_str().map(Into::into),
                url: Some(url.into()),
                description: i["repository"]["description"].as_str().map(Into::into),
                stars: None,
            })
        })
        .collect()
}

fn repo_hits(v: &Value) -> Vec<Hit> {
    let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter(|i| i["private"] == Value::Bool(false))
        .filter_map(|i| {
            let repo = i["full_name"].as_str().filter(|r| repo_ok(r))?;
            Some(Hit {
                repo: repo.into(),
                path: None,
                url: None,
                description: i["description"].as_str().map(Into::into),
                stars: i["stargazers_count"].as_u64(),
            })
        })
        .collect()
}

fn tree_hits(repo: &str, v: &Value) -> Vec<Hit> {
    let items = v["tree"].as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter_map(|i| i["path"].as_str())
        .filter(|p| *p == "SKILL.md" || p.ends_with("/SKILL.md"))
        .filter_map(|p| {
            let url = format!("https://github.com/{repo}/blob/HEAD/{p}");
            raw_url(&url).ok()?;
            Some(Hit {
                repo: repo.into(),
                path: Some(p.into()),
                url: Some(url),
                description: None,
                stars: None,
            })
        })
        .take(100)
        .collect()
}

/// Bodies of the workspace skills that `names` refers to; installed skills aren't here.
pub async fn bodies(
    db: &sqlx::PgPool,
    workspace_id: Uuid,
    names: &[&str],
) -> Result<BTreeMap<String, String>, sqlx::Error> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT name, body FROM skills WHERE workspace_id = $1 AND name = ANY($2)")
            .bind(workspace_id)
            .bind(names)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::{code_hits, raw_url, repo_hits, repo_ok, tree_hits};

    #[test]
    fn github_search_results() {
        assert_eq!(super::encode("tdd x&y=/한"), "tdd%20x%26y%3D%2F%ED%95%9C");
        assert!(repo_ok("anthropics/skills") && repo_ok("a.b/c-d_e"));
        assert!(
            !repo_ok("a")
                && !repo_ok("a/b/c")
                && !repo_ok("../x")
                && !repo_ok("a/..")
                && !repo_ok("a/b?x")
        );
        let code = serde_json::json!({"items": [
            {"path": "tdd/SKILL.md", "html_url": "https://github.com/acme/skills/blob/abc123/tdd/SKILL.md",
             "repository": {"full_name": "acme/skills", "description": "d", "private": false}},
            {"path": "s/SKILL.md", "html_url": "https://github.com/acme/secret/blob/abc123/s/SKILL.md",
             "repository": {"full_name": "acme/secret", "private": true}},
            {"path": "x/SKILL.md", "html_url": "https://evil.com/x/SKILL.md", "repository": {"full_name": "e/x"}}
        ]});
        let hits = code_hits(&code);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path.as_deref(), Some("tdd/SKILL.md"));
        let tree = serde_json::json!({"tree": [
            {"path": "README.md"}, {"path": "SKILL.md"}, {"path": "a/b/SKILL.md"}, {"path": "bad name/SKILL.md"}
        ]});
        let files: Vec<_> = tree_hits("acme/skills", &tree)
            .into_iter()
            .map(|h| h.url.unwrap())
            .collect();
        assert_eq!(
            files,
            [
                "https://github.com/acme/skills/blob/HEAD/SKILL.md",
                "https://github.com/acme/skills/blob/HEAD/a/b/SKILL.md"
            ]
        );
        let repos = serde_json::json!({"items": [
            {"full_name": "acme/skills", "stargazers_count": 7, "private": false},
            {"full_name": "../x", "private": false},
            {"full_name": "acme/secret", "private": true}
        ]});
        assert_eq!(repo_hits(&repos).len(), 1);
    }

    #[test]
    fn github_addresses() {
        let raw = "https://raw.githubusercontent.com/acme/skills/main/tdd/SKILL.md";
        assert_eq!(
            raw_url("https://github.com/acme/skills/blob/main/tdd/SKILL.md").unwrap(),
            raw
        );
        assert_eq!(
            raw_url("https://github.com/acme/skills/tree/main/tdd/").unwrap(),
            raw
        );
        assert_eq!(raw_url(raw).unwrap(), raw);
        assert_eq!(
            raw_url("https://github.com/acme/skills/tree/main").unwrap(),
            "https://raw.githubusercontent.com/acme/skills/main/SKILL.md"
        );
        for bad in [
            "https://evil.com/acme/skills/main/SKILL.md",
            "http://github.com/acme/skills/blob/main/SKILL.md",
            "https://github.com.evil.com/acme/skills/blob/main/SKILL.md",
            "https://github.com/acme/skills",
            "https://github.com/acme/skills/blob/main/../../x/SKILL.md",
            "https://raw.githubusercontent.com/acme/skills/main/SKILL.md?x=1",
            "https://raw.githubusercontent.com/acme/skills/main/run.sh",
            "https://raw.githubusercontent.com@evil.com/a/b/c/SKILL.md",
        ] {
            assert!(raw_url(bad).is_err(), "{bad}");
        }
    }
}
