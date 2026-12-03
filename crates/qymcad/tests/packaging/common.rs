//! What every check of the packaging reads the tree by: its root, a file of it, and the files git tracks in it. One
//! place, so the checks cannot each find the tree their own way.

use std::path::PathBuf;

/// The root of the tree: two folders above this crate.
pub(crate) fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text of the file at `rel` from the root; a check stops with the path when it cannot be read.
pub(crate) fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel} must be readable: {e}"))
}

/// IS THIS A CHECKOUT OF THE TREE, or a copy of its sources without git (an archive of a release).
///
/// A copy without git has no list of tracked files: a check that asks git what travels with the sources has nothing
/// to measure there, and saying nothing is the honest answer.
pub(crate) fn in_a_checkout() -> bool {
    root().join(".git").exists()
}

/// How `git` ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GitExit {
    /// It did what it was asked.
    Succeeded,
    /// It refused or failed.
    Failed,
}

/// What `git` answered: how it ended and what it printed.
pub(crate) struct GitAnswer {
    pub(crate) exit: GitExit,
    pub(crate) out: String,
}

/// `git` run with `args` at the root of the tree.
pub(crate) fn git(args: &[&str]) -> GitAnswer {
    let out = std::process::Command::new("git").args(args).current_dir(root()).output().expect("git runs");
    let exit = if out.status.success() { GitExit::Succeeded } else { GitExit::Failed };
    GitAnswer { exit, out: String::from_utf8_lossy(&out.stdout).into_owned() }
}

/// Every file git tracks, by its path from the root.
pub(crate) fn tracked() -> Vec<String> {
    git(&["ls-files"]).out.lines().map(str::to_string).collect()
}
