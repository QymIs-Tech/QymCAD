//! No tuple types: a group of values that travels together is a struct with named fields, so the reader never counts
//! commas. A tuple type is refused wherever a type is written - signatures, fields, generics, aliases, returns, the
//! annotation of a `let`. A struct or an enum variant of two or more unnamed fields (`struct Pair(u8, u8)`, a variant
//! `Pair(u8, u8)`) is the same group with its places unnamed and is refused too; one unnamed field is a newtype and
//! names itself. A tuple pattern and a tuple
//! expression are not types and stay free; the unit type `()` is no group and stays free too.

use syn::visit::{self, Visit};

use crate::syntax::{Finds, Found, breaches_found, line, type_text, walk_macro};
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
        breaches_found(tree, |file| {
            (file.place() != Place::Build && !allowed(&EXEMPT, file.path())).then(|| Finder { found: Vec::new() })
        })
    }
}

struct Finder {
    found: Vec<Found>,
}

impl Finds for Finder {
    fn found(self) -> Vec<Found> {
        self.found
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_type_tuple(&mut self, node: &'ast syn::TypeTuple) {
        if !node.elems.is_empty() {
            let text = type_text(&syn::Type::Tuple(node.clone()));
            self.found.push(Found {
                line: line(node.paren_token.span.open()),
                what: format!("tuple type `{text}`: name its places with a struct"),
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
                what: format!("struct `{}` holds {} unnamed fields: name them", node.ident, fields.unnamed.len()),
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
                what: format!("variant `{}` holds {} unnamed fields: name them", node.ident, fields.unnamed.len()),
            });
        }
        visit::visit_variant(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        walk_macro(self, node);
    }
}
