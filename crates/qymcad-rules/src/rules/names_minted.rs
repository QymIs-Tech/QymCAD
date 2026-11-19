//! A name of a face, an edge or a vertex enters the table of names only in the functions that name by recipe. A name
//! filed inline by a new operation is a scheme of its own: it is not the one rule for what the history is silent about,
//! no matrix of names covers it, and the next edit above it finds what nobody checked.
//!
//! The table is filed by `NameTable::intern` (one name), `NameTable::land` (the names of a kernel result) and
//! `NameTable::holding` (a table of held names). Every such call in product code stands in a function of [`PLACES`];
//! test code is let be. `land` is a name other types carry too (the rebuilder's landing, the session's import), so a
//! `.land(..)` counts only on a receiver that names the table (`Arc::make_mut(&mut self.names)`).

use std::path::Path;

use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, ImplItemFn, ItemFn};

use crate::syntax::{line, macro_exprs};
use crate::{Breach, Place, Reads, Reason, Rule, SourceTree, slash_path};

/// A function allowed to file names into the table: its file, its name (`*` - every function of the file), and why.
struct MintPlace {
    file: &'static str,
    function: &'static str,
    why: Reason,
}

/// The places that file names, each with why it may.
const PLACES: [MintPlace; 10] = [
    MintPlace {
        file: "crates/qymcad-doc/src/records/topo/table.rs",
        function: "*",
        why: Reason("the table of names itself"),
    },
    MintPlace {
        file: "crates/qymcad-doc/src/record/topo.rs",
        function: "copy_name",
        why: Reason("a part copied into another document takes the names it has into that document's table"),
    },
    MintPlace {
        file: "crates/qymcad-doc/src/record/topo.rs",
        function: "rename_carried",
        why: Reason("the names carried with a copy, filed again under the ids of the copy"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/land.rs",
        function: "mesh_body",
        why: Reason("a face of a mesh piece has no history and no neighbour named, so it is named by its index"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/land.rs",
        function: "land",
        why: Reason("the names the kernel gave a result of an operation, filed when the result lands"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/land.rs",
        function: "pass_through",
        why: Reason("the names of a body passed through a refused node, filed as the body keeps them"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/pass.rs",
        function: "suppressed",
        why: Reason("the names of a body passed through a suppressed node, filed as the body keeps them"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/pattern.rs",
        function: "copy_in_kernel",
        why: Reason("the names of a copy of a pattern, which the kernel gave by the recipe of the copy"),
    },
    MintPlace {
        file: "crates/qymcad-rebuild/src/opened.rs",
        function: "shown_until_rebuilt",
        why: Reason("the names a bundle holds, taken as the file has them until the rebuild runs"),
    },
    MintPlace {
        file: "crates/qymcad-compat/src/kept.rs",
        function: "table",
        why: Reason("the names a file of the old schema kept, taken as the file has them"),
    },
];

/// A call that files a name, met in a source.
struct Mint {
    function: String,
    line: usize,
    what: String,
}

/// Finds the calls that file names in one file, each with the function it stands in.
#[derive(Default)]
struct MintFinder {
    function: String,
    found: Vec<Mint>,
}

impl MintFinder {
    fn note(&mut self, span: proc_macro2::Span, what: String) {
        let line = line(span);
        self.found.push(Mint { function: self.function.clone(), line, what });
    }
}

impl<'ast> Visit<'ast> for MintFinder {
    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        let outer = std::mem::replace(&mut self.function, node.sig.ident.to_string());
        visit::visit_item_fn(self, node);
        self.function = outer;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        let outer = std::mem::replace(&mut self.function, node.sig.ident.to_string());
        visit::visit_impl_item_fn(self, node);
        self.function = outer;
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        let method = node.method.to_string();
        let on_the_table = node.receiver.to_token_stream().to_string().contains("names");
        if method == "intern" || (method == "land" && on_the_table) {
            self.note(node.method.span(), format!("`.{method}(..)`"));
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let Expr::Path(path) = &*node.func {
            let names: Vec<String> = path.path.segments.iter().map(|segment| segment.ident.to_string()).collect();
            let table = names.len() >= 2 && names[names.len() - 2] == "NameTable";
            let last = names.last().map(String::as_str);
            if table && matches!(last, Some("intern" | "land" | "holding")) {
                let span = path.path.segments[names.len() - 1].ident.span();
                self.note(span, format!("`{}`", names.join("::")));
            }
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }
}

/// Whether the list lets a function of a file file names.
fn listed(path: &Path, function: &str) -> bool {
    let file = slash_path(path);
    PLACES.iter().any(|place| place.file == file && (place.function == "*" || place.function == function))
}

/// A call that files a name, with the file it stands in.
struct FileMint {
    path: std::path::PathBuf,
    mint: Mint,
}

/// Every call that files a name in the product code of a tree, listed or not.
fn mints_of(tree: &SourceTree) -> Vec<FileMint> {
    let mut all = Vec::new();
    for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
        let Some(syntax) = file.syntax() else { continue };
        let mut finder = MintFinder::default();
        finder.visit_file(syntax);
        all.extend(finder.found.into_iter().map(|mint| FileMint { path: file.path().to_path_buf(), mint }));
    }
    all
}

/// Names are filed into the table only in the places that name by recipe.
#[derive(Clone, Copy, Debug, Default)]
pub struct MintSites;

impl MintSites {
    /// How many calls that file names the rule meets in the product code of the tree: 15 (`record/topo.rs`
    /// 4, `land.rs` 4, `opened.rs` 2, `table.rs` 2, `pass.rs` 1, `pattern.rs` 1, `kept.rs` 1). A walk that meets fewer
    /// reads them wrong and would pass every new place.
    #[must_use]
    pub fn calls_met(tree: &SourceTree) -> usize {
        mints_of(tree).len()
    }
}

impl Rule for MintSites {
    fn name(&self) -> &'static str {
        "names filed by recipe"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mute = PLACES.iter().filter(|place| !place.why.is_said());
        let unsaid = mute.map(|place| {
            let what = format!("the place `{}` says not why it may file names", place.function);
            Breach::new(Path::new(place.file), 0, what)
        });
        mints_of(tree)
            .into_iter()
            .filter(|found| !listed(&found.path, &found.mint.function))
            .map(|found| {
                let what = format!(
                    "{} in `{}` files a name outside the places that name by recipe",
                    found.mint.what, found.mint.function
                );
                Breach::new(&found.path, found.mint.line, what)
            })
            .chain(unsaid)
            .collect()
    }
}
