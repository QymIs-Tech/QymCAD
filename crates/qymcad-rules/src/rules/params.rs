//! Named parameters: a switch is an enum with named variants, never a `bool` parameter of a public function; two
//! neighbouring parameters of one type swap and still compile, so they are refused; past five parameters the group is
//! a record. The receiver `self` is not counted.

use syn::visit::{self, Visit};
use syn::{FnArg, Signature, Type, Visibility};

use crate::syntax::{line, macro_exprs, type_text};
use crate::{Allowed, Breach, Place, Reads, Reason, Rule, SourceTree, allowed};

/// The files whose signatures are not ours to name.
const EXEMPT: [Allowed; 2] = [
    Allowed {
        path: "crates/qymcad-curve2/src/text.rs",
        why: Reason(
            "the methods of the external trait `ttf_parser::OutlineBuilder`: its signatures are set by that crate",
        ),
    },
    Allowed {
        path: "crates/qymcad-curve2/src/text/flat.rs",
        why: Reason(
            "the methods of the external trait `ttf_parser::OutlineBuilder`: its signatures are set by that crate",
        ),
    },
];

/// The most parameters a function takes, the receiver not counted.
const MOST_PARAMETERS: usize = 5;

/// No `bool` parameter of a `pub` or `pub(crate)` function, no two neighbouring parameters of one type, at most five
/// parameters; in `src/` and `tests/`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NamedParameters;

impl Rule for NamedParameters {
    fn name(&self) -> &'static str {
        "named parameters"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() != Place::Build && !allowed(&EXEMPT, file.path())) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = Finder { found: Vec::new(), in_public_trait: Public::No };
            finder.visit_file(syntax);
            breaches.extend(finder.found.into_iter().map(|found| Breach::new(file.path(), found.line, found.what)));
        }
        breaches
    }
}

/// Whether a function is seen from outside its module.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Public {
    Yes,
    No,
}

fn public(vis: &Visibility) -> Public {
    match vis {
        Visibility::Public(_) => Public::Yes,
        Visibility::Restricted(restricted) if restricted.path.is_ident("crate") => Public::Yes,
        Visibility::Restricted(_) | Visibility::Inherited => Public::No,
    }
}

struct Found {
    line: usize,
    what: String,
}

struct Finder {
    found: Vec<Found>,
    in_public_trait: Public,
}

impl Finder {
    fn signature(&mut self, sig: &Signature, visibility: Public) {
        let name = sig.ident.to_string();
        let typed: Vec<&syn::PatType> = sig
            .inputs
            .iter()
            .filter_map(|arg| match arg {
                FnArg::Typed(typed) => Some(typed),
                FnArg::Receiver(_) => None,
            })
            .collect();
        if typed.len() > MOST_PARAMETERS {
            self.found.push(Found {
                line: line(sig.ident.span()),
                what: format!(
                    "fn `{name}` takes {} parameters, more than {MOST_PARAMETERS}: make a record",
                    typed.len()
                ),
            });
        }
        if visibility == Public::Yes {
            for arg in &typed {
                if is_bool(&arg.ty) {
                    self.found.push(Found {
                        line: line(arg.colon_token.span),
                        what: format!(
                            "public fn `{name}` takes a `bool` parameter: make it an enum with named variants"
                        ),
                    });
                }
            }
        }
        for pair in typed.windows(2) {
            let [first, second] = pair else { continue };
            let text = type_text(&first.ty);
            if text == type_text(&second.ty) {
                self.found.push(Found {
                    line: line(second.colon_token.span),
                    what: format!(
                        "fn `{name}` takes two neighbouring parameters of type `{text}`: they swap and still compile"
                    ),
                });
            }
        }
    }
}

fn is_bool(ty: &Type) -> bool {
    match ty {
        Type::Path(path) => path.qself.is_none() && path.path.is_ident("bool"),
        Type::Reference(reference) => is_bool(&reference.elem),
        Type::Paren(paren) => is_bool(&paren.elem),
        Type::Group(group) => is_bool(&group.elem),
        Type::Array(_)
        | Type::BareFn(_)
        | Type::ImplTrait(_)
        | Type::Infer(_)
        | Type::Macro(_)
        | Type::Never(_)
        | Type::Ptr(_)
        | Type::Slice(_)
        | Type::TraitObject(_)
        | Type::Tuple(_)
        | Type::Verbatim(_)
        | _ => false,
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.signature(&node.sig, public(&node.vis));
        visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.signature(&node.sig, public(&node.vis));
        visit::visit_impl_item_fn(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        let outer = self.in_public_trait;
        self.in_public_trait = public(&node.vis);
        visit::visit_item_trait(self, node);
        self.in_public_trait = outer;
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.signature(&node.sig, self.in_public_trait);
        visit::visit_trait_item_fn(self, node);
    }

    fn visit_foreign_item_fn(&mut self, node: &'ast syn::ForeignItemFn) {
        self.signature(&node.sig, public(&node.vis));
        visit::visit_foreign_item_fn(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
