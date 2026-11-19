//! No tuple types: a group of values that travels together is a struct with named fields, so the reader never counts
//! commas. A tuple type is refused wherever a type is written - signatures, fields, generics, aliases, returns, the
//! annotation of a `let`. A struct or an enum variant of two or more unnamed fields (`struct Pair(u8, u8)`, a variant
//! `Pair(u8, u8)`) is the same group with its places unnamed and is refused too; one unnamed field is a newtype and
//! names itself. A tuple pattern and a tuple
//! expression are not types and stay free; the unit type `()` is no group and stays free too.

use syn::visit::{self, Visit};

use crate::syntax::{line, macro_exprs, type_text};
use crate::{Allowed, Breach, Place, Reads, Reason, Rule, SourceTree, allowed};

/// The files whose groups are spelled by a file format they mirror.
const EXEMPT: [Allowed; 1] = [Allowed {
    path: "crates/qymcad-compat/src/v2/old/",
    why: Reason("the records of the released schema 2 as its files write them: RON spells a variant `Face(1, 2)`"),
}];

/// No tuple types in `src/` and `tests/`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoTuples;

impl Rule for NoTuples {
    fn name(&self) -> &'static str {
        "no tuple types"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() != Place::Build && !allowed(&EXEMPT, file.path())) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = Finder { found: Vec::new() };
            finder.visit_file(syntax);
            for found in finder.found {
                breaches.push(Breach::new(file.path(), found.line, found.text));
            }
        }
        breaches
    }
}

struct Found {
    line: usize,
    /// What is wrong, in words.
    text: String,
}

struct Finder {
    found: Vec<Found>,
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_type_tuple(&mut self, node: &'ast syn::TypeTuple) {
        if !node.elems.is_empty() {
            let text = type_text(&syn::Type::Tuple(node.clone()));
            self.found.push(Found {
                line: line(node.paren_token.span.open()),
                text: format!("tuple type `{text}`: name its places with a struct"),
            });
        }
        visit::visit_type_tuple(self, node);
    }

    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        if let syn::Fields::Unnamed(fields) = &node.fields
            && fields.unnamed.len() >= 2
        {
            self.found.push(Found {
                line: line(node.ident.span()),
                text: format!("struct `{}` holds {} unnamed fields: name them", node.ident, fields.unnamed.len()),
            });
        }
        visit::visit_item_struct(self, node);
    }

    fn visit_variant(&mut self, node: &'ast syn::Variant) {
        if let syn::Fields::Unnamed(fields) = &node.fields
            && fields.unnamed.len() >= 2
        {
            self.found.push(Found {
                line: line(node.ident.span()),
                text: format!("variant `{}` holds {} unnamed fields: name them", node.ident, fields.unnamed.len()),
            });
        }
        visit::visit_variant(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
