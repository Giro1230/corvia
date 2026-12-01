//! Each project run works in its own git worktree on branch `crew/<id>`,
//! so agents never touch the user's checkout. Approval merges that branch.
use crate::exec;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const GIT_TIMEOUT: Duration = Duration::from_secs(120);
/// Commits made by Crew carry this identity, not the user's.
const IDENTITY: [&str; 4] = ["-c", "user.name=Crew", "-c", "user.email=crew@localhost"];
const MAX_DIFF: usize = 300_000;

async fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let mut all = vec!["-C".to_string(), repo.display().to_string()];
    all.extend(args.iter().map(|s| s.to_string()));
    exec::run("git", &all, GIT_TIMEOUT, None).await
}

pub struct Worktree {
    pub dir: PathBuf,
    pub branch: String,
    pub base_branch: String,
    pub base_commit: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Changes {
    pub branch: String,
    pub base_branch: String,
    pub base_commit: String,
    pub stat: String,
    pub diff: String,
}

pub fn branch_name(run_id: &str) -> String {
    format!("crew/{}", run_id.chars().take(8).collect::<String>())
}

/// Checks `path` is the top of a git repo and returns its canonical path.
pub async fn repo_root(path: &Path) -> Result<PathBuf, String> {
    let top = git(path, &["rev-parse", "--show-toplevel"])
        .await
        .map_err(|_| format!("{}: not a git repository", path.display()))?;
    Ok(PathBuf::from(top))
}

/// Worktrees live outside the repo: CLIs (e.g. Claude Code) refuse to edit under `.git/`.
fn worktrees_root() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/crew/worktrees")
}

/// New worktree on `crew/<id>` from the repo's current branch.
pub async fn prepare(repo: &Path, run_id: &str) -> Result<Worktree, String> {
    let base_branch = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    if base_branch == "HEAD" {
        return Err("저장소가 detached HEAD 상태입니다. 브랜치를 체크아웃하세요".into());
    }
    let base_commit = git(repo, &["rev-parse", "HEAD"]).await?;
    let dir = worktrees_root().join(run_id);
    let branch = branch_name(run_id);
    git(
        repo,
        &[
            "worktree",
            "add",
            "-b",
            &branch,
            &dir.display().to_string(),
            &base_commit,
        ],
    )
    .await?;
    Ok(Worktree {
        dir,
        branch,
        base_branch,
        base_commit,
    })
}

/// Commits everything the agents changed and removes the worktree.
/// Returns None (and deletes the branch) when nothing changed.
pub async fn finish(repo: &Path, wt: &Worktree, message: &str) -> Result<Option<Changes>, String> {
    git(&wt.dir, &["add", "-A"]).await?;
    let changed = !git(&wt.dir, &["status", "--porcelain"]).await?.is_empty();
    if changed {
        let mut args = IDENTITY.to_vec();
        args.extend(["commit", "--no-verify", "-q", "-m", message]);
        git(&wt.dir, &args).await?;
    }
    remove(repo, wt).await;
    if !changed {
        git(repo, &["branch", "-D", &wt.branch]).await?;
        return Ok(None);
    }
    let range = format!("{}..{}", wt.base_commit, wt.branch);
    let stat = git(repo, &["diff", "--stat", &range]).await?;
    let mut diff = git(repo, &["diff", &range]).await?;
    if diff.len() > MAX_DIFF {
        let cut = (0..=MAX_DIFF)
            .rev()
            .find(|&i| diff.is_char_boundary(i))
            .unwrap();
        diff.truncate(cut);
        diff.push_str("\n… (diff가 너무 커서 잘림 — 브랜치에서 전체 확인)");
    }
    Ok(Some(Changes {
        branch: wt.branch.clone(),
        base_branch: wt.base_branch.clone(),
        base_commit: wt.base_commit.clone(),
        stat,
        diff,
    }))
}

/// Removes the worktree after a failed run, along with its branch.
pub async fn abandon(repo: &Path, wt: &Worktree) {
    remove(repo, wt).await;
    let _ = git(repo, &["branch", "-D", &wt.branch]).await;
}

