use super::*;
use std::fs;

#[test]
fn parse_head_branch() {
    assert_eq!(parse_head("ref: refs/heads/main\n"), Some("main".into()));
}

#[test]
fn parse_head_branch_with_slashes() {
    assert_eq!(
        parse_head("ref: refs/heads/feat/status-bar\n"),
        Some("feat/status-bar".into())
    );
}

#[test]
fn parse_head_other_ref_drops_refs_prefix() {
    assert_eq!(
        parse_head("ref: refs/remotes/origin/main\n"),
        Some("remotes/origin/main".into())
    );
}

#[test]
fn parse_head_detached_is_short_hash() {
    assert_eq!(
        parse_head("0123456789abcdef0123456789abcdef01234567\n"),
        Some("0123456".into())
    );
}

#[test]
fn parse_head_rejects_garbage() {
    assert_eq!(parse_head(""), None);
    assert_eq!(parse_head("\n"), None);
    assert_eq!(parse_head("ref: \n"), None);
    assert_eq!(parse_head("not a hash at all\n"), None);
    assert_eq!(parse_head("abc\n"), None);
    assert_eq!(parse_head("ñandúñandú\n"), None);
}

#[test]
fn parse_gitdir_file_absolute_and_relative() {
    let base = Path::new("/work/tree");
    assert_eq!(
        parse_gitdir_file("gitdir: /repo/.git/worktrees/tree\n", base),
        Some(PathBuf::from("/repo/.git/worktrees/tree"))
    );
    assert_eq!(
        parse_gitdir_file("gitdir: ../repo/.git/modules/sub\n", base),
        Some(PathBuf::from("/work/tree/../repo/.git/modules/sub"))
    );
    assert_eq!(parse_gitdir_file("gitdir: \n", base), None);
    assert_eq!(parse_gitdir_file("something else\n", base), None);
}

#[test]
fn branch_of_repo_root_and_subdirectory() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path();
    fs::create_dir(repo.join(".git")).unwrap();
    fs::write(repo.join(".git/HEAD"), "ref: refs/heads/develop\n").unwrap();
    let deep = repo.join("src/ui");
    fs::create_dir_all(&deep).unwrap();

    assert_eq!(branch_of(repo), Some("develop".into()));
    assert_eq!(branch_of(&deep), Some("develop".into()));
}

#[test]
fn branch_of_detached_head() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join(".git")).unwrap();
    fs::write(
        tmp.path().join(".git/HEAD"),
        "fedcba9876543210fedcba9876543210fedcba98\n",
    )
    .unwrap();
    assert_eq!(branch_of(tmp.path()), Some("fedcba9".into()));
}

#[test]
fn branch_of_worktree_follows_git_file() {
    let tmp = tempfile::tempdir().unwrap();
    let gitdir = tmp.path().join("repo/.git/worktrees/wt");
    fs::create_dir_all(&gitdir).unwrap();
    fs::write(gitdir.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    // The main checkout is on another branch: the worktree must not report it.
    fs::write(tmp.path().join("repo/.git/HEAD"), "ref: refs/heads/main\n").unwrap();

    let wt = tmp.path().join("wt");
    fs::create_dir_all(wt.join("sub")).unwrap();
    fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();

    assert_eq!(branch_of(&wt), Some("topic".into()));
    assert_eq!(branch_of(&wt.join("sub")), Some("topic".into()));
}

#[test]
fn branch_of_relative_gitdir_file() {
    let tmp = tempfile::tempdir().unwrap();
    let gitdir = tmp.path().join(".git/modules/sub");
    fs::create_dir_all(&gitdir).unwrap();
    fs::write(gitdir.join("HEAD"), "ref: refs/heads/vendor\n").unwrap();
    fs::write(tmp.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join(".git"), "gitdir: ../.git/modules/sub\n").unwrap();

    assert_eq!(branch_of(&sub), Some("vendor".into()));
}

#[test]
fn branch_of_nested_repo_wins_over_outer() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join(".git")).unwrap();
    fs::write(tmp.path().join(".git/HEAD"), "ref: refs/heads/outer\n").unwrap();
    let inner = tmp.path().join("inner");
    fs::create_dir_all(inner.join(".git")).unwrap();
    fs::write(inner.join(".git/HEAD"), "ref: refs/heads/inner\n").unwrap();

    assert_eq!(branch_of(&inner), Some("inner".into()));
}

#[test]
fn branch_of_missing_head_or_directory_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    // `.git` without HEAD.
    let broken = tmp.path().join("broken");
    fs::create_dir_all(broken.join(".git")).unwrap();
    assert_eq!(branch_of(&broken), None);
    // A directory that does not exist, under one that is not a repository
    // (the walk stops at a `.git` file that points nowhere useful).
    let stop = tmp.path().join("stop");
    fs::create_dir(&stop).unwrap();
    fs::write(stop.join(".git"), "not a gitdir line\n").unwrap();
    assert_eq!(branch_of(&stop.join("missing/dir")), None);
}
