//! No string literal of working code holds Russian: the words on screen come from the catalogue in every language. A
//! file whose literals are input fed to the program on purpose is exempt with its reason.

use syn::LitStr;
use syn::visit::Visit;

use crate::syntax::{line, macro_exprs};
use crate::{Allowed, Breach, Place, Reads, Reason, Rule, SourceTree, allowed};

/// The files whose Cyrillic is input fed to the program, not words it shows.
const EXEMPT: [Allowed; 2] = [
    Allowed {
        path: "crates/qymcad-sketch/src/draw/contracts.rs",
        why: Reason("the contract of the text tool feeds a word of another alphabet to its field"),
    },
    Allowed {
        path: "crates/qymcad-harness/src/chains/mod.rs",
        why: Reason("a number field of the chains is fed letters of another script and must refuse them"),
    },
];

/// Whether a text holds a letter of the Cyrillic block.
fn has_cyrillic(text: &str) -> bool {
    text.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c))
}

/// Finds the string literals of one file that hold Cyrillic.
#[derive(Default)]
struct CyrillicFinder {
    lines: Vec<usize>,
}

impl<'ast> Visit<'ast> for CyrillicFinder {
    fn visit_lit_str(&mut self, node: &'ast LitStr) {
        if has_cyrillic(&node.value()) {
            self.lines.push(line(node.span()));
        }
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }
}

/// No string literal of working code holds Russian: the words on screen come from the catalogue in every language.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRussianLiterals;

impl Rule for NoRussianLiterals {
    fn name(&self) -> &'static str {
        "no Russian literal in working code"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for file in tree.files().iter().filter(|file| file.place() == Place::Product && !allowed(&EXEMPT, file.path()))
        {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = CyrillicFinder::default();
            finder.visit_file(syntax);
            let what = || "a Russian literal in working code: say it through the catalogue".to_owned();
            breaches.extend(finder.lines.into_iter().map(|line| Breach::new(file.path(), line, what())));
        }
        breaches
    }
}
