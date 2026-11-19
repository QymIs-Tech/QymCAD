//! No dead key: every message of the English catalogue is named by some product code, or reached from another
//! message. A key nobody names is a sentence translated into every language and never shown.
//!
//! A key is named when product code holds it as a string literal, or spells it from a literal prefix
//! (`"error-op-failed-{}"`, `"role-"` joined to a name), or another message of the catalogue references it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use qymcad_rules::{Place, SourceTree};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("the workspace root exists")
}

/// The keys of a catalogue folder and the keys its messages reference.
struct Catalogue {
    keys: BTreeSet<String>,
    referenced: BTreeSet<String>,
}

fn read_catalogue(folder: &Path) -> Catalogue {
    let mut catalogue = Catalogue { keys: BTreeSet::new(), referenced: BTreeSet::new() };
    for entry in fs::read_dir(folder).expect("the catalogue folder lists") {
        let path = entry.expect("an entry of the catalogue").path();
        if path.extension().is_none_or(|ext| ext != "ftl") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("a catalogue file reads");
        let resource = match fluent_syntax::parser::parse(text.as_str()) {
            Ok(resource) => resource,
            Err(partial) => partial.0,
        };
        for entry in resource.body {
            if let Entry::Message(message) = entry {
                catalogue.keys.insert(message.id.name.to_owned());
                if let Some(value) = &message.value {
                    pattern_refs(value, &mut catalogue.referenced);
                }
                for attribute in &message.attributes {
                    pattern_refs(&attribute.value, &mut catalogue.referenced);
                }
            }
        }
    }
    catalogue
}

fn pattern_refs(pattern: &Pattern<&str>, out: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_refs(expression, out);
        }
    }
}

fn expression_refs(expression: &Expression<&str>, out: &mut BTreeSet<String>) {
    match expression {
        Expression::Select { selector, variants } => {
            inline_refs(selector, out);
            for variant in variants {
                pattern_refs(&variant.value, out);
            }
        }
        Expression::Inline(inline) => inline_refs(inline, out),
    }
}

fn inline_refs(inline: &InlineExpression<&str>, out: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::MessageReference { id, .. } => {
            out.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for positional in &arguments.positional {
                inline_refs(positional, out);
            }
            for named in &arguments.named {
                inline_refs(&named.value, out);
            }
        }
        InlineExpression::Placeable { expression } => expression_refs(expression, out),
        InlineExpression::StringLiteral { .. }
        | InlineExpression::NumberLiteral { .. }
        | InlineExpression::TermReference { .. }
        | InlineExpression::VariableReference { .. } => {}
    }
}

/// What product code names: whole literals and the prefixes keys are spelled from.
#[derive(Default)]
struct Named {
    literals: BTreeSet<String>,
    prefixes: BTreeSet<String>,
    suffixes: BTreeSet<String>,
}

impl Named {
    fn holds(&self, key: &str) -> bool {
        self.literals.contains(key)
            || self.prefixes.iter().any(|prefix| key.starts_with(prefix.as_str()))
            || self
                .suffixes
                .iter()
                .any(|suffix| key.strip_suffix(suffix.as_str()).is_some_and(|stem| self.literals.contains(stem)))
    }

    /// Reads every string literal of a source text. The run of key letters before a `#` (a key carrying its
    /// argument, `"io-file-create#{path}"`) or a `{` is a key; such a run ending in `-` is a prefix keys are spelled
    /// from; `"{key}-hint"` is a suffix spelled onto a named key.
    fn read(&mut self, text: &str) {
        let mut rest = text;
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            let Some(end) = after.find(['"', '\n']) else { break };
            let literal = &after[..end];
            self.literals.insert(literal.to_owned());
            let head = literal.split(['{', '#']).next().unwrap_or_default();
            if head.len() > 1 && is_key_letters(head) {
                if head.ends_with('-') {
                    self.prefixes.insert(head.to_owned());
                } else {
                    self.literals.insert(head.to_owned());
                }
            }
            if let Some(tail) = literal.strip_prefix('{').and_then(|open| open.split_once('}')).map(|split| split.1)
                && tail.len() > 1
                && tail.starts_with('-')
                && is_key_letters(tail)
            {
                self.suffixes.insert(tail.to_owned());
            }
            rest = &after[end + 1..];
        }
    }
}

fn is_key_letters(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn named_by(roots: &[PathBuf]) -> Named {
    let mut named = Named::default();
    for root in roots {
        if !root.join("crates").is_dir() {
            continue;
        }
        let tree = SourceTree::load(root).expect("a source tree reads");
        for file in tree.files().iter().filter(|file| file.place() == Place::Product) {
            named.read(file.text());
        }
    }
    named
}

/// The keys of the catalogue no tree names and no message references.
fn dead_keys(catalogue: &Path, roots: &[PathBuf]) -> Vec<String> {
    let catalogue = read_catalogue(catalogue);
    let named = named_by(roots);
    catalogue
        .keys
        .iter()
        .filter(|key| !named.holds(key) && !catalogue.referenced.contains(key.as_str()))
        .cloned()
        .collect()
}

#[test]
fn every_key_of_the_english_catalogue_is_named_by_product_code_or_another_message() {
    let root = workspace_root();
    let dead = dead_keys(&root.join("i18n").join("en"), std::slice::from_ref(&root));
    assert!(dead.is_empty(), "{} key(s) no code names and no message references: {dead:?}", dead.len());
}

#[test]
fn the_dead_key_finder_names_exactly_the_key_nobody_names() {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dead-keys");
    let _ = fs::remove_dir_all(&scratch);
    let catalogue = scratch.join("i18n").join("en");
    let src = scratch.join("crates").join("qymcad-probe").join("src");
    fs::create_dir_all(&catalogue).expect("the scratch catalogue folder");
    fs::create_dir_all(&src).expect("the scratch source folder");
    fs::write(scratch.join("crates").join("qymcad-probe").join("Cargo.toml"), "[package]\nname = \"qymcad-probe\"\n")
        .expect("a manifest");
    fs::write(
        catalogue.join("main.ftl"),
        "said-whole = Whole\nspelled-alpha = Alpha\nspelled-beta = Beta\nformat-one = One\n\
         referenced = Inner\nholder = { referenced } outer\nnobody = Never shown\n\
         carried = With { $what }\nholder-hint = Hint\nonly-tested = Tested\n",
    )
    .expect("a catalogue file");
    fs::write(
        src.join("lib.rs"),
        "fn a() { key!(\"said-whole\"); }\nfn b(n: &str) { spell(\"spelled-\", n); }\n\
         fn c(n: &str) { format!(\"format-{n}\"); }\nfn d() { key!(\"holder\"); }\n\
         fn e(w: &str) { format!(\"carried#{w}\"); }\nfn f(why: &str) { format!(\"{why}-hint\"); }\n\
         #[cfg(test)]\nmod tests;\n",
    )
    .expect("a source file");
    fs::write(src.join("tests.rs"), "fn t() { key!(\"only-tested\"); }\n").expect("a test module");
    let dead = dead_keys(&catalogue, &[scratch]);
    assert_eq!(dead, vec!["nobody".to_owned(), "only-tested".to_owned()]);
}
