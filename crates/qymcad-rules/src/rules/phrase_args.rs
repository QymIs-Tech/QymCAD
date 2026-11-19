//! Every phrase the code says passes exactly the placeholders its English entry names: a placeholder passed and not
//! named is a number the person never reads, one named and not passed is shown as `{$name}`, and one key said with two
//! sets of arguments reads wrong in one of them.
//!
//! A SITE is a `Phrase::new(key!("..."))` with the `.with("name", ...)` calls chained on it, or a call of a BUILDER
//! (a function taking a `Key` and returning `Phrase::new(key).with(...)` of it) with a `key!` literal. The names a site
//! passes are its own and the builder's; a site passed straight to an ADDER (a function taking a `Phrase` and calling
//! `.with` on it) also gets the adder's. A site the rule sees whole must pass the placeholders of its entry exactly; a
//! site whose arguments may grow where the rule does not follow (bound to a variable, passed to a function that adds
//! arguments the rule cannot read, a name that is not a literal) must pass only names its entry has.
//!
//! What the rule cannot see is listed by [`PhraseArguments::unseen`]: a `key!` whose entry names placeholders and that
//! reaches its phrase through code the rule does not follow (a key chosen by a `match` and turned into a phrase later,
//! a key handed to a function that is no builder), and every site judged in part. The list is for the report; a
//! breach is only what the rule sees.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use syn::visit::{self, Visit};
use syn::{Expr, FnArg, Pat, Type};

use super::catalogue::{English, english};
use crate::syntax::{line, macro_exprs, macro_name};
use crate::{Breach, Place, Reads, Rule, SourceTree};

/// Every phrase passes the placeholders its English entry names, no more, no fewer.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhraseArguments;

impl Rule for PhraseArguments {
    fn name(&self) -> &'static str {
        "phrase arguments"
    }

    fn reads(&self) -> Reads {
        Reads::Syntax
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let english = match english(tree) {
            Ok(english) => english,
            Err(breach) => return vec![breach],
        };
        let found = gather(tree);
        found.sites.iter().filter_map(|site| judge(site, &english)).collect()
    }
}

impl PhraseArguments {
    /// The places the rule cannot judge whole, each with why: a key with placeholders that reaches its phrase through
    /// code the rule does not follow, and a site whose arguments may grow past what the rule reads. For the report of
    /// what the check covers; none of these is a breach.
    #[must_use]
    pub fn unseen(&self, tree: &SourceTree) -> Vec<Breach> {
        let Ok(english) = english(tree) else { return Vec::new() };
        let found = gather(tree);
        let mut out = Vec::new();
        for loose in &found.loose {
            if english.placeholders(&loose.key).is_some_and(|named| !named.is_empty()) {
                out.push(Breach::new(
                    &loose.path,
                    loose.line,
                    format!("key `{}` reaches its phrase through code the rule does not follow", loose.key),
                ));
            }
        }
        for site in &found.sites {
            if let Seen::Part(why) = &site.seen {
                out.push(Breach::new(&site.path, site.line, format!("key `{}`: {why}", site.key)));
            }
        }
        out.sort();
        out
    }
}

/// How much of a site's arguments the rule reads.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    /// Every argument the phrase will carry.
    Whole,
    /// Some: more may be added where the rule does not follow, for this reason.
    Part(String),
}

/// One site of a phrase made from a key literal.
struct Site {
    path: PathBuf,
    line: usize,
    key: String,
    /// The placeholder names passed, in order, repeats kept; none for a name that is not a literal.
    names: Vec<Option<String>>,
    seen: Seen,
}

/// A `key!` literal that is no site's key.
struct Loose {
    path: PathBuf,
    line: usize,
    key: String,
}

/// What the files of the tree hold.
struct Found {
    sites: Vec<Site>,
    loose: Vec<Loose>,
}

