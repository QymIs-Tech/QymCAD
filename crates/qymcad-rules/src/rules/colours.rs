//! No colour of the interface is written as a number outside the scheme. A colour is asked of the scheme by its role,
//! so the light and the dark schemes and a scheme of the person's own repaint every place; a number written in a
//! panel stays the colour of the scheme it was picked under. A colour made from numbers the code read (a pixel of a
//! picture, a value of the scheme passed on) is a conversion and passes: only a literal number as the first argument
//! of a colour constructor is counted.

use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprLit, Lit};

use crate::syntax::{line, macro_exprs};
use crate::{Breach, Place, Reads, Rule, SourceTree};

/// The constructors of a colour of the toolkit.
const CONSTRUCTORS: [&str; 6] = [
    "from_rgb",
    "from_gray",
    "from_rgba_unmultiplied",
    "from_rgba_premultiplied",
    "from_black_alpha",
    "from_white_alpha",
];

/// The crate whose tables are the colours, as numbers by right.
const SCHEME: &str = "qymcad-scheme";

/// Finds the colours written as numbers in one file.
#[derive(Default)]
struct ColourFinder {
    found: Vec<usize>,
}

impl<'ast> Visit<'ast> for ColourFinder {
    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let Expr::Path(path) = &*node.func
            && let Some(last) = path.path.segments.last()
            && CONSTRUCTORS.contains(&last.ident.to_string().as_str())
            && let Some(Expr::Lit(ExprLit { lit: Lit::Int(_) | Lit::Float(_), .. })) = node.args.first()
        {
            self.found.push(line(last.ident.span()));
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }
}

/// No colour constructor takes a literal number outside the scheme.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoColourAsANumber;

impl Rule for NoColourAsANumber {
    fn name(&self) -> &'static str {
        "no colour written as a number"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        let judged = tree.files().iter().filter(|file| file.place() == Place::Product && file.crate_name() != SCHEME);
        for file in judged {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = ColourFinder::default();
            finder.visit_file(syntax);
            let what = || "a colour written as a number: ask the scheme for it by its role".to_owned();
            breaches.extend(finder.found.into_iter().map(|line| Breach::new(file.path(), line, what())));
        }
        breaches
    }
}
