//! One thread budget: `qymcad-threads` owns the one pool of worker threads and its scoped map, so the program never
//! runs more threads than the machine has cores. A thread started anywhere else - `thread::spawn`, `thread::Builder`,
//! `thread::scope` - goes past that budget, and so does a tokio runtime or task of the program's own
//! (`tokio::runtime`, `tokio::spawn`, `tokio::task`, `#[tokio::main]`).
//!
//! The one set of threads outside the budget is named here, with its reason ([`OUTSIDE`]): the tokio runtime of
//! wasmtime-wasi, which no code of the program starts.

use syn::visit::{self, Visit};
use syn::{UseTree, spanned::Spanned};

use crate::syntax::{line, macro_exprs};
use crate::{Allowed, Breach, Reads, Reason, Rule, SourceTree, allowed};

/// The names under `std::thread` that start a thread.
const STARTERS: [&str; 3] = ["spawn", "Builder", "scope"];

/// The crate that owns the threads of the program.
const EXEMPT: [Allowed; 1] = [Allowed {
    path: "crates/qymcad-threads/src/",
    why: Reason("the one pool of worker threads of the program and its scoped map live here"),
}];

/// The names under `tokio` that start a runtime or a task, as the path reads after `tokio`: a runtime of its own
/// (`runtime::Builder`, `runtime::Runtime`), a task on one (`spawn`, anything of `task`), a runtime made for `main`
/// (`main`).
const TOKIO_STARTERS: [&str; 4] = ["runtime", "spawn", "task", "main"];

/// Threads the program runs outside the budget, which no code of its own starts.
struct Outside {
    /// Whose threads they are.
    what: &'static str,
    /// Why they are let run.
    why: Reason,
}

/// The one exemption of the budget: the threads of the tokio runtime wasmtime-wasi starts.
const OUTSIDE: Outside = Outside {
    what: "the tokio runtime of wasmtime-wasi",
    why: Reason(
        "the plugin host links WASI's synchronous bindings, which wait on a plugin's streams and clocks on the \
         runtime wasmtime-wasi starts at its first call into WASI (one thread a core); those threads compute nothing \
         of the program, they only wake the plugin's own worker when a sleep ends or a stream is ready, and a sleep \
         ends at the deadline of its call",
    ),
};

/// No `std::thread::spawn`, `thread::Builder` or `thread::scope` outside `crates/qymcad-threads/src/`, and no tokio
/// runtime or task of the program's own anywhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct OneThreadBudget;

impl Rule for OneThreadBudget {
    fn name(&self) -> &'static str {
        "one thread budget"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| !allowed(&EXEMPT, file.path())) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = Finder { found: Vec::new() };
            finder.visit_file(syntax);
            breaches.extend(finder.found.into_iter().map(|found| {
                let says = match found.of {
                    Starter::Thread => {
                        format!("`thread::{}` outside qymcad-threads: draw from the thread budget", found.name)
                    }
                    Starter::Tokio => format!(
                        "`tokio::{}` starts threads outside the budget: the only tokio threads are {} ({}); draw \
                         from the thread budget",
                        found.name, OUTSIDE.what, OUTSIDE.why.0
                    ),
                };
                Breach::new(file.path(), found.line, says)
            }));
        }
        breaches
    }
}

/// What a starter found starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Starter {
    /// A thread of `std::thread`.
    Thread,
    /// A tokio runtime or task.
    Tokio,
}

struct Found {
    line: usize,
    name: String,
    of: Starter,
}

struct Finder {
    found: Vec<Found>,
}

impl Finder {
    fn names(&mut self, names: &[String], at: usize) {
        for pair in names.windows(2) {
            if let [first, second] = pair {
                let of = match first.as_str() {
                    "thread" if STARTERS.contains(&second.as_str()) => Starter::Thread,
                    "tokio" if TOKIO_STARTERS.contains(&second.as_str()) => Starter::Tokio,
                    _ => continue,
                };
                self.found.push(Found { line: at, name: second.clone(), of });
            }
        }
    }

    fn use_tree(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.use_tree(&path.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(name) => self.use_leaf(prefix, name.ident.to_string(), line(name.ident.span())),
            UseTree::Rename(rename) => self.use_leaf(prefix, rename.ident.to_string(), line(rename.ident.span())),
            UseTree::Glob(glob) => self.use_leaf(prefix, "*".to_owned(), line(glob.star_token.span())),
            UseTree::Group(group) => {
                for inner in &group.items {
                    self.use_tree(inner, prefix);
                }
            }
        }
    }

    fn use_leaf(&mut self, prefix: &[String], leaf: String, at: usize) {
        let mut names = prefix.to_vec();
        names.push(leaf);
        self.names(&names, at);
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_path(&mut self, node: &'ast syn::Path) {
        let names: Vec<String> = node.segments.iter().map(|segment| segment.ident.to_string()).collect();
        self.names(&names, line(node.span()));
        visit::visit_path(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        self.use_tree(&node.tree, &mut Vec::new());
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