/// The breach of one site, if it breaks the rule.
fn judge(site: &Site, english: &English) -> Option<Breach> {
    // a key the catalogue lacks is the rule of keys' to name
    let named = english.placeholders(&site.key)?;
    let mut passed: BTreeSet<&str> = BTreeSet::new();
    let mut twice: BTreeSet<&str> = BTreeSet::new();
    for name in site.names.iter().flatten() {
        if !passed.insert(name.as_str()) {
            twice.insert(name.as_str());
        }
    }
    let named: BTreeSet<&str> = named.iter().map(String::as_str).collect();
    let extra: Vec<&str> = passed.difference(&named).copied().collect();
    let missing: Vec<&str> = named.difference(&passed).copied().collect();
    let mut faults = Vec::new();
    if !twice.is_empty() {
        faults.push(format!("passes {} twice", listed(&twice.into_iter().collect::<Vec<_>>())));
    }
    if !extra.is_empty() {
        faults.push(format!("passes {}, which its English entry does not name", listed(&extra)));
    }
    if site.seen == Seen::Whole && !missing.is_empty() {
        faults.push(format!("does not pass {}, which its English entry names", listed(&missing)));
    }
    if faults.is_empty() {
        return None;
    }
    Some(Breach::new(&site.path, site.line, format!("key `{}` {}", site.key, faults.join("; "))))
}

/// Names as `` `a`, `b` ``.
fn listed(names: &[&str]) -> String {
    names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
}

/// The sites and loose keys of every file of product code.
fn gather(tree: &SourceTree) -> Found {
    let helpers = Helpers::of(tree);
    let mut found = Found { sites: Vec::new(), loose: Vec::new() };
    for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
        let Some(syntax) = file.syntax() else { continue };
        let mut finder = SiteFinder {
            helpers: &helpers,
            krate: file.crate_name(),
            path: file.path(),
            bound: None,
            claimed: BTreeSet::new(),
            found: &mut found,
        };
        finder.visit_file(syntax);
    }
    found
}

/// What a helper function does with the phrase or the key it is given.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Does {
    /// It adds these names.
    Adds(Vec<Option<String>>),
    /// It adds names the rule cannot read (a `mut` phrase changed in branches, two chains with different names).
    Unclear,
}

/// The helpers of the tree by function name: builders take a `Key`, adders take a `Phrase`. A name is looked up in the
/// crate of the call first, then in the whole tree when only one crate has it.
struct Helpers {
    builders: BTreeMap<String, BTreeMap<String, Does>>,
    adders: BTreeMap<String, BTreeMap<String, Does>>,
}

impl Helpers {
    fn of(tree: &SourceTree) -> Helpers {
        let mut helpers = Helpers { builders: BTreeMap::new(), adders: BTreeMap::new() };
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            let Some(syntax) = file.syntax() else { continue };
            let mut finder = HelperFinder { krate: file.crate_name(), helpers: &mut helpers };
            finder.visit_file(syntax);
        }
        helpers
    }

    fn builder(&self, at: HelperAt<'_>) -> Option<&Does> {
        pick(self.builders.get(at.name)?, at.krate)
    }

    fn adder(&self, at: HelperAt<'_>) -> Option<&Does> {
        pick(self.adders.get(at.name)?, at.krate)
    }
}

/// The helper of a name for a call in `krate`: its own crate's, else the only one there is.
fn pick<'h>(by_crate: &'h BTreeMap<String, Does>, krate: &str) -> Option<&'h Does> {
    by_crate.get(krate).or_else(|| match by_crate.values().collect::<Vec<_>>().as_slice() {
        [only] => Some(*only),
        _ => None,
    })
}

/// Records a helper of a crate; a second one of the same name with other names makes it unclear.
fn record(table: &mut BTreeMap<String, BTreeMap<String, Does>>, at: HelperAt<'_>, does: Does) {
    let by_crate = table.entry(at.name.to_owned()).or_default();
    match by_crate.get_mut(at.krate) {
        Some(entry) if *entry != does => *entry = Does::Unclear,
        Some(_) => {}
        None => {
            by_crate.insert(at.krate.to_owned(), does);
        }
    }
}

/// Where a helper stands: its name and its crate.
#[derive(Clone, Copy)]
struct HelperAt<'a> {
    name: &'a str,
    krate: &'a str,
}

/// Finds the builders and adders of one file.
struct HelperFinder<'h> {
    krate: &'h str,
    helpers: &'h mut Helpers,
}

