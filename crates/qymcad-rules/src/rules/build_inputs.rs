//! The build watches what it bakes in. A folder baked in by `include_dir!` is read by a macro that does not tell cargo
//! what it read, so without `cargo:rerun-if-changed=<folder>` in the crate's `build.rs` an edit of a file there does
//! not rebuild the crate and the program shows the files of the previous build. The release tag is stamped from
//! `QYMCAD_VERSION`, and without `cargo:rerun-if-env-changed=QYMCAD_VERSION` a tagged build in a warm target folder
//! carries the previous tag, which looks right.

use std::path::Path;

use crate::syntax::embedded_folders;
use crate::{Breach, Place, Reads, Rule, SourceFile, SourceTree};

/// The words of a build script that watch a path.
const WATCH: &str = "rerun-if-changed=";

/// The variable the release run sets, and the line that rebuilds on its change.
const VERSION_VARIABLE: &str = "QYMCAD_VERSION";
const VERSION_WATCH: &str = "rerun-if-env-changed=QYMCAD_VERSION";

/// The variable the build stamps the release tag into.
const RELEASE_STAMP: &str = "rustc-env=QYMCAD_RELEASE";

/// The paths a build script watches, as it writes them after `rerun-if-changed=`; a path put together at run time
/// (`{head}`) is left out.
fn watched(build: &str) -> Vec<String> {
    build
        .match_indices(WATCH)
        .map(|found| {
            let rest = &build[found.0 + WATCH.len()..];
            rest.chars().take_while(|c| !"\"\\ \n)".contains(*c)).collect::<String>().trim_end_matches('/').to_owned()
        })
        .filter(|path| !path.is_empty() && !path.contains('{'))
        .collect()
}

/// Whether a folder is watched: named itself, or under a watched folder.
fn covered(folder: &str, paths: &[String]) -> bool {
    paths.iter().any(|path| folder == path || folder.starts_with(&format!("{path}/")))
}

/// The build script of a crate in the tree.
fn build_of<'t>(tree: &'t SourceTree, krate: &str) -> Option<&'t SourceFile> {
    tree.files().iter().find(|file| file.crate_name() == krate && file.place() == Place::Build)
}

/// Every folder baked in by `include_dir!` is watched by its crate's build script; the release tag is stamped by a
/// build script from the release variable, and every build script that reads that variable rebuilds when it changes.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuildWatchesItsInputs;

impl Rule for BuildWatchesItsInputs {
    fn name(&self) -> &'static str {
        "the build watches its inputs"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            let Some(syntax) = file.syntax() else { continue };
            let build = build_of(tree, file.crate_name());
            let watching = build.map(|build| watched(build.text())).unwrap_or_default();
            for embed in embedded_folders(syntax) {
                let folder = embed.under_crate().unwrap_or(&embed.literal).trim_end_matches('/');
                if covered(folder, &watching) {
                    continue;
                }
                let what = match build {
                    Some(_) => format!("the folder `{folder}` is baked in and its build script does not watch it"),
                    None => format!("the folder `{folder}` is baked in and the crate has no build script to watch it"),
                };
                breaches.push(Breach::new(file.path(), embed.line, what));
            }
        }
        let builds: Vec<&SourceFile> = tree.files().iter().filter(|file| file.place() == Place::Build).collect();
        for build in &builds {
            // the lines of code: a comment that names the variable reads nothing
            let code: String = build.text().lines().filter(|line| !line.trim_start().starts_with("//")).collect();
            let text = code.as_str();
            if text.contains(VERSION_VARIABLE) && !text.contains(VERSION_WATCH) {
                let what = format!("reads `{VERSION_VARIABLE}` and does not rebuild when it changes");
                breaches.push(Breach::new(build.path(), 0, what));
            }
            if text.contains(RELEASE_STAMP) && !text.contains(VERSION_VARIABLE) {
                breaches.push(Breach::new(build.path(), 0, "stamps the release tag from another variable".to_owned()));
            }
        }
        if !builds.iter().any(|build| {
            build.text().lines().any(|line| !line.trim_start().starts_with("//") && line.contains(RELEASE_STAMP))
        }) {
            let what = "no build script stamps the release tag, so no build can say which release it is".to_owned();
            breaches.push(Breach::new(Path::new("Cargo.toml"), 0, what));
        }
        breaches
    }
}
