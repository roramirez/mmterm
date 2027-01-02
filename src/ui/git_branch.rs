//! The branch checked out in a directory, read straight from the repository's
//! `HEAD` file: no subprocess, and only a few small reads per lookup.

use std::io::Read;
use std::path::{Path, PathBuf};

/// Characters of the commit hash shown for a detached `HEAD`.
const SHORT_HASH_LEN: usize = 7;

/// Upper bound on the bytes read from `HEAD` or a `.git` file.
const MAX_READ: u64 = 4096;

fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_READ)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// What a `HEAD` file says is checked out: the branch name for
/// `ref: refs/heads/<name>`, the ref without `refs/` for any other symbolic
/// ref, or the first [`SHORT_HASH_LEN`] characters of a detached commit hash.
pub fn parse_head(content: &str) -> Option<String> {
    let line = content.lines().next()?.trim();
    if let Some(target) = line.strip_prefix("ref:") {
        let target = target.trim();
        let name = target
            .strip_prefix("refs/heads/")
            .or_else(|| target.strip_prefix("refs/"))
            .unwrap_or(target);
        return (!name.is_empty()).then(|| name.to_string());
    }
    let is_hash = line.len() >= SHORT_HASH_LEN && line.bytes().all(|b| b.is_ascii_hexdigit());
    is_hash.then(|| line[..SHORT_HASH_LEN].to_string())
}

/// The directory a `.git` *file* points to (`gitdir: <path>`, as written in
/// linked worktrees and submodules); a relative path is relative to `base`,
/// the directory holding the file.
pub fn parse_gitdir_file(content: &str, base: &Path) -> Option<PathBuf> {
    let target = content.lines().next()?.strip_prefix("gitdir:")?.trim();
    (!target.is_empty()).then(|| base.join(target))
}

/// The git directory of the repository `start` is in: walks up from `start`
/// to the first directory that has a `.git` directory or `.git` file.
pub fn find_git_dir(start: &Path) -> Option<PathBuf> {
    start.ancestors().find_map(|dir| {
        let dot_git = dir.join(".git");
        let meta = std::fs::metadata(&dot_git).ok()?;
        if meta.is_dir() {
            Some(dot_git)
        } else {
            parse_gitdir_file(&read_small(&dot_git)?, dir)
        }
    })
}

/// The branch (or short hash when detached) checked out in the repository
/// that contains `dir`; `None` outside a repository.
pub fn branch_of(dir: &Path) -> Option<String> {
    parse_head(&read_small(&find_git_dir(dir)?.join("HEAD"))?)
}

#[cfg(test)]
#[path = "git_branch_test.rs"]
mod tests;
