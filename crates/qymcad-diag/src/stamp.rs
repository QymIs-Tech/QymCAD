//! Which build this is: the version, the commit, its date, whether the tree was clean, and the release tag.
//!
//! The manifest version is the same for every build between two releases, so it alone says nothing about which
//! release a person runs; the tag is the only name a release has, and the commit is what tells two builds of one week
//! apart.

use serde::{Deserialize, Serialize};

/// Whether the tree the binary was built from carried uncommitted edits. Such a binary corresponds to no commit, and
/// a report from it must not be chased against the tree of its hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tree {
    /// Built from a commit as it is.
    Committed,
    /// Built over uncommitted edits.
    Modified,
}

/// The commit a binary was built at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitStamp {
    /// The short hash (9 hex digits).
    pub hash: String,
    /// The commit date, `YYYY-MM-DD`; the commit's and not the build's, so one commit gives one line.
    pub date: Option<String>,
}

/// The facts a build is stamped with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildStamp {
    /// The manifest version.
    pub version: String,
    /// The commit, or none for a build without git.
    pub commit: Option<CommitStamp>,
    /// The release tag (`v0.2.0-dev.20260920`), or none for every build that is not a release.
    pub release: Option<String>,
    /// Whether the tree was clean.
    pub tree: Tree,
}

impl BuildStamp {
    /// The stamp of this binary, as the build script left it.
    #[must_use]
    pub fn of_this_build() -> BuildStamp {
        BuildStamp {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: option_env!("QYMCAD_GIT_HASH").map(|hash| CommitStamp {
                hash: hash.to_owned(),
                date: option_env!("QYMCAD_COMMIT_DATE").map(str::to_owned),
            }),
            release: option_env!("QYMCAD_RELEASE").map(str::to_owned),
            tree: if option_env!("QYMCAD_GIT_DIRTY").is_some() { Tree::Modified } else { Tree::Committed },
        }
    }

    /// What the build calls itself in one word: the release tag when there is one, the manifest version otherwise.
    #[must_use]
    pub fn head(&self) -> &str {
        self.release.as_deref().unwrap_or(&self.version)
    }

    /// The line a person copies: `v0.2.0-dev.20260920 (a8f629971, 2026-09-20)`, or the head alone without git. The
    /// mark of uncommitted edits is words for the person; the UI adds `about-build-modified` when [`Self::tree`] says
    /// so.
    #[must_use]
    pub fn line(&self) -> String {
        match &self.commit {
            Some(CommitStamp { hash, date: Some(date) }) => format!("{} ({hash}, {date})", self.head()),
            Some(CommitStamp { hash, date: None }) => format!("{} ({hash})", self.head()),
            None => self.head().to_owned(),
        }
    }

    /// Whether the tree was clean.
    #[must_use]
    pub fn tree(&self) -> Tree {
        self.tree
    }

    /// The first line of a report, in English whatever the window speaks: it is read by whoever picks the report up.
    #[must_use]
    pub fn report_head(&self) -> String {
        let commit = if self.commit.is_some() { self.line() } else { format!("{} (built without git)", self.head()) };
        match self.tree {
            Tree::Committed => format!("QymCAD {commit}"),
            Tree::Modified => format!("QymCAD {commit} MODIFIED"),
        }
    }
}
