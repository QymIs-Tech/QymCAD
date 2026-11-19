//! No test entry points in product code: a test checks the program the person runs, so product code carries no
//! `cfg!(test)` branch, no `#[cfg(test)]` field, variant or function, and no function named `*_for_test`. The one
//! `#[cfg(test)]` allowed is on a module declaration without a body, `#[cfg(test)] mod tests;`, whose file is test
//! code.

use syn::visit::{self, Visit};

use crate::syntax::{is_cfg_test, line, macro_exprs, macro_name, mentions_test};
use crate::{Breach, Place, Reads, Rule, SourceTree};

/// The name endings of a test entry point.
const TEST_ENTRY_ENDINGS: [&str; 2] = ["_for_test", "_for_tests"];

/// No `cfg!(test)`, no `#[cfg(test)]` except on a `mod tests;` declaration, no fn named `*_for_test`, in product code.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoTestHooks;

impl Rule for NoTestHooks {
    fn name(&self) -> &'static str {
        "no test hooks in product code"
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

impl Finder {
    fn name(&mut self, ident: &syn::Ident) {
        let name = ident.to_string();
        if TEST_ENTRY_ENDINGS.iter().any(|ending| name.ends_with(ending)) {
            self.found.push(Found {
                line: line(ident.span()),
                what: format!("fn `{name}` is a test entry point: test through the public interface"),
            });
        }
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_attribute(&mut self, node: &'ast syn::Attribute) {
        if is_cfg_test(node) {
            self.found.push(Found {
                line: line(node.pound_token.span),
                what: "`#[cfg(test)]` on product code: only `#[cfg(test)] mod tests;` may carry it".to_owned(),
            });
        }
        visit::visit_attribute(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if node.content.is_none() {
            return;
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.name(&node.sig.ident);
        visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.name(&node.sig.ident);
        visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.name(&node.sig.ident);
        visit::visit_trait_item_fn(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if macro_name(node) == "cfg" && mentions_test(node.tokens.clone()) {
            self.found.push(Found {
                line: line(node.bang_token.span),
                what: "`cfg!(test)` in product code: the test runs the program the person runs".to_owned(),
            });
        }
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
