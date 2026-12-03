//! Each project run works in its own git worktree on branch `corvia/<id>`,
//! so agents never touch the user's checkout. Approval merges that branch.
use crate::exec;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const GIT_TIMEOUT: Duration = Duration::from_secs(120);
/// Commits made by Corvia carry this identity, not the user's.
const IDENTITY: [&str; 4] = [
    "-c",
    "user.name=Corvia",
    "-c",
    "user.email=corvia@localhost",
];
/// On every git call: no hooks, no fsmonitor, so config an agent (or anyone) wrote can't run code.
const SAFE: [&str; 4] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
];
const MAX_DIFF: usize = 300_000;

async fn run_git(prefix: Vec<String>, args: &[&str], cwd: Option<&Path>) -> Result<String, String> {
    let mut all = prefix;
    all.extend(SAFE.iter().chain(args).map(|s| s.to_string()));
    exec::run("git", &all, GIT_TIMEOUT, cwd).await
}

/// git in the user's repo.
async fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    run_git(vec!["-C".into(), repo.display().to_string()], args, None).await
}

/// git in a worktree *after agents ran in it*: uses the admin dir and work tree the runner
/// recorded beforehand and ignores the worktree's own `.git` file, which agents could rewrite.
async fn wt_git(wt: &Worktree, args: &[&str]) -> Result<String, String> {
    let prefix = vec![
        format!("--git-dir={}", wt.git_dir.display()),
        format!("--work-tree={}", wt.dir.display()),
    ];
    run_git(prefix, args, Some(&wt.dir)).await
}