async fn remove(repo: &Path, wt: &Worktree) {
    let _ = git(
        repo,
        &[
            "worktree",
            "remove",
            "--force",
            &wt.dir.display().to_string(),
        ],
    )
    .await;
}

/// Merges `branch` into `base_branch` in the user's checkout, only if it is on that
/// branch with no uncommitted changes. Deletes the branch afterwards.
pub async fn merge(repo: &Path, branch: &str, base_branch: &str) -> Result<String, String> {
    let current = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    if current != base_branch {
        return Err(format!(
            "저장소가 `{current}` 브랜치에 있습니다. `{base_branch}`로 바꾼 뒤 다시 반영하세요"
        ));
    }
    if !git(repo, &["status", "--porcelain", "--untracked-files=no"])
        .await?
        .is_empty()
    {
        return Err("저장소에 커밋하지 않은 변경이 있어 반영할 수 없습니다".into());
    }
    let mut args = IDENTITY.to_vec();
    args.extend(["merge", "--no-ff", "--no-edit", branch]);
    if let Err(e) = git(repo, &args).await {
        let _ = git(repo, &["merge", "--abort"]).await;
        return Err(format!("merge 실패 (충돌 가능성): {e}"));
    }
    git(repo, &["branch", "-D", branch]).await?;
    Ok(format!("`{branch}`를 `{base_branch}`에 반영했습니다"))
}

pub async fn discard(repo: &Path, branch: &str) -> Result<String, String> {
    git(repo, &["branch", "-D", branch]).await?;
    Ok(format!("`{branch}`를 삭제했습니다"))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn sh(dir: &Path, script: &str) {
        exec::run("sh", &["-c".into(), script.into()], GIT_TIMEOUT, Some(dir))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn worktree_review_merge_and_discard() {
        let id = std::process::id();
        let repo = std::env::temp_dir().join(format!("crew-git-{}", std::process::id()));
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, "git init -q -b main && echo a > a.txt && git add . && git -c user.name=t -c user.email=t@t commit -qm init").await;
        let repo = repo_root(&repo).await.unwrap();
        assert!(repo_root(&std::env::temp_dir()).await.is_err());

        // agents edit inside the worktree; the user's checkout is untouched
        let wt = prepare(&repo, &format!("11111111-{id}")).await.unwrap();
        assert!(!wt.dir.starts_with(&repo));
        assert_eq!(
            (wt.branch.as_str(), wt.base_branch.as_str()),
            ("crew/11111111", "main")
        );
        std::fs::write(wt.dir.join("b.txt"), "hello\n").unwrap();
        assert!(!repo.join("b.txt").exists());
        let ch = finish(&repo, &wt, "crew: add b").await.unwrap().unwrap();
        assert!(ch.diff.contains("+hello") && ch.stat.contains("b.txt"));
        assert!(!wt.dir.exists());

        // merge refuses a dirty checkout, then works
        std::fs::write(repo.join("a.txt"), "dirty\n").unwrap();
        assert!(merge(&repo, &ch.branch, "main")
            .await
            .unwrap_err()
            .contains("커밋하지 않은"));
        sh(&repo, "git checkout -q a.txt").await;
        merge(&repo, &ch.branch, "main").await.unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.join("b.txt")).unwrap(),
            "hello\n"
        );

        // nothing changed → no branch left; discard deletes a branch
        let wt = prepare(&repo, &format!("22222222-{id}")).await.unwrap();
        assert_eq!(finish(&repo, &wt, "noop").await.unwrap(), None);
        let wt = prepare(&repo, &format!("33333333-{id}")).await.unwrap();
        std::fs::write(wt.dir.join("c.txt"), "x").unwrap();
        let ch = finish(&repo, &wt, "c").await.unwrap().unwrap();
        discard(&repo, &ch.branch).await.unwrap();
        assert!(git(&repo, &["branch", "--list", "crew/*"])
            .await
            .unwrap()
            .is_empty());
        assert!(!repo.join("c.txt").exists());

        std::fs::remove_dir_all(&repo).unwrap();
    }
}