impl<'ast> Visit<'ast> for HelperFinder<'_> {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.function(&node.sig, &node.block);
        visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.function(&node.sig, &node.block);
        visit::visit_impl_item_fn(self, node);
    }

    /// A closure bound to a name whose parameter is given `.with` calls is an adder under that name, as a function
    /// would be: `let schemas = |phrase: Phrase| phrase.with(...)`.
    fn visit_local(&mut self, node: &'ast syn::Local) {
        if let Pat::Ident(binding) = &node.pat
            && let Some(init) = &node.init
            && let Expr::Closure(closure) = strip(&init.expr)
        {
            let name = binding.ident.to_string();
            let at = HelperAt { name: &name, krate: self.krate };
            for input in &closure.inputs {
                let pat = if let Pat::Type(typed) = input { typed.pat.as_ref() } else { input };
                let Pat::Ident(param) = pat else { continue };
                let ident = param.ident.to_string();
                let binding = if param.mutability.is_some() { Binding::Mutable } else { Binding::Plain };
                let mut chains = ChainFinder { root: Root::Ident(&ident), names: Vec::new() };
                chains.visit_expr(&closure.body);
                if let Some(does) = agreed(chains.names, binding) {
                    record(&mut self.helpers.adders, at, does);
                }
            }
        }
        visit::visit_local(self, node);
    }
}

impl HelperFinder<'_> {
    /// A function taking a `Key` that makes a phrase of it is a builder; one taking a `Phrase` that calls `.with` on
    /// it is an adder.
    fn function(&mut self, sig: &syn::Signature, block: &syn::Block) {
        let name = sig.ident.to_string();
        let at = HelperAt { name: &name, krate: self.krate };
        for input in &sig.inputs {
            let FnArg::Typed(typed) = input else { continue };
            let Pat::Ident(param) = typed.pat.as_ref() else { continue };
            let ident = param.ident.to_string();
            let binding = if param.mutability.is_some() { Binding::Mutable } else { Binding::Plain };
            match type_name(&typed.ty).as_deref() {
                Some("Key") => {
                    let mut chains = ChainFinder { root: Root::NewOf(&ident), names: Vec::new() };
                    chains.visit_block(block);
                    if let Some(does) = agreed(chains.names, binding) {
                        record(&mut self.helpers.builders, at, does);
                    }
                }
                Some("Phrase") => {
                    let mut chains = ChainFinder { root: Root::Ident(&ident), names: Vec::new() };
                    chains.visit_block(block);
                    if let Some(does) = agreed(chains.names, binding) {
                        record(&mut self.helpers.adders, at, does);
                    }
                }
                Some(_) | None => {}
            }
        }
    }
}

/// What the chains on a parameter add: none when there is no chain, unclear when two chains differ or the parameter
/// is `mut` (it may be given names in branches).
fn agreed(chains: Vec<Vec<Option<String>>>, binding: Binding) -> Option<Does> {
    let sets: BTreeSet<BTreeSet<Option<String>>> =
        chains.into_iter().map(|names| names.into_iter().collect()).collect();
    let first = sets.first()?;
    if sets.len() > 1 || binding == Binding::Mutable {
        return Some(Does::Unclear);
    }
    Some(Does::Adds(first.iter().cloned().collect()))
}

/// How a parameter is bound.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    /// Plainly: what the body adds to it is in the chains on it.
    Plain,
    /// `mut`: it may be given names in branches.
    Mutable,
}

/// The last name of a type path: `Phrase` for `qymcad_phrase::Phrase` and `&Phrase`.
fn type_name(ty: &Type) -> Option<String> {
    if let Type::Reference(reference) = ty {
        return type_name(&reference.elem);
    }
    let Type::Path(path) = ty else { return None };
    path.path.segments.last().map(|segment| segment.ident.to_string())
}

/// What a chain of `.with` calls in a helper starts from.
#[derive(Clone, Copy)]
enum Root<'a> {
    /// `Phrase::new(<param>)`.
    NewOf(&'a str),
    /// The parameter itself.
    Ident(&'a str),
}

/// Collects the names of every chain from a root inside a body.
struct ChainFinder<'a> {
    root: Root<'a>,
    names: Vec<Vec<Option<String>>>,
}