pub struct Worktree {
    pub dir: PathBuf,
    /// `<repo>/.git/worktrees/<run id>`, resolved before agents touch anything.
    git_dir: PathBuf,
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

/// Run ids come from the server and become a path and a branch name: accept only a UUID.
pub fn valid_run_id(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// The branch of a run is derived here, never taken from a message.
pub fn branch_name(run_id: &str) -> String {
    format!("corvia/{}", &run_id[..8])
}

/// A branch name we are told about (the base) must be a plain, valid branch name.
async fn check_branch(repo: &Path, name: &str) -> Result<(), String> {
    if name.starts_with('-')
        || git(repo, &["check-ref-format", "--branch", name])
            .await
            .is_err()
    {
        return Err(tr!(
            "잘못된 브랜치 이름: {name}",
            "Invalid branch name: {name}",
            "無効なブランチ名: {name}"
        ));
    }
    Ok(())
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
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/corvia/worktrees")
}

/// New worktree on `corvia/<id>` from the repo's current branch.
pub async fn prepare(repo: &Path, run_id: &str) -> Result<Worktree, String> {
    if !valid_run_id(run_id) {
        return Err(format!("invalid run id: {run_id}"));
    }
    let base_branch = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    if base_branch == "HEAD" {
        return Err(tr!(
            "저장소가 detached HEAD 상태입니다. 브랜치를 체크아웃하세요",
            "The repository is on a detached HEAD. Check out a branch",
            "リポジトリが detached HEAD 状態です。ブランチをチェックアウトしてください"
        ));
    }
    let base_commit = git(repo, &["rev-parse", "HEAD"]).await?;
    let common = git(
        repo,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .await?;
    let dir = worktrees_root().join(run_id);
    let branch = branch_name(run_id);
    // locked with this process's id: `sweep` in another runner process leaves it alone while we live
    git(
        repo,
        &[
            "worktree",
            "add",
            "--lock",
            "--reason",
            &lock_reason(),
            "-b",
            &branch,
            &dir.display().to_string(),
            &base_commit,
        ],
    )
    .await?;
    let git_dir = PathBuf::from(common).join("worktrees").join(run_id);
    let wt = Worktree {
        dir,
        git_dir,
        branch,
        base_branch,
        base_commit,
    };
    if !wt.git_dir.is_dir() {
        abandon(repo, &wt).await;
        return Err(format!(
            "worktree admin dir not found: {}",
            wt.git_dir.display()
        ));
    }
    Ok(wt)
}

/// Commits everything the agents changed and removes the worktree.
/// Returns None (and deletes the branch) when nothing changed.
pub async fn finish(repo: &Path, wt: &Worktree, message: &str) -> Result<Option<Changes>, String> {
    wt_git(wt, &["add", "-A"]).await?;
    let changed = !wt_git(wt, &["status", "--porcelain"]).await?.is_empty();
    if changed {
        let mut args = IDENTITY.to_vec();
        args.extend(["commit", "--no-verify", "-q", "-m", message]);
        wt_git(wt, &args).await?;
    }
    remove(repo, wt).await;
    if !changed {
        git(repo, &["branch", "-D", &wt.branch]).await?;
        return Ok(None);
    }
    let range = format!("{}..refs/heads/{}", wt.base_commit, wt.branch);
    let stat = git(repo, &["diff", "--stat", &range]).await?;
    let mut diff = git(repo, &["diff", &range]).await?;
    if diff.len() > MAX_DIFF {
        let cut = (0..=MAX_DIFF)
            .rev()
            .find(|&i| diff.is_char_boundary(i))
            .unwrap();
        diff.truncate(cut);
        diff.push_str(&tr!(
            "\n… (diff가 너무 커서 잘림 — 브랜치에서 전체 확인)",
            "\n… (diff cut, too large — see the branch for all of it)",
            "\n… (diff が大きすぎるため省略 — 全体はブランチで確認)"
        ));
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

fn lock_reason() -> String {
    format!("corvia-runner {}", std::process::id())
}

/// Removes worktrees of runs that were cut off (the connection dropped or the runner stopped
/// mid-run), with their branches, in each registered repo. Call when this runner runs nothing.
/// A worktree locked by another live runner process is left alone. Returns how many went.
// ponytail: folders of repos no longer registered stay; nothing points at them but their name.
pub async fn sweep<'a>(repos: impl IntoIterator<Item = &'a PathBuf>) -> usize {
    sweep_in(&worktrees_root(), repos).await
}

async fn sweep_in<'a>(root: &Path, repos: impl IntoIterator<Item = &'a PathBuf>) -> usize {
    let root = root.canonicalize().unwrap_or(root.to_path_buf()); // git prints real paths
    let me = std::process::id().to_string();
    let mut n = 0;
    for repo in repos {
        let Ok(list) = git(repo, &["worktree", "list", "--porcelain"]).await else {
            continue;
        };
        for block in list.split("\n\n") {
            let field = |k: &str| block.lines().find_map(|l| l.strip_prefix(k));
            let Some(dir) = field("worktree ").map(PathBuf::from) else {
                continue;
            };
            let Some(id) = dir.strip_prefix(&root).ok().and_then(|p| p.to_str()) else {
                continue; // not one of ours
            };
            if !valid_run_id(id) {
                continue;
            }
            let owner = field("locked corvia-runner ").map(str::trim);
            if let Some(pid) = owner.filter(|p| *p != me && p.chars().all(|c| c.is_ascii_digit())) {
                let alive = exec::run("ps", &["-p".into(), pid.into()], GIT_TIMEOUT, None).await;
                if alive.is_ok() {
                    continue; // another runner is using it
                }
            }
            let wt = Worktree {
                dir: dir.clone(),
                git_dir: PathBuf::new(),
                branch: branch_name(id),
                base_branch: String::new(),
                base_commit: String::new(),
            };
            abandon(repo, &wt).await;
            n += 1;
        }
    }
    n
}

/// Removes the worktree. Falls back to deleting the folder (a path the runner chose) and
/// pruning, because `git worktree remove` refuses when an agent rewrote the `.git` file.
async fn remove(repo: &Path, wt: &Worktree) {
    if git(
        repo,
        &[
            "worktree",
            "remove",
            "--force",
            "--force", // twice: also when locked
            &wt.dir.display().to_string(),
        ],
    )
    .await
    .is_err()
    {
        let _ = std::fs::remove_dir_all(&wt.dir);
        // prune skips locked entries, so unlock first
        if let Some(name) = wt.dir.file_name().and_then(|n| n.to_str()) {
            let admin = git(
                repo,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )
            .await;
            if let Ok(common) = admin {
                let _ = std::fs::remove_file(
                    PathBuf::from(common)
                        .join("worktrees")
                        .join(name)
                        .join("locked"),
                );
            }
        }
        let _ = git(repo, &["worktree", "prune"]).await;
    }
}

/// Merges the run's branch into `base_branch` in the user's checkout, only if it is on that
/// branch with no uncommitted changes. Deletes the branch afterwards.
pub async fn merge(repo: &Path, run_id: &str, base_branch: &str) -> Result<String, String> {
    if !valid_run_id(run_id) {
        return Err(format!("invalid run id: {run_id}"));
    }
    check_branch(repo, base_branch).await?;
    let branch = branch_name(run_id);
    let current = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    if current != base_branch {
        return Err(tr!(
            "저장소가 `{current}` 브랜치에 있습니다. `{base_branch}`로 바꾼 뒤 다시 반영하세요",
            "The repository is on `{current}`. Switch to `{base_branch}` and merge again",
            "リポジトリは `{current}` ブランチにあります。`{base_branch}` に切り替えてからもう一度反映してください"
        ));
    }
    if !git(repo, &["status", "--porcelain", "--untracked-files=no"])
        .await?
        .is_empty()
    {
        return Err(tr!(
            "저장소에 커밋하지 않은 변경이 있어 반영할 수 없습니다",
            "The repository has uncommitted changes, so it can't be merged",
            "リポジトリにコミットしていない変更があるため反映できません"
        ));
    }
    let mut args = IDENTITY.to_vec();
    let rev = format!("refs/heads/{branch}");
    args.extend(["merge", "--no-ff", "--no-edit", &rev]);
    if let Err(e) = git(repo, &args).await {
        let _ = git(repo, &["merge", "--abort"]).await;
        return Err(tr!(
            "merge 실패 (충돌 가능성): {e}",
            "Merge failed (likely a conflict): {e}",
            "merge に失敗しました（競合の可能性）: {e}"
        ));
    }
    git(repo, &["branch", "-D", &branch]).await?;
    Ok(tr!(
        "`{branch}`를 `{base_branch}`에 반영했습니다",
        "Merged `{branch}` into `{base_branch}`",
        "`{branch}` を `{base_branch}` に反映しました"
    ))
}

/// `gh pr create` args. Title and body are user text, so every value is attached (`--x=v`).
pub fn pr_args(branch: &str, base: &str, title: &str, body: &str) -> Vec<String> {
    ["pr", "create"]
        .into_iter()
        .map(String::from)
        .chain([
            format!("--head={branch}"),
            format!("--base={base}"),
            format!("--title={title}"),
            format!("--body={body}"),
        ])
        .collect()
}

/// Pushes the run's branch (only that ref) to `origin`. Returns the branch name.
pub async fn push_branch(repo: &Path, run_id: &str, base_branch: &str) -> Result<String, String> {
    if !valid_run_id(run_id) {
        return Err(format!("invalid run id: {run_id}"));
    }
    check_branch(repo, base_branch).await?;
    let branch = branch_name(run_id);
    let local = format!("refs/heads/{branch}");
    git(repo, &["rev-parse", "--verify", "--quiet", &local])
        .await
        .map_err(|_| {
            tr!(
                "`{branch}` 브랜치가 없습니다 (이미 반영했거나 버렸나요?)",
                "There is no `{branch}` branch (already merged or discarded?)",
                "`{branch}` ブランチがありません（すでに反映または破棄しましたか？）"
            )
        })?;
    git(repo, &["remote", "get-url", "origin"])
        .await
        .map_err(|_| {
            tr!(
                "origin 원격 저장소가 없습니다",
                "There is no origin remote",
                "origin リモートがありません"
            )
        })?;
    git(repo, &["push", "origin", &format!("{local}:{local}")])
        .await
        .map_err(|e| {
            tr!(
                "push 실패: {e}",
                "Push failed: {e}",
                "push に失敗しました: {e}"
            )
        })?;
    Ok(branch)
}

/// Pushes the run's branch and opens a PR into `base_branch` with `gh`. Returns the PR URL.
pub async fn open_pr(
    repo: &Path,
    run_id: &str,
    base_branch: &str,
    title: &str,
    body: &str,
) -> Result<String, String> {
    let branch = push_branch(repo, run_id, base_branch).await?;
    let out = exec::run(
        "gh",
        &pr_args(&branch, base_branch, title, body),
        GIT_TIMEOUT,
        Some(repo),
    )
    .await
    .map_err(|e| {
        tr!(
            "gh pr create 실패: {e}",
            "gh pr create failed: {e}",
            "gh pr create に失敗しました: {e}"
        )
    })?;
    out.lines()
        .rev()
        .find(|l| l.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| {
            tr!(
                "PR 주소를 찾지 못했습니다: {out}",
                "Couldn't find the PR address: {out}",
                "PR のアドレスが見つかりません: {out}"
            )
        })
}

pub async fn discard(repo: &Path, run_id: &str) -> Result<String, String> {
    if !valid_run_id(run_id) {
        return Err(format!("invalid run id: {run_id}"));
    }
    let branch = branch_name(run_id);
    git(repo, &["branch", "-D", &branch]).await?;
    Ok(tr!(
        "`{branch}`를 삭제했습니다",
        "Deleted `{branch}`",
        "`{branch}` を削除しました"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn sh(dir: &Path, script: &str) {
        exec::run("sh", &["-c".into(), script.into()], GIT_TIMEOUT, Some(dir))
            .await
            .unwrap();
    }

    fn rid(n: u32) -> String {
        format!(
            "{n:08x}-{:04x}-4000-8000-000000000000",
            std::process::id() as u16
        )
    }

    #[test]
    fn run_ids() {
        assert!(valid_run_id(&rid(1)));
        assert!(!valid_run_id("../../etc/passwd-aaaa-aaaa-aaaa-aaaaaaaa"));
        assert!(!valid_run_id("11111111-aaaa"));
    }

    #[tokio::test]
    async fn worktree_review_merge_and_discard() {
        let repo = std::env::temp_dir().join(format!("corvia-git-{}", std::process::id()));
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, "git init -q -b main && echo a > a.txt && git add . && git -c user.name=t -c user.email=t@t commit -qm init").await;
        let repo = repo_root(&repo).await.unwrap();
        assert!(repo_root(&std::env::temp_dir()).await.is_err());
        assert!(prepare(&repo, "../escape").await.is_err());

        // agents edit inside the worktree; the user's checkout is untouched
        let (r1, r2, r3) = (rid(1), rid(2), rid(3));
        let wt = prepare(&repo, &r1).await.unwrap();
        assert!(!wt.dir.starts_with(&repo));
        assert_eq!(
            (wt.branch.clone(), wt.base_branch.as_str()),
            (branch_name(&r1), "main")
        );
        std::fs::write(wt.dir.join("b.txt"), "hello\n").unwrap();
        // an agent rewriting the worktree's .git pointer and planting a hook changes nothing
        std::fs::write(wt.dir.join(".git"), "gitdir: /nonexistent\n").unwrap();
        let hooks = repo.join(".git/hooks");
        std::fs::write(hooks.join("post-commit"), "#!/bin/sh\ntouch \"$0.ran\"\n").unwrap();
        sh(&hooks, "chmod +x post-commit").await;
        assert!(!repo.join("b.txt").exists());
        let ch = finish(&repo, &wt, "corvia: add b").await.unwrap().unwrap();
        assert!(ch.diff.contains("+hello") && ch.stat.contains("b.txt"));
        assert!(!hooks.join("post-commit.ran").exists());
        assert!(!wt.dir.exists());

        // merge refuses a bad base branch and a dirty checkout, then works
        assert!(merge(&repo, &r1, "--orphan")
            .await
            .unwrap_err()
            .contains("잘못된"));
        std::fs::write(repo.join("a.txt"), "dirty\n").unwrap();
        assert!(merge(&repo, &r1, "main")
            .await
            .unwrap_err()
            .contains("커밋하지 않은"));
        sh(&repo, "git checkout -q a.txt").await;
        merge(&repo, &r1, "main").await.unwrap();
        assert_eq!(
            std::fs::read_to_string(repo.join("b.txt")).unwrap(),
            "hello\n"
        );

        // nothing changed → no branch left; discard deletes a branch
        let wt = prepare(&repo, &r2).await.unwrap();
        assert_eq!(finish(&repo, &wt, "noop").await.unwrap(), None);
        let wt = prepare(&repo, &r3).await.unwrap();
        std::fs::write(wt.dir.join("c.txt"), "x").unwrap();
        finish(&repo, &wt, "c").await.unwrap().unwrap();
        discard(&repo, &r3).await.unwrap();
        assert!(git(&repo, &["branch", "--list", "corvia/*"])
            .await
            .unwrap()
            .is_empty());
        assert!(!repo.join("c.txt").exists());

        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[tokio::test]
    async fn sweep_removes_cut_off_runs_only() {
        let base = std::env::temp_dir().join(format!("corvia-sweep-{}", std::process::id()));
        let (repo, root) = (base.join("repo"), base.join("worktrees"));
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        sh(&repo, "git init -q -b main && echo a > a.txt && git add . && git -c user.name=t -c user.email=t@t commit -qm init").await;
        let repo = repo_root(&repo).await.unwrap();
        let mut sleeper = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        // a run cut off in a dead process, one going on in a live runner, and a worktree that isn't ours
        let (dead, live) = (rid(20), rid(21));
        for (id, pid) in [(&dead, 999_999), (&live, sleeper.id())] {
            let dir = root.join(id).display().to_string();
            let reason = format!("corvia-runner {pid}");
            git(
                &repo,
                &[
                    "worktree",
                    "add",
                    "--lock",
                    "--reason",
                    &reason,
                    "-b",
                    &branch_name(id),
                    &dir,
                    "HEAD",
                ],
            )
            .await
            .unwrap();
        }
        let other = base.join("mine").display().to_string();
        git(&repo, &["worktree", "add", "-b", "mine", &other, "HEAD"])
            .await
            .unwrap();

        assert_eq!(sweep_in(&root, [&repo]).await, 1);
        assert!(
            !root.join(&dead).exists() && root.join(&live).exists() && base.join("mine").exists()
        );
        let branches = git(&repo, &["branch", "--list", "corvia/*"]).await.unwrap();
        assert!(!branches.contains(&branch_name(&dead)) && branches.contains(&branch_name(&live)));

        sleeper.kill().unwrap();
        sleeper.wait().unwrap();
        assert_eq!(sweep_in(&root, [&repo]).await, 1); // that runner is gone now
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn pr_args_keep_user_text_as_values() {
        let args = pr_args("corvia/12345678", "main", "--web", "-x body");
        assert_eq!(
            args,
            [
                "pr",
                "create",
                "--head=corvia/12345678",
                "--base=main",
                "--title=--web",
                "--body=-x body"
            ]
        );
    }

    #[tokio::test]
    async fn push_only_the_run_branch() {
        let root = std::env::temp_dir().join(format!("corvia-push-{}", std::process::id()));
        let (repo, remote) = (root.join("repo"), root.join("remote.git"));
        std::fs::create_dir_all(&repo).unwrap();
        sh(&root, "git init -q --bare remote.git").await;
        sh(&repo, "git init -q -b main && echo a > a.txt && git add . && git -c user.name=t -c user.email=t@t commit -qm init").await;
        let id = rid(9);
        assert!(push_branch(&repo, &id, "main")
            .await
            .unwrap_err()
            .contains("브랜치가 없습니다"));

        let wt = prepare(&repo, &id).await.unwrap();
        std::fs::write(wt.dir.join("b.txt"), "b").unwrap();
        finish(&repo, &wt, "b").await.unwrap().unwrap();
        assert!(push_branch(&repo, &id, "main")
            .await
            .unwrap_err()
            .contains("origin"));

        sh(
            &repo,
            &format!("git remote add origin {}", remote.display()),
        )
        .await;
        assert_eq!(
            push_branch(&repo, &id, "main").await.unwrap(),
            branch_name(&id)
        );
        let pushed = git(&remote, &["branch", "--list"]).await.unwrap();
        assert_eq!(pushed.trim(), branch_name(&id)); // main was not pushed
        assert!(push_branch(&repo, &id, "-f").await.is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
