//! Every catalogue key the code names exists in the English catalogue: a key without words reaches the person as
//! the bare key. The catalogue is read where `qymcad-words` embeds it ([`super::catalogue`]): a message with a value.
//!
//! The keys named before their words are written are listed in `crates/qymcad-rules/allowed/keys-pending.txt`, one
//! `key # crate` per line. A missing key not in the list is a breach, and so is a line of the list whose key is no
//! longer missing: the list only shrinks.
//!
//! Only product code is read: a test may name a key no catalogue holds (a fake card's title, the key a missing-word
//! check asks for), and such a key never reaches a person.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use syn::visit::{self, Visit};

use super::catalogue::english;
use crate::syntax::{has_cfg_test, item_attrs, line, macro_exprs, macro_name};
use crate::{Breach, Place, Reads, Rule, SourceTree};

/// The list of keys named before their words exist, relative to the workspace root.
pub(crate) const PENDING_LIST: &str = "crates/qymcad-rules/allowed/keys-pending.txt";

/// Every `key!("...")` literal exists in the English catalogue, or is listed as pending.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatalogueKeys;

impl Rule for CatalogueKeys {
    fn name(&self) -> &'static str {
        "catalogue keys"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        let known = match english(tree) {
            Ok(known) => known,
            Err(breach) => return vec![breach],
        };
        let pending = read_pending(tree.root());
        let mut still_missing: BTreeSet<String> = BTreeSet::new();
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = KeyFinder { found: Vec::new() };
            finder.visit_file(syntax);
            for found in finder.found {
                if known.holds(&found.key) {
                    continue;
                }
                if pending.contains_key(&found.key) {
                    still_missing.insert(found.key);
                    continue;
                }
                breaches.push(Breach::new(
                    file.path(),
                    found.line,
                    format!("key `{}` (crate {}) is not in the English catalogue", found.key, file.crate_name()),
                ));
            }
        }
        for (key, list_line) in &pending {
            if !still_missing.contains(key) {
                breaches.push(Breach::new(
                    Path::new(PENDING_LIST),
                    *list_line,
                    format!("key `{key}` is no longer missing: remove its line from the pending list"),
                ));
            }
        }
        breaches
    }
}

struct FoundKey {
    line: usize,
    key: String,
}

struct KeyFinder {
    found: Vec<FoundKey>,
}

impl<'ast> Visit<'ast> for KeyFinder {
    // a key a test module asks is the test's own: a module of tests written inside a product file is skipped as a
    // file of tests is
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

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if macro_name(node) == "key"
            && let Ok(literal) = node.parse_body::<syn::LitStr>()
        {
            self.found.push(FoundKey { line: line(literal.span()), key: literal.value() });
        }
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}

/// The pending keys with the line of the list each stands on. A missing list is an empty one.
fn read_pending(root: &Path) -> BTreeMap<String, usize> {
    let text = fs::read_to_string(root.join(PENDING_LIST)).unwrap_or_default();
    let mut pending = BTreeMap::new();
    for (index, raw) in text.lines().enumerate() {
        let key = raw.split('#').next().unwrap_or_default().trim();
        if !key.is_empty() {
            pending.insert(key.to_owned(), index + 1);
        }
    }
    pending
}