impl<'ast> Visit<'ast> for ChainFinder<'_> {
    fn visit_expr(&mut self, node: &'ast Expr) {
        let chain = unwind(node);
        let rooted = match self.root {
            Root::NewOf(param) => new_of(chain.root).is_some_and(|arg| is_ident(arg, param)),
            Root::Ident(param) => is_ident(chain.root, param),
        };
        if rooted && !chain.withs.is_empty() {
            self.names.push(chain.names());
            for value in chain.values() {
                self.visit_expr(value);
            }
            return;
        }
        if rooted && matches!(self.root, Root::NewOf(_)) {
            self.names.push(Vec::new());
            return;
        }
        visit::visit_expr(self, node);
    }
}

/// A chain of `.with(name, value)` calls and the expression it starts from.
struct Chain<'a> {
    root: &'a Expr,
    /// The `.with` calls, the first applied first.
    withs: Vec<&'a syn::ExprMethodCall>,
}

impl<'a> Chain<'a> {
    /// The names passed, in order; none for a name that is not a string literal.
    fn names(&self) -> Vec<Option<String>> {
        self.withs.iter().map(|with| with.args.first().and_then(literal)).collect()
    }

    /// The values passed, to walk for sites nested inside them.
    fn values(&self) -> Vec<&'a Expr> {
        self.withs.iter().flat_map(|with| with.args.iter()).collect()
    }
}

/// The chain of `.with` calls an expression ends with.
fn unwind(expr: &Expr) -> Chain<'_> {
    let mut withs = Vec::new();
    let mut at = strip(expr);
    while let Expr::MethodCall(call) = at
        && call.method == "with"
        && call.args.len() == 2
    {
        withs.push(call);
        at = strip(&call.receiver);
    }
    withs.reverse();
    Chain { root: at, withs }
}

/// The expression inside parentheses.
fn strip(expr: &Expr) -> &Expr {
    if let Expr::Paren(inner) = expr {
        strip(&inner.expr)
    } else if let Expr::Group(inner) = expr {
        strip(&inner.expr)
    } else {
        expr
    }
}

/// The text of a string literal.
fn literal(expr: &Expr) -> Option<String> {
    let Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }) = strip(expr) else { return None };
    Some(text.value())
}

/// Whether an expression is the plain name `ident`.
fn is_ident(expr: &Expr, ident: &str) -> bool {
    matches!(strip(expr), Expr::Path(path) if path.qself.is_none() && path.path.is_ident(ident))
}

/// The argument of a `Phrase::new(...)` call.
fn new_of(expr: &Expr) -> Option<&Expr> {
    let Expr::Call(call) = strip(expr) else { return None };
    let Expr::Path(func) = strip(&call.func) else { return None };
    let names: Vec<String> = func.path.segments.iter().map(|segment| segment.ident.to_string()).collect();
    let is_new = names.ends_with(&["Phrase".to_owned(), "new".to_owned()]);
    match call.args.iter().collect::<Vec<_>>().as_slice() {
        [arg] if is_new => Some(*arg),
        _ => None,
    }
}

/// The literal of a `key!("...")` expression, with its line.
fn key_literal(expr: &Expr) -> Option<KeyAt> {
    let Expr::Macro(mac) = strip(expr) else { return None };
    if macro_name(&mac.mac) != "key" {
        return None;
    }
    let literal = mac.mac.parse_body::<syn::LitStr>().ok()?;
    Some(KeyAt { key: literal.value(), line: line(literal.span()) })
}

/// A key literal and its line.
struct KeyAt {
    key: String,
    line: usize,
}

/// The name a call is made by: the last segment of a path, or the method.
fn callee(expr: &Expr) -> Option<String> {
    let expr = strip(expr);
    if let Expr::MethodCall(call) = expr {
        return Some(call.method.to_string());
    }
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = strip(&call.func) else { return None };
    path.path.segments.last().map(|segment| segment.ident.to_string())
}

/// The arguments of a call or a method call.
fn call_args(expr: &Expr) -> Vec<&Expr> {
    let expr = strip(expr);
    if let Expr::Call(call) = expr {
        call.args.iter().collect()
    } else if let Expr::MethodCall(call) = expr {
        call.args.iter().collect()
    } else {
        Vec::new()
    }
}

