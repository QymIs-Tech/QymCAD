//! Helpers over the syntax tree shared by the rules: the line of a token, the expressions inside a macro call, the
//! `cfg(test)` attributes, the text of a type.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ImplItemFn, Item, Macro, Token};

/// The line of a token, counted from 1.
pub(crate) fn line(span: Span) -> usize {
    span.start().line
}

/// The last name of a macro's path: `key` for `qymcad_phrase::key!`.
pub(crate) fn macro_name(mac: &Macro) -> String {
    mac.path.segments.last().map(|segment| segment.ident.to_string()).unwrap_or_default()
}

/// The expressions of a macro call whose body is a list of expressions separated by commas (`vec!`, `format!`,
/// `assert_eq!`, ...). A body of another shape gives none: `syn` does not see inside macro calls, and a rule that
/// must see a call written inside `vec![...]` walks these.
pub(crate) fn macro_exprs(mac: &Macro) -> Vec<Expr> {
    mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
        .map(|list| list.into_iter().collect())
        .unwrap_or_default()
}

/// Walks into a macro call as far as the rules see: the expressions of its body (a macro nested in them comes back to
/// the visitor's `visit_macro`) and the path of the macro. Every rule's `visit_macro` ends with this.
pub(crate) fn walk_macro<V>(visitor: &mut V, mac: &Macro)
where
    V: for<'any> Visit<'any> + ?Sized,
{
    for expr in macro_exprs(mac) {
        visitor.visit_expr(&expr);
    }
    visit::visit_macro(visitor, mac);
}

/// Whether a token stream names `test` anywhere, at any depth: `test`, `not(test)`, `any(test, feature = "x")`.
pub(crate) fn mentions_test(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == "test",
        TokenTree::Group(group) => mentions_test(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// Whether an attribute makes code depend on the test build: `#[cfg(...test...)]` or `#[cfg_attr(...test..., ...)]`.
pub(crate) fn is_cfg_test(attr: &Attribute) -> bool {
    let is_cfg = attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr");
    is_cfg && attr.meta.require_list().is_ok_and(|list| mentions_test(list.tokens.clone()))
}

/// Whether any attribute of a list makes code depend on the test build.
pub(crate) fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(is_cfg_test)
}

/// Walks an item unless it is built for tests only: a module of tests written inside a product file is test code, as a
/// file of tests is.
pub(crate) fn walk_item_outside_tests<'ast, V: Visit<'ast> + ?Sized>(visitor: &mut V, item: &'ast Item) {
    if !has_cfg_test(item_attrs(item)) {
        visit::visit_item(visitor, item);
    }
}

/// Walks a function of an impl block unless it is built for tests only.
pub(crate) fn walk_impl_fn_outside_tests<'ast, V: Visit<'ast> + ?Sized>(visitor: &mut V, function: &'ast ImplItemFn) {
    if !has_cfg_test(&function.attrs) {
        visit::visit_impl_item_fn(visitor, function);
    }
}

/// The attributes of an item of any kind.
pub(crate) fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(inner) => &inner.attrs,
        Item::Enum(inner) => &inner.attrs,
        Item::ExternCrate(inner) => &inner.attrs,
        Item::Fn(inner) => &inner.attrs,
        Item::ForeignMod(inner) => &inner.attrs,
        Item::Impl(inner) => &inner.attrs,
        Item::Macro(inner) => &inner.attrs,
        Item::Mod(inner) => &inner.attrs,
        Item::Static(inner) => &inner.attrs,
        Item::Struct(inner) => &inner.attrs,
        Item::Trait(inner) => &inner.attrs,
        Item::TraitAlias(inner) => &inner.attrs,
        Item::Type(inner) => &inner.attrs,
        Item::Union(inner) => &inner.attrs,
        Item::Use(inner) => &inner.attrs,
        Item::Verbatim(_) | _ => &[],
    }
}

/// The names of the modules a file declares, without a body, under `#[cfg(test)]`: the files they load are test code.
pub(crate) fn cfg_test_module_names(file: &syn::File) -> Vec<String> {
    file.items
        .iter()
        .filter_map(|item| {
            if let Item::Mod(module) = item
                && module.content.is_none()
                && has_cfg_test(&module.attrs)
            {
                Some(module.ident.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// The text of a type, as rustfmt-free tokens: `& 'a str`, `Vec < f64 >`. Two types with the same text are the same
/// type as far as a reader swapping two arguments can tell.
pub(crate) fn type_text(ty: &syn::Type) -> String {
    ty.to_token_stream().to_string()
}

/// The placeholder `include_dir!` replaces with the folder of the crate.
const MANIFEST_DIR: &str = "$CARGO_MANIFEST_DIR";

/// A folder a source bakes in with `include_dir!`: the literal as written and its line.
pub(crate) struct Embed {
    pub(crate) literal: String,
    pub(crate) line: usize,
}

impl Embed {
    /// The folder below the crate's folder, when the literal starts at it; `/` at either end left out.
    pub(crate) fn under_crate(&self) -> Option<&str> {
        self.literal.strip_prefix(MANIFEST_DIR).map(|rest| rest.trim_matches('/'))
    }
}

/// A place a finder of a rule found in one file: its line and what is wrong there, in one sentence.
pub(crate) struct Found {
    /// The line.
    pub(crate) line: usize,
    /// What is wrong there.
    pub(crate) what: String,
}

/// A visitor of a rule that gathers the places it finds in one file.
pub(crate) trait Finds: for<'ast> Visit<'ast> {
    /// What it found, in the order met.
    fn found(self) -> Vec<Found>;
}

/// THE BREACHES ONE FINDER FINDS IN A TREE: every file `finder_for` gives a finder for (the files the rule judges) is
/// read whole by that finder, and every place it found is a breach of that file; a file that does not parse is passed.
pub(crate) fn breaches_found<F: Finds>(
    tree: &crate::SourceTree,
    finder_for: impl Fn(&crate::SourceFile) -> Option<F>,
) -> Vec<crate::Breach> {
    let mut breaches = Vec::new();
    for file in tree.files() {
        let Some(mut finder) = finder_for(file) else { continue };
        let Some(syntax) = file.syntax() else { continue };
        finder.visit_file(syntax);
        breaches
            .extend(finder.found().into_iter().map(|found| crate::Breach::new(file.path(), found.line, found.what)));
    }
    breaches
}

/// Every folder one file bakes in with `include_dir!`, in the order written, macros looked into.
pub(crate) fn embedded_folders(file: &syn::File) -> Vec<Embed> {
    let mut finder = EmbedFinder { found: Vec::new() };
    finder.visit_file(file);
    finder.found
}

/// Finds the `include_dir!` literals of one file.
struct EmbedFinder {
    found: Vec<Embed>,
}

impl<'ast> Visit<'ast> for EmbedFinder {
    fn visit_macro(&mut self, node: &'ast Macro) {
        if macro_name(node) == "include_dir"
            && let Ok(literal) = node.parse_body::<syn::LitStr>()
        {
            self.found.push(Embed { literal: literal.value(), line: line(literal.span()) });
        }
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
    }
}
