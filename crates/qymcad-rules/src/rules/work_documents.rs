//! No source or manifest names a document of work: a comment says what the code does and why, with the numbers
//! measured, and where the work was planned is not published with the code.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{Breach, Reads, Rule, SourceTree};

/// Where the paths a line names are looked for: the folder of its crate and the root of the tree.
struct Bases {
    crate_dir: PathBuf,
    root: PathBuf,
}

/// The document of work a line names, if it names one: a Markdown file named in capitals and underscores, the
/// archive of the documents of work, or a `docs/` file with a capital name that is neither in the crate nor in the
/// tree - an address that leads a reader of the published code nowhere. The help articles (`docs/help/...`, small
/// letters) pass.
fn names_a_document(line: &str, bases: &Bases) -> Option<String> {
    let archive = concat!("docs/", "archive");
    if line.contains(archive) {
        return Some(format!("names `{archive}`"));
    }
    for (at, _) in line.match_indices(".md") {
        let part_of_path = |c: &char| c.is_ascii_alphanumeric() || "_/-".contains(*c);
        let before: Vec<char> = line[..at].chars().rev().take_while(part_of_path).collect();
        let path: String = before.into_iter().rev().collect();
        let name = path.rsplit('/').next().unwrap_or_default();
        let capitals = name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        let shouted = name.contains('_') && capitals;
        if shouted {
            return Some(format!("names the document of work `{path}.md`"));
        }
        let under_docs = path.starts_with("docs/") && name.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        let file = format!("{path}.md");
        if under_docs && !bases.crate_dir.join(&file).is_file() && !bases.root.join(&file).is_file() {
            return Some(format!("names `{file}`, which the tree does not hold"));
        }
    }
    None
}

/// No source or manifest names a document of work: a comment says what the code does and why, with the numbers
/// measured, and where the work was planned is not published with the code.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoWorkDocuments;

impl Rule for NoWorkDocuments {
    fn name(&self) -> &'static str {
        "no document of work named"
    }

    fn reads(&self) -> Reads {
        Reads::Text
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        let mut judge = |path: &Path, text: &str| {
            let krate = path.components().nth(1).map(|part| part.as_os_str().to_owned()).unwrap_or_default();
            let bases = Bases { crate_dir: tree.root().join("crates").join(krate), root: tree.root().to_path_buf() };
            for (index, line) in text.lines().enumerate() {
                if let Some(what) = names_a_document(line, &bases) {
                    breaches.push(Breach::new(path, index + 1, what));
                }
            }
        };
        for file in tree.files() {
            judge(file.path(), file.text());
        }
        for manifest in tree.manifests() {
            let text = fs::read_to_string(tree.root().join(manifest.path())).unwrap_or_default();
            judge(manifest.path(), &text);
        }
        breaches
    }
}
