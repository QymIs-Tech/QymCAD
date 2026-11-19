//! No panics in product code: a failure is a typed refusal the person is told, never a stop of the program. Product
//! code is `src/` outside test modules; tests are free to unwrap and assert. Clippy cannot hold this, because it cannot
//! tell a helper in `tests/` from product code.

use syn::visit::{self, Visit};

use crate::syntax::{has_cfg_test, item_attrs, line, macro_exprs, macro_name};
use crate::{Breach, Place, Reads, Rule, SourceTree};

/// The methods that stop the program on `None` or `Err`.
const PANICKING_METHODS: [&str; 2] = ["unwrap", "expect"];

/// The macros that stop the program.
const PANICKING_MACROS: [&str; 10] = [
    "panic",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "unreachable",
    "todo",
    "unimplemented",
];

/// No `unwrap`, `expect`, `panic!`, `assert!`, `unreachable!`, `todo!` in product code.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPanics;

impl Rule for NoPanics {
    fn name(&self) -> &'static str {
        "no panics in product code"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = Finder { found: Vec::new() };
            finder.visit_file(syntax);
            breaches.extend(finder.found.into_iter().map(|found| Breach::new(file.path(), found.line, found.what)));
        }
        breaches
    }
}

struct Found {
    line: usize,
    what: String,
}

struct Finder {
    found: Vec<Found>,
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item(&mut self, node: &'ast syn::Item) {
        if !has_cfg_test(item_attrs(node)) {
            visit::visit_item(self, node);
        }
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !has_cfg_test(&node.attrs) {
            visit::visit_impl_item_fn(self, node);
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        let method = node.method.to_string();
        if PANICKING_METHODS.contains(&method.as_str()) {
            self.found.push(Found {
                line: line(node.method.span()),
                what: format!("`.{method}()` in product code: return a typed refusal"),
            });
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        if node.path.segments.len() > 1
            && let Some(last) = node.path.segments.last()
            && PANICKING_METHODS.contains(&last.ident.to_string().as_str())
        {
            self.found.push(Found {
                line: line(last.ident.span()),
                what: format!("`{}` in product code: return a typed refusal", last.ident),
            });
        }
        visit::visit_expr_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        let name = macro_name(node);
        if PANICKING_MACROS.contains(&name.as_str()) {
            let at =
                node.path.segments.last().map_or_else(|| line(node.bang_token.span), |last| line(last.ident.span()));
            self.found.push(Found { line: at, what: format!("`{name}!` in product code: return a typed refusal") });
        }
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
