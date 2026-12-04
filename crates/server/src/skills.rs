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
    ApiError::new(
        StatusCode::NOT_FOUND,
        &tr!(
            "스킬을 찾을 수 없습니다",
            "Skill not found",
            "スキルが見つかりません"
        ),
    )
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
        return Err(bad(&tr!(
            "스킬 이름은 영문 소문자 · 숫자 · - · _ 로 64자 이내",
            "Skill name must be up to 64 lowercase letters, digits, - or _",
            "スキル名は英小文字・数字・-・_ で64文字以内にしてください"
        )));
    }
    i.description = i.description.trim().chars().take(300).collect();
    i.body = i.body.trim().to_string();
    if i.body.is_empty() || i.body.chars().count() > MAX_BODY {
        return Err(bad(&tr!(
            "스킬 내용은 1~50000자",
            "Skill content must be 1–50000 characters",
            "スキルの内容は1〜50000文字にしてください"
        )));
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
        Err(e) if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") => {
            Err(ApiError::new(
                StatusCode::CONFLICT,
                &tr!(
                    "같은 이름의 스킬이 이미 있습니다",
                    "A skill with this name already exists",
                    "同じ名前のスキルがすでにあります"
                ),
            ))
        }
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
            return Err(tr!(
                "파일이나 폴더 주소를 넣으세요 (…/blob/… 또는 …/tree/…)",
                "Enter a file or folder URL (…/blob/… or …/tree/…)",
                "ファイルまたはフォルダのURLを入力してください(…/blob/… または …/tree/…)"
            ));
        }
        let mut path = [&parts[..2], &parts[3..]].concat().join("/");
        if parts[2] == "tree" || !path.ends_with(".md") {
            path.push_str("/SKILL.md");
        }
        path
    } else {
        return Err(tr!("GitHub 주소(https://github.com/… 또는 https://raw.githubusercontent.com/…)만 가져올 수 있습니다", "Only GitHub URLs (https://github.com/… or https://raw.githubusercontent.com/…) can be imported", "インポートできるのは GitHub のURL(https://github.com/… または https://raw.githubusercontent.com/…)のみです"));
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
        return Err(tr!(
            "지원하지 않는 GitHub 주소입니다",
            "This GitHub URL isn't supported",
            "この GitHub のURLには対応していません"
        ));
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
    let mut res = client.get(&source).send().await.map_err(|e| {
        bad(tr!(
            "가져오기 실패: {e}",
            "Import failed: {e}",
            "インポートに失敗しました: {e}"
        ))
    })?;
    if !res.status().is_success() {
        let status = res.status();
        return Err(bad(tr!(
            "가져오기 실패: HTTP {status} ({source})",
            "Import failed: HTTP {status} ({source})",
            "インポートに失敗しました: HTTP {status} ({source})"
        )));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| bad(e.to_string()))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_FETCH {
            return Err(bad(tr!(
                "파일이 너무 큽니다 (200KB 초과)",
                "File is too large (over 200KB)",
                "ファイルが大きすぎます(200KB超)"
            )));
        }
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        bad(tr!(
            "텍스트 파일이 아닙니다",
            "Not a text file",
            "テキストファイルではありません"
        ))
    })?;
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

/// A search result: a skill by name or a whole repository (look inside with `repo_files`), or a
/// SKILL.md file (`path`, `url` to import).
#[derive(Serialize, Debug, Default, PartialEq)]
struct Hit {
    repo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    skill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    installs: Option<u64>,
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
    /// The skill looked for: the likeliest files come first.
    #[serde(default)]
    skill: String,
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
    get_json(&format!("https://api.github.com{path}"), query, token()).await
}

