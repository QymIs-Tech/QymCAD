//! A workbench holds its own tools and words, never another workbench's. The layer table already refuses a workbench
//! that depends on another (`DependencyTable`, the test `a_workbench_sees_every_module_below_it_but_the_session`), so a
//! tool of the sketch cannot be called from the part; what it cannot refuse is a copy: a row of the part spelled with a
//! word of the sketch catalogue, or a workbench that names its tools under another workbench's id. So in the product
//! code of every workbench of the layer table, no `key!` literal starts with a prefix another workbench owns
//! ([`OWNED`]), and the workbench id it builds its tools under (`const BENCH`) is its own name.

use std::path::PathBuf;

use syn::visit::{self, Visit};
use syn::{Expr, ExprLit, ItemConst, Lit};

use crate::syntax::{line, macro_exprs, macro_name};
use crate::{Breach, Kind, LAYER_TABLE, Place, Reads, Rule, SourceTree, row_of};

/// The key prefixes one workbench owns: the words of its tools, its constraints, its joints, its own name.
struct Owned {
    bench: &'static str,
    prefixes: &'static [&'static str],
}

/// What each workbench owns of the catalogue. Read from the tree: `sk-` 242 keys and `con-` 73 in the sketch and none
/// in the part or the assembly; `j-` 177, `jp-` 30, `jt-` 20 in the assembly and none in the sketch or the part. The
/// part owns its name only: its `part-` words are asked by the assembly too (`part-pick-body`, a body picked in an
/// assembly), so that prefix is shared.
const OWNED: [Owned; 3] = [
    Owned { bench: "sketch", prefixes: &["sk-", "con-", "wb-sketch"] },
    Owned { bench: "part", prefixes: &["wb-part"] },
    Owned { bench: "assembly", prefixes: &["j-", "jp-", "jt-", "wb-assembly"] },
];

/// The name of the const a workbench builds its ids from.
const BENCH_CONST: &str = "BENCH";

/// The workbench a crate is, by the layer table: `qymcad-part` -> `part`.
fn bench_of(krate: &str) -> Option<&str> {
    let row = row_of(krate)?;
    if row.kind == Kind::Workbench { krate.strip_prefix("qymcad-") } else { None }
}

/// The workbench that owns a key, when one does.
fn owner_of(key: &str) -> Option<&'static str> {
    OWNED.iter().find(|owned| owned.prefixes.iter().any(|prefix| key.starts_with(prefix))).map(|owned| owned.bench)
}

/// Something of another workbench met in a source.
struct Foreign {
    line: usize,
    what: String,
}

/// Finds the words and the ids of other workbenches in one file of a workbench.
struct ForeignFinder {
    me: String,
    found: Vec<Foreign>,
}

impl<'ast> Visit<'ast> for ForeignFinder {
    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if macro_name(node) == "key"
            && let Ok(literal) = node.parse_body::<syn::LitStr>()
            && let Some(owner) = owner_of(&literal.value())
            && owner != self.me
        {
            let line = line(literal.span());
            let what = format!("key `{}` is a word of the workbench `{owner}`", literal.value());
            self.found.push(Foreign { line, what });
        }
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }

    fn visit_item_const(&mut self, node: &'ast ItemConst) {
        if node.ident == BENCH_CONST
            && let Expr::Lit(ExprLit { lit: Lit::Str(literal), .. }) = &*node.expr
            && literal.value() != self.me
        {
            let line = line(literal.span());
            let what = format!("the tools are built under the workbench `{}`, not `{}`", literal.value(), self.me);
            self.found.push(Foreign { line, what });
        }
        visit::visit_item_const(self, node);
    }
}

/// No workbench holds a word or an id of another, and every workbench of the layer table has its row of words in
/// [`OWNED`]: a workbench without one could take any word unseen.
#[derive(Clone, Copy, Debug, Default)]
pub struct OwnTools;

impl Rule for OwnTools {
    fn name(&self) -> &'static str {
        "a workbench holds its own tools"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            let Some(me) = bench_of(file.crate_name()) else { continue };
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = ForeignFinder { me: me.to_owned(), found: Vec::new() };
            finder.visit_file(syntax);
            let found = finder.found.into_iter();
            breaches.extend(found.map(|foreign| Breach::new(file.path(), foreign.line, foreign.what)));
        }
        for row in LAYER_TABLE.iter().filter(|row| row.kind == Kind::Workbench) {
            let Some(bench) = bench_of(row.name) else { continue };
            if !OWNED.iter().any(|owned| owned.bench == bench) {
                let manifest = PathBuf::from("crates").join(row.name).join("Cargo.toml");
                breaches.push(Breach::new(
                    &manifest,
                    0,
                    format!("the workbench `{bench}` has no row of the words it owns"),
                ));
            }
        }
        breaches
    }
}
