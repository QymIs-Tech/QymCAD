//! Stamps the build: the commit, its date, whether the tree carried uncommitted edits, and the release tag.
//!
//! A report arrives as a screenshot and a sentence, and the first question is what the binary was built from. With a
//! build a day the manifest version answers nothing; the commit does. The values reach the crate through
//! `option_env!`, so a build without git (an unpacked source archive) still compiles and says less.

use std::process::Command;

/// The output of a git command, trimmed, or none when git is absent, fails or prints nothing.
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn main() {
    // The stamp depends on the commit: HEAD changes on a checkout as well as on a commit. Asked of git rather than
    // written as a path, because a worktree keeps HEAD outside the `.git` file of its folder; a missing path would make
    // cargo rebuild the crate on every run.
    if let Some(head) = git(&["rev-parse", "--path-format=absolute", "--git-path", "HEAD"]) {
        println!("cargo:rerun-if-changed={head}");
    }
    // the support folder is baked in by `include_dir!`, which does not tell cargo what it read
    println!("cargo:rerun-if-changed=../../assets/support");
    if let Some(hash) = git(&["rev-parse", "--short=9", "HEAD"]) {
        println!("cargo:rustc-env=QYMCAD_GIT_HASH={hash}");
    }
    // the date of the commit, not of the build: two people building one commit on different days get one line
    if let Some(date) = git(&["log", "-1", "--date=format:%Y-%m-%d", "--format=%cd"]) {
        println!("cargo:rustc-env=QYMCAD_COMMIT_DATE={date}");
    }
    // a binary built over uncommitted edits corresponds to no commit; `--porcelain` prints nothing on a clean tree
    if git(&["status", "--porcelain", "--untracked-files=no"]).is_some() {
        println!("cargo:rustc-env=QYMCAD_GIT_DIRTY=1");
    }
    // The release tag, set by the release run at the step that compiles the program. Without
    // `rerun-if-env-changed` a tagged build in a warm target folder would carry the previous tag, which looks right.
    println!("cargo:rerun-if-env-changed=QYMCAD_VERSION");
    if let Ok(tag) = std::env::var("QYMCAD_VERSION") {
        let tag = tag.trim();
        if !tag.is_empty() {
            println!("cargo:rustc-env=QYMCAD_RELEASE={tag}");
        }
    }
}