/// The names a site gets besides its own chain: from the chain it stands in, the adder it is passed to, the later
/// chains on the variable it is bound to.
#[derive(Clone, Debug)]
enum Extra {
    /// These names.
    Adds(Vec<Option<String>>),
    /// Names the rule cannot read, for this reason.
    Unknown(String),
}

impl Extra {
    /// No names.
    fn none() -> Extra {
        Extra::Adds(Vec::new())
    }

    /// These names and `more`.
    fn and(&self, more: Vec<Option<String>>) -> Extra {
        match self {
            Extra::Adds(names) => Extra::Adds(names.iter().cloned().chain(more).collect()),
            Extra::Unknown(why) => Extra::Unknown(why.clone()),
        }
    }

    /// These names and what a helper adds.
    fn and_does(&self, does: &Does, why: impl FnOnce() -> String) -> Extra {
        match does {
            Does::Adds(names) => self.and(names.clone()),
            Does::Unclear => Extra::Unknown(why()),
        }
    }
}

/// A site found, with the names it gets.
struct SiteFound<'e> {
    /// The expression the phrase is made by: `Phrase::new(key!(..))` or the builder's call.
    root: &'e Expr,
    key: KeyAt,
    extra: Extra,
}

/// The address of an expression, to know a site already recorded when the walk reaches it again.
fn address(expr: &Expr) -> usize {
    std::ptr::from_ref(expr).addr()
}

/// The expressions an expression gives its value by: itself, or the last expression of each branch of an `if`, a
/// `match` or a block.
fn tails(expr: &Expr) -> Vec<&Expr> {
    let expr = strip(expr);
    if let Expr::If(branch) = expr {
        let mut out = block_tails(&branch.then_branch);
        if let Some((_, other)) = &branch.else_branch {
            out.extend(tails(other));
        }
        out
    } else if let Expr::Match(choice) = expr {
        choice.arms.iter().flat_map(|arm| tails(&arm.body)).collect()
    } else if let Expr::Block(block) = expr {
        block_tails(&block.block)
    } else {
        vec![expr]
    }
}

/// Whether an expression gives its value by branches or a block: an `if`, a `match`, a block.
fn forks(expr: &Expr) -> bool {
    matches!(strip(expr), Expr::If(_) | Expr::Match(_) | Expr::Block(_))
}

/// The last expression of a block, when it gives the block's value.
fn block_tails(block: &syn::Block) -> Vec<&Expr> {
    match block.stmts.last() {
        Some(syn::Stmt::Expr(expr, None)) => tails(expr),
        _ => Vec::new(),
    }
}

/// Finds the sites of one file.
struct SiteFinder<'f> {
    helpers: &'f Helpers,
    krate: &'f str,
    path: &'f Path,
    /// The names the value of the `let` about to be visited gets from the chains on its variable.
    bound: Option<Extra>,
    /// The roots of the sites recorded, by address.
    claimed: BTreeSet<usize>,
    found: &'f mut Found,
}

impl<'e> SiteFinder<'_> {
    /// The key of a site root: `Phrase::new(key!(..))`, or a builder's call with a `key!` literal and the names the
    /// builder adds.
    fn root_key(&self, root: &'e Expr) -> Option<RootKey> {
        if let Some(key) = new_of(root).and_then(key_literal) {
            return Some(RootKey { key, adds: Does::Adds(Vec::new()) });
        }
        let name = callee(root)?;
        let key = call_args(root).into_iter().find_map(key_literal)?;
        let does = self.helpers.builder(HelperAt { name: &name, krate: self.krate })?;
        Some(RootKey { key, adds: does.clone() })
    }

    /// Every site whose phrase `expr` gives as its value, each with the names it gets on the way: the chain on it, the
    /// branches it stands in, the adders it is passed to.
    fn collect(&self, expr: &'e Expr, extra: &Extra, out: &mut Vec<SiteFound<'e>>) {
        let chain = unwind(expr);
        let extra = extra.and(chain.names());
        if let Some(RootKey { key, adds }) = self.root_key(chain.root) {
            let name = callee(chain.root).unwrap_or_default();
            let extra = extra.and_does(&adds, || format!("made by `{name}`, which adds names the rule cannot read"));
            out.push(SiteFound { root: chain.root, key, extra });
            return;
        }
        if forks(chain.root) {
            for tail in tails(chain.root) {
                if address(tail) != address(chain.root) {
                    self.collect(tail, &extra, out);
                }
            }
            return;
        }
        // a call of an adder: the sites passed to it get its names
        let Some(name) = callee(chain.root) else { return };
        let Some(does) = self.helpers.adder(HelperAt { name: &name, krate: self.krate }) else { return };
        let extra = extra.and_does(does, || format!("passed to `{name}`, which adds names the rule cannot read"));
        for arg in call_args(chain.root) {
            self.collect(arg, &extra, out);
        }
    }

