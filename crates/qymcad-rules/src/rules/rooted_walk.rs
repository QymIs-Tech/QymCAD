//! No check walks only the `src` of its own crate: a walk rooted too narrowly does not fail, it finds fewer files, and
//! a guard that finds fewer files reports success. The rules walk the whole tree through `SourceTree::load`.

use std::path::Path;

use crate::{Allowed, Breach, Reads, Reason, Rule, SourceTree, allowed};

/// The checks that address their own crate by right.
const ROOTED_ALLOWED: [Allowed; 1] = [Allowed {
    path: "crates/qymcad-shell/tests/layout.rs",
    why: Reason(
        "the rule is that the shell itself names no workbench, so it reads the sources of the shell and no other",
    ),
}];

/// The two pieces of a line that roots a walk at its own crate; held apart so this file does not meet itself.
const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";
const JOIN_SRC: &str = ".join(\"src";

/// No check walks the `src` of its own crate: a walk rooted too narrowly does not fail, it finds fewer files, and a
/// guard finding fewer files reports success. The rules walk the whole tree through `SourceTree::load`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRootedWalk;

impl Rule for NoRootedWalk {
    fn name(&self) -> &'static str {
        "no walk rooted at its own crate"
    }

    fn reads(&self) -> Reads {
        Reads::Text
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for entry in ROOTED_ALLOWED.iter().filter(|entry| !entry.why.is_said()) {
            let what = "an exception of the rule names no reason".to_owned();
            breaches.push(Breach::new(Path::new(entry.path), 0, what));
        }
        for file in tree.files() {
            if allowed(&ROOTED_ALLOWED, file.path()) {
                continue;
            }
            for (index, line) in file.text().lines().enumerate() {
                let code = line.trim_start();
                if !code.starts_with("//") && code.contains(MANIFEST_DIR) && code.contains(JOIN_SRC) {
                    let what = "a walk rooted at the `src` of its own crate: load the whole tree".to_owned();
                    breaches.push(Breach::new(file.path(), index + 1, what));
                }
            }
        }
        breaches
    }
}