async fn get_json(
    url: &str,
    query: &[(&str, &str)],
    token: Option<String>,
) -> Result<Value, ApiError> {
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
        .get(format!("{url}?{}", query.join("&")))
        .header("Accept", "application/vnd.github+json");
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let mut res = req.send().await.map_err(|e| {
        bad(tr!(
            "GitHub 연결 실패: {e}",
            "Couldn't connect to GitHub: {e}",
            "GitHub に接続できませんでした: {e}"
        ))
    })?;
    match res.status().as_u16() {
        200 => {}
        403 | 429 => {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                &tr!("GitHub 요청 한도에 걸렸습니다. 잠시 뒤에 다시 하거나, 서버에 CORVIA_GITHUB_TOKEN을 설정하세요", "Hit the GitHub rate limit. Try again later, or set CORVIA_GITHUB_TOKEN on the server", "GitHub のリクエスト上限に達しました。しばらくしてからもう一度試すか、サーバーに CORVIA_GITHUB_TOKEN を設定してください"),
            ))
        }
        404 => return Err(ApiError::new(StatusCode::NOT_FOUND, &tr!("GitHub에서 찾을 수 없습니다", "Not found on GitHub", "GitHub で見つかりません"))),
        s => return Err(bad(tr!("GitHub 응답 HTTP {s}", "GitHub responded HTTP {s}", "GitHub の応答 HTTP {s}"))),
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| bad(e.to_string()))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > 5_000_000 {
            return Err(bad(tr!(
                "GitHub 응답이 너무 큽니다",
                "GitHub response is too large",
                "GitHub の応答が大きすぎます"
            )));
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

/// Search the public skills.sh directory. If it fails or finds nothing, search GitHub: SKILL.md
/// files when the server has a token (code search needs one), otherwise repositories.
async fn search(_m: Member, Query(q): Query<SearchQ>) -> Result<Json<Value>, ApiError> {
    let q = q.q.trim();
    if q.is_empty() || q.chars().count() > 100 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            &tr!(
                "검색어는 1~100자",
                "Search must be 1–100 characters",
                "検索語は1〜100文字にしてください"
            ),
        ));
    }
    // never with the GitHub token: this is another host
    let found = get_json(
        "https://skills.sh/api/search",
        &[("q", q), ("limit", "20")],
        None,
    )
    .await;
    let hits = found.map(|v| directory_hits(&v)).unwrap_or_default();
    if !hits.is_empty() {
        return Ok(Json(serde_json::json!({ "files": false, "hits": hits })));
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
            &tr!(
                "저장소는 owner/name 형식",
                "Repository must be in owner/name form",
                "リポジトリは owner/name の形式にしてください"
            ),
        ));
    }
    // the server's token may see private repositories; members only get public ones
    // (without a token there is nothing to check, and each request counts towards a low limit)
    if token().is_some()
        && github(&format!("/repos/{}", q.repo), &[]).await?["private"] != Value::Bool(false)
    {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            &tr!(
                "GitHub에서 찾을 수 없습니다",
                "Not found on GitHub",
                "GitHub で見つかりません"
            ),
        ));
    }
    let v = github(
        &format!("/repos/{}/git/trees/HEAD", q.repo),
        &[("recursive", "1")],
    )
    .await?;
    Ok(Json(tree_hits(&q.repo, &q.skill, &v)))
}

fn directory_hits(v: &Value) -> Vec<Hit> {
    let items = v["skills"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    items
        .iter()
        .filter(|i| i["isDuplicate"] != Value::Bool(true))
        .filter_map(|i| {
            Some(Hit {
                // some entries live on other sites; only GitHub can be imported
                repo: i["source"].as_str().filter(|r| repo_ok(r))?.into(),
                skill: Some(i["skillId"].as_str()?.into()),
                installs: i["installs"].as_u64(),
                ..Hit::default()
            })
        })
        .collect()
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
                ..Hit::default()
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
                description: i["description"].as_str().map(Into::into),
                stars: i["stargazers_count"].as_u64(),
                ..Hit::default()
            })
        })
        .collect()
}

fn tree_hits(repo: &str, skill: &str, v: &Value) -> Vec<Hit> {
    let items = v["tree"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut paths: Vec<&str> = items
        .iter()
        .filter_map(|i| i["path"].as_str())
        .filter(|p| *p == "SKILL.md" || p.ends_with("/SKILL.md"))
        .collect();
    // the folder is usually the skill's name, or the name without a prefix
    // (vercel-react-best-practices is in react-best-practices/)
    paths.sort_by_key(|p| match p.rsplit('/').nth(1) {
        Some(dir) if dir == skill => 0,
        Some(dir) if skill.ends_with(&format!("-{dir}")) => 1,
        _ => 2,
    });
    paths
        .into_iter()
        .filter_map(|p| {
            let url = format!("https://github.com/{repo}/blob/HEAD/{p}");
            raw_url(&url).ok()?;
            Some(Hit {
                repo: repo.into(),
                path: Some(p.into()),
                url: Some(url),
                ..Hit::default()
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
    use super::{code_hits, directory_hits, raw_url, repo_hits, repo_ok, tree_hits};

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
        let files: Vec<_> = tree_hits("acme/skills", "", &tree)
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
        let first = &tree_hits("acme/skills", "acme-b", &tree)[0];
        assert_eq!(first.path.as_deref(), Some("a/b/SKILL.md"));
        let dir = serde_json::json!({"skills": [
            {"source": "acme/skills", "skillId": "tdd", "installs": 5},
            {"source": "copy/skills", "skillId": "tdd", "isDuplicate": true},
            {"source": "example.com", "skillId": "x"}
        ]});
        let dir = directory_hits(&dir);
        assert_eq!(dir.len(), 1);
        assert_eq!(dir[0].skill.as_deref(), Some("tdd"));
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
