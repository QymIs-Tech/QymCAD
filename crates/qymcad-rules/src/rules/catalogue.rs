//! The English catalogue as the rules read it: the folder `qymcad-words` embeds (`include_dir!("$CARGO_MANIFEST_DIR/...")`)
//! and, for every message with a value, the placeholders its words name. The one job owned here is reading the
//! catalogue for the rules; the rule of keys asks which keys exist, the rule of arguments asks what each names.
//!
//! The placeholders of a message are read with `fluent-syntax`, as the words crate reads them, selectors included,
//! and through the messages it references: Fluent hands a message's arguments on to the messages it names, so a
//! placeholder of a referenced message is one the phrase must pass.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

use crate::syntax::embedded_folders;
use crate::{Breach, Place, SourceTree};

/// The crate that embeds the catalogue.
const WORDS_FOLDER: &str = "qymcad-words";

/// The language every key must exist in and whose placeholders every phrase passes.
const SOURCE_LANGUAGE: &str = "en";

/// The messages of the English catalogue: every key with a value, and the placeholders it names.
pub(crate) struct English {
    placeholders: BTreeMap<String, BTreeSet<String>>,
}

impl English {
    /// Whether the catalogue holds the key.
    pub(crate) fn holds(&self, key: &str) -> bool {
        self.placeholders.contains_key(key)
    }

    /// The placeholders the message of `key` names; none for a key the catalogue lacks.
    pub(crate) fn placeholders(&self, key: &str) -> Option<&BTreeSet<String>> {
        self.placeholders.get(key)
    }
}

/// The English catalogue of the tree, or the breach that says why it could not be read.
pub(crate) fn english(tree: &SourceTree) -> Result<English, Breach> {
    let Some(folder) = catalogue_folder(tree) else {
        let words = Path::new("crates").join(WORDS_FOLDER);
        return Err(Breach::new(&words, 0, "no `include_dir!` of the catalogue found in qymcad-words".to_owned()));
    };
    read_language(&folder.join(SOURCE_LANGUAGE))
}

/// The folder `qymcad-words` embeds: the literal of its `include_dir!` call with the crate folder put in.
fn catalogue_folder(tree: &SourceTree) -> Option<PathBuf> {
    let crate_dir = tree.root().join("crates").join(WORDS_FOLDER);
    tree.files()
        .iter()
        .filter(|file| file.crate_name() == WORDS_FOLDER && file.place() == Place::Product)
        .filter_map(|file| file.syntax())
        .find_map(|syntax| {
            embedded_folders(syntax).iter().find_map(|embed| embed.under_crate().map(|folder| crate_dir.join(folder)))
        })
}

/// What one message names: its own placeholders and the messages it references.
#[derive(Default)]
struct Named {
    variables: BTreeSet<String>,
    references: BTreeSet<String>,
}

/// Every message with a value in the `.ftl` files of one language folder, with its placeholders.
fn read_language(folder: &Path) -> Result<English, Breach> {
    let fault = |what: String| Breach::new(folder, 0, what);
    let listing = fs::read_dir(folder).map_err(|error| fault(format!("cannot list the catalogue: {error}")))?;
    let mut named: BTreeMap<String, Named> = BTreeMap::new();
    for entry in listing {
        let path = entry.map_err(|error| fault(format!("cannot list the catalogue: {error}")))?.path();
        if path.extension().is_none_or(|ext| ext != "ftl") {
            continue;
        }
        let text =
            fs::read_to_string(&path).map_err(|error| fault(format!("cannot read {}: {error}", path.display())))?;
        let resource = match fluent_syntax::parser::parse(text.as_str()) {
            Ok(resource) => resource,
            Err(partial) => partial.0,
        };
        for entry in resource.body {
            if let Entry::Message(message) = entry
                && let Some(value) = &message.value
            {
                let mut walked = Named::default();
                walked.pattern(value);
                // the first definition is the one a bundle keeps
                named.entry(message.id.name.to_owned()).or_insert(walked);
            }
        }
    }
    let placeholders = named.keys().map(|key| (key.clone(), reached(&named, key))).collect();
    Ok(English { placeholders })
}

/// The placeholders of `key` and of every message it reaches through references.
fn reached(named: &BTreeMap<String, Named>, key: &str) -> BTreeSet<String> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut open = vec![key];
    let mut out = BTreeSet::new();
    while let Some(next) = open.pop() {
        if !seen.insert(next) {
            continue;
        }
        if let Some(message) = named.get(next) {
            out.extend(message.variables.iter().cloned());
            open.extend(message.references.iter().map(String::as_str));
        }
    }
    out
}

impl Named {
    fn pattern(&mut self, pattern: &Pattern<&str>) {
        for element in &pattern.elements {
            match element {
                PatternElement::TextElement { .. } => {}
                PatternElement::Placeable { expression } => self.expression(expression),
            }
        }
    }

    fn expression(&mut self, expression: &Expression<&str>) {
        match expression {
            Expression::Select { selector, variants } => {
                self.inline(selector);
                for variant in variants {
                    self.pattern(&variant.value);
                }
            }
            Expression::Inline(inline) => self.inline(inline),
        }
    }

    fn inline(&mut self, inline: &InlineExpression<&str>) {
        match inline {
            InlineExpression::VariableReference { id } => {
                self.variables.insert(id.name.to_owned());
            }
            InlineExpression::MessageReference { id, .. } => {
                self.references.insert(id.name.to_owned());
            }
            InlineExpression::FunctionReference { arguments, .. } => {
                for positional in &arguments.positional {
                    self.inline(positional);
                }
                for named in &arguments.named {
                    self.inline(&named.value);
                }
            }
            InlineExpression::Placeable { expression } => self.expression(expression),
            // a term takes only the arguments written at its reference, never the phrase's
            InlineExpression::StringLiteral { .. }
            | InlineExpression::NumberLiteral { .. }
            | InlineExpression::TermReference { .. } => {}
        }
    }
}
