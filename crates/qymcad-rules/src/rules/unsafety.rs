//! `unsafe` in its place: only the kernel bridge calls foreign code, so `unsafe` appears only in the bridge and ffi
//! modules of `qymcad-occt`, and every `unsafe` block says on the line before, in a `// SAFETY:` comment, why the
//! call holds. This rule reads comments, because the comment is its subject.

use proc_macro2::Span;
use syn::visit::{self, Visit};

use crate::syntax::{line, macro_exprs};
use crate::{Allowed, Breach, Reads, Reason, Rule, SourceTree, allowed};

/// The comment that must stand before an `unsafe` block.
const SAFETY_MARK: &str = "// SAFETY:";

/// The modules allowed to hold `unsafe`.
const EXEMPT: [Allowed; 2] = [
    Allowed {
        path: "crates/qymcad-occt/src/bridge",
        why: Reason("the safe wrappers over the kernel's C entries live here"),
    },
    Allowed { path: "crates/qymcad-occt/src/ffi", why: Reason("the declarations of the kernel's C entries live here") },
];

/// `unsafe` only in the bridge and ffi modules of `qymcad-occt`; every `unsafe` block with a `// SAFETY:` comment on
/// the line before.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsafeInItsPlace;

impl Rule for UnsafeInItsPlace {
    fn name(&self) -> &'static str {
        "unsafe in its place"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files() {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = Finder { found: Vec::new() };
            finder.visit_file(syntax);
            let lines: Vec<&str> = file.text().lines().collect();
            let in_place = allowed(&EXEMPT, file.path());
            for found in finder.found {
                if !in_place {
                    breaches.push(Breach::new(
                        file.path(),
                        found.line,
                        format!("`unsafe` {} outside the bridge and ffi modules of qymcad-occt", found.what.noun()),
                    ));
                }
                if found.what == What::Block && !safety_comment_before(&lines, found.line) {
                    breaches.push(Breach::new(
                        file.path(),
                        found.line,
                        format!("`unsafe` block without a `{SAFETY_MARK}` comment on the line before"),
                    ));
                }
            }
        }
        breaches
    }
}

/// Whether the comment lines right above a line carry the safety mark. A comment of several lines counts when any of
/// its lines starts with the mark.
fn safety_comment_before(lines: &[&str], at: usize) -> bool {
    let mut index = at.saturating_sub(1);
    while index > 0 {
        let Some(text) = lines.get(index - 1).map(|text| text.trim_start()) else { return false };
        if !text.starts_with("//") {
            return false;
        }
        if text.starts_with(SAFETY_MARK) {
            return true;
        }
        index -= 1;
    }
    false
}

/// What carries the `unsafe` word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Block,
    Function,
    Impl,
    Trait,
    ExternBlock,
}

impl What {
    fn noun(self) -> &'static str {
        match self {
            What::Block => "block",
            What::Function => "function",
            What::Impl => "impl",
            What::Trait => "trait",
            What::ExternBlock => "extern block",
        }
    }
}

struct Found {
    line: usize,
    what: What,
}

struct Finder {
    found: Vec<Found>,
}

impl Finder {
    fn note(&mut self, span: Option<Span>, what: What) {
        if let Some(span) = span {
            self.found.push(Found { line: line(span), what });
        }
    }
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_expr_unsafe(&mut self, node: &'ast syn::ExprUnsafe) {
        self.note(Some(node.unsafe_token.span), What::Block);
        visit::visit_expr_unsafe(self, node);
    }

    fn visit_signature(&mut self, node: &'ast syn::Signature) {
        self.note(node.unsafety.map(|token| token.span), What::Function);
        visit::visit_signature(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        self.note(node.unsafety.map(|token| token.span), What::Impl);
        visit::visit_item_impl(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        self.note(node.unsafety.map(|token| token.span), What::Trait);
        visit::visit_item_trait(self, node);
    }

    fn visit_item_foreign_mod(&mut self, node: &'ast syn::ItemForeignMod) {
        self.note(node.unsafety.map(|token| token.span), What::ExternBlock);
        visit::visit_item_foreign_mod(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        visit::visit_macro(self, node);
    }
}
