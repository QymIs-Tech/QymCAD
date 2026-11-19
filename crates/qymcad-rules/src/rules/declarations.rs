//! A package declared by two crates is declared through the workspace by both: two versions of their own compile two
//! copies, and a version raised in one crate is raised silently.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Breach, Reads, Rule, SourceTree};

/// How a crate declares a dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Declared {
    /// `name.workspace = true`: the version is the workspace's one.
    ThroughWorkspace,
    /// A version of its own.
    OwnVersion,
}

/// One declaration of a dependency by one crate.
struct Declaration {
    manifest: PathBuf,
    line: usize,
    declared: Declared,
}

/// How the declaration at `line` (counted from 1) of a manifest's text takes its version: the line itself, or for a
/// table of one dependency (`[dependencies.name]`) the lines of that table.
fn declared_at(text: &str, line: usize) -> Declared {
    let lines: Vec<&str> = text.lines().collect();
    let Some(first) = lines.get(line.saturating_sub(1)) else { return Declared::OwnVersion };
    let mut body = vec![*first];
    if first.trim_start().starts_with('[') {
        body.extend(lines.iter().skip(line).take_while(|next| !next.trim_start().starts_with('[')));
    }
    let through = body.iter().any(|piece| {
        let code = piece.split('#').next().unwrap_or_default().replace(' ', "");
        code.contains("workspace=true")
    });
    if through { Declared::ThroughWorkspace } else { Declared::OwnVersion }
}

/// A package declared by two crates is declared through the workspace by both: two versions of their own compile two
/// copies, and a version raised in one crate is raised silently.
#[derive(Clone, Copy, Debug, Default)]
pub struct OneDeclaration;

impl Rule for OneDeclaration {
    fn name(&self) -> &'static str {
        "one declaration of a package"
    }

    fn reads(&self) -> Reads {
        Reads::Manifests
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut by_name: BTreeMap<String, Vec<Declaration>> = BTreeMap::new();
        for manifest in tree.manifests() {
            let text = fs::read_to_string(tree.root().join(manifest.path())).unwrap_or_default();
            for dep in manifest.dependencies() {
                let declared = declared_at(&text, dep.line);
                let declaration = Declaration { manifest: manifest.path().to_path_buf(), line: dep.line, declared };
                by_name.entry(dep.name.clone()).or_default().push(declaration);
            }
        }
        let mut breaches = Vec::new();
        for (name, declarations) in &by_name {
            let crates: Vec<&Path> = declarations.iter().map(|declaration| declaration.manifest.as_path()).collect();
            let shared = crates.iter().any(|manifest| *manifest != crates[0]);
            for declaration in declarations.iter().filter(|declaration| declaration.declared == Declared::OwnVersion) {
                if shared {
                    let what = format!("`{name}` has a version of its own here and is declared by another crate too");
                    breaches.push(Breach::new(&declaration.manifest, declaration.line, what));
                }
            }
        }
        breaches
    }
}
