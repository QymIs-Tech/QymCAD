//! The checks reach the program through its one door for checks, `qymcad::harness`, and nothing else of the program
//! crate. The compiler refuses most ways around it, since the window and the program value are private to their crate;
//! what it does not refuse is a module the program makes public later and a check that starts to read it. So every path
//! into the program written by the harness (`qymcad-harness`, all its code) or by a check of the program
//! (`qymcad/tests`) names one of [`DOORS`] after `qymcad::`; a glob (`use qymcad::*`) is a way around too.

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ItemUse, UseTree};

use crate::syntax::{line, macro_exprs};
use crate::{Breach, Place, Reads, Rule, SourceFile, SourceTree};

/// The program crate as a path names it.
const PROGRAM: &str = "qymcad";

/// What a check may name after `qymcad::`: the door for checks, and the refusal of a start the harness's error carries.
const DOORS: [&str; 2] = ["harness", "StartFailure"];

/// Whether a file is a check that must keep to the door: any file of the harness, a test file of the program.
fn is_check(file: &SourceFile) -> bool {
    file.crate_name() == "qymcad-harness" || (file.crate_name() == PROGRAM && file.place() == Place::Test)
}

/// A way around the door, met in a source.
struct Around {
    line: usize,
    what: String,
}

/// Finds the paths into the program that name something besides its door.
#[derive(Default)]
struct DoorFinder {
    found: Vec<Around>,
}

impl DoorFinder {
    fn judge(&mut self, name: &str, span: proc_macro2::Span) {
        if !DOORS.contains(&name) {
            let line = line(span);
            self.found.push(Around { line, what: format!("`{PROGRAM}::{name}` goes around `{PROGRAM}::harness`") });
        }
    }

    /// The first names of a use tree under `qymcad::`.
    fn use_below(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => self.judge(&path.ident.to_string(), path.ident.span()),
            UseTree::Name(name) => self.judge(&name.ident.to_string(), name.ident.span()),
            UseTree::Rename(rename) => self.judge(&rename.ident.to_string(), rename.ident.span()),
            UseTree::Glob(glob) => self.judge("*", glob.span()),
            UseTree::Group(group) => {
                for item in &group.items {
                    self.use_below(item);
                }
            }
        }
    }

    /// A use tree, looked into where it starts at the program crate.
    fn use_tree(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path(path) if path.ident == PROGRAM => self.use_below(&path.tree),
            // the program under another name: every path through that name is out of sight of the rule
            UseTree::Rename(rename) if rename.ident == PROGRAM => {
                let line = line(rename.rename.span());
                let what = format!("`{PROGRAM}` renamed `{}`: name the door as `{PROGRAM}::harness`", rename.rename);
                self.found.push(Around { line, what });
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.use_tree(item);
                }
            }
            UseTree::Path(_) | UseTree::Name(_) | UseTree::Rename(_) | UseTree::Glob(_) => {}
        }
    }
}

impl<'ast> Visit<'ast> for DoorFinder {
    fn visit_path(&mut self, node: &'ast syn::Path) {
        let mut segments = node.segments.iter();
        if segments.next().is_some_and(|first| first.ident == PROGRAM)
            && let Some(second) = segments.next()
        {
            self.judge(&second.ident.to_string(), second.ident.span());
        }
        visit::visit_path(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        self.use_tree(&node.tree);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }
}

/// The checks name nothing of the program but its door for checks.
#[derive(Clone, Copy, Debug, Default)]
pub struct OneDoorForChecks;

impl OneDoorForChecks {
    /// How many files of the tree the rule judges as checks. The harness and the checks of the program hold 146 files;
    /// a walk that meets a handful reads the wrong place and would pass every way around.
    #[must_use]
    pub fn checks_met(tree: &SourceTree) -> usize {
        tree.files().iter().filter(|file| is_check(file)).count()
    }
}

impl Rule for OneDoorForChecks {
    fn name(&self) -> &'static str {
        "one door for checks"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| is_check(file)) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = DoorFinder::default();
            finder.visit_file(syntax);
            breaches.extend(finder.found.into_iter().map(|around| Breach::new(file.path(), around.line, around.what)));
        }
        breaches
    }
}