    /// Records a site found.
    fn record(&mut self, found: SiteFound<'_>) {
        self.claimed.insert(address(found.root));
        let KeyAt { key, line } = found.key;
        let site = match found.extra {
            Extra::Adds(names) => {
                let seen = if names.iter().all(Option::is_some) {
                    Seen::Whole
                } else {
                    Seen::Part("a name passed is not a literal".to_owned())
                };
                Site { path: self.path.to_path_buf(), line, key, names, seen }
            }
            Extra::Unknown(why) => {
                Site { path: self.path.to_path_buf(), line, key, names: Vec::new(), seen: Seen::Part(why) }
            }
        };
        self.found.sites.push(site);
    }

    /// The names the chains on a variable add after its `let`, in the statements that follow it.
    fn later(rest: &[syn::Stmt], local: &syn::Local) -> Extra {
        let Pat::Ident(binding) = &local.pat else {
            return Extra::Unknown("bound to a pattern: names may be added later".to_owned());
        };
        if binding.mutability.is_some() {
            return Extra::Unknown("bound to a mutable variable: names may be added later".to_owned());
        }
        let ident = binding.ident.to_string();
        let mut chains = ChainFinder { root: Root::Ident(&ident), names: Vec::new() };
        for stmt in rest {
            chains.visit_stmt(stmt);
        }
        match agreed(chains.names, Binding::Plain) {
            None => Extra::none(),
            Some(Does::Adds(names)) => Extra::Adds(names),
            Some(Does::Unclear) => {
                Extra::Unknown("the variable is given different names in different places".to_owned())
            }
        }
    }
}

/// The key of a site root and what its builder adds.
struct RootKey {
    key: KeyAt,
    adds: Does,
}

impl<'ast> Visit<'ast> for SiteFinder<'_> {
    fn visit_expr(&mut self, node: &'ast Expr) {
        let extra = self.bound.take().unwrap_or_else(Extra::none);
        let mut found = Vec::new();
        self.collect(node, &extra, &mut found);
        for site in found {
            if !self.claimed.contains(&address(site.root)) {
                self.record(site);
            }
        }
        if self.claimed.contains(&address(node)) {
            // the root of a site: walk only what its builder is given besides the key
            for arg in call_args(node).into_iter().filter(|arg| key_literal(arg).is_none()) {
                self.visit_expr(arg);
            }
            return;
        }
        visit::visit_expr(self, node);
    }

    fn visit_block(&mut self, node: &'ast syn::Block) {
        for (place, stmt) in node.stmts.iter().enumerate() {
            let syn::Stmt::Local(local) = stmt else {
                self.visit_stmt(stmt);
                continue;
            };
            let Some(init) = &local.init else { continue };
            self.bound = Some(SiteFinder::later(node.stmts.get(place + 1..).unwrap_or_default(), local));
            self.visit_expr(&init.expr);
            self.bound = None;
            if let Some((_, diverge)) = &init.diverge {
                self.visit_expr(diverge);
            }
        }
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if macro_name(node) == "key"
            && let Ok(literal) = node.parse_body::<syn::LitStr>()
        {
            self.found.loose.push(Loose {
                path: self.path.to_path_buf(),
                line: line(literal.span()),
                key: literal.value(),
            });
        }
        // the expressions of a macro are parsed afresh and dropped after the walk: their addresses are forgotten with
        // them, so a later expression at the same address is not taken for a site recorded here
        let claimed = self.claimed.clone();
        for expr in macro_exprs(node) {
            self.visit_expr(&expr);
        }
        self.claimed = claimed;
        visit::visit_macro(self, node);
    }
}
