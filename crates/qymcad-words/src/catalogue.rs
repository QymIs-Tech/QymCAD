//! The catalogue: every language of the repository's `i18n/` folder, parsed once into Fluent bundles, with the list
//! of its entries for the checks. The one job owned here is reading Fluent files; [`crate::Words`] only asks it.
//!
//! The rules of reading, each closing a way of spoiling the words:
//! - the list of languages is the list of folders that parse as a language tag and hold at least one message, so a
//!   language added as a folder is in every menu without an edit of code;
//! - a broken file keeps what parsed (Fluent recovers per entry): a translation with one typo must not take the whole
//!   language away, and the rest falls back to English;
//! - every fault met while reading is a [`CatalogueProblem`], never a print: the contract test asks for none.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use fluent_syntax::ast;
use include_dir::{Dir, include_dir};
use qymcad_phrase::{LanguageChoice, LanguageCode, MessageKey, PluginId};
use unic_langid::LanguageIdentifier;

use crate::{LanguageEntry, SystemLocale};

/// The catalogue of the repository, read from the source tree at build time. The folder is the one the
/// translators edit (`i18n/` at the root of the repository), not a copy beside the crate: two copies of a catalogue
/// differ after the first edit.
static EMBEDDED: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../i18n");

/// The key of a language's own name, written in that language.
const SELF_NAME: &str = "language-name";

/// The marks Fluent puts around a substitution for bidirectional text. Isolating is switched off, and any that a
/// value still carries are taken out: in a button they are extra glyphs and in a check an unexplained mismatch.
const ISOLATES: [char; 2] = ['\u{2068}', '\u{2069}'];

/// One Fluent file of a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FtlFile {
    /// The file name (`main.ftl`), for the problems and the entries.
    pub name: String,
    /// The bytes of the file; text that is not UTF-8 is a [`ProblemKind::NotText`].
    pub bytes: Vec<u8>,
}

/// The files of one language folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageSource {
    /// The folder name, which must be a language tag (`ru`, `zh-CN`).
    pub folder: String,
    /// The Fluent files of the folder.
    pub files: Vec<FtlFile>,
}

/// One message of a language as the checks read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueEntry {
    /// The key.
    pub key: String,
    /// The value as text: literal text as written, a substitution as `{ $name }`, every variant of a selector one
    /// after another. Multi-line values are whole.
    pub value: String,
    /// The names of the substitutions the value uses (`count` for `{ $count }`), selectors included.
    pub placeholders: BTreeSet<String>,
    /// The file the message is written in.
    pub file: String,
}

/// What went wrong while reading the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// The folder name is not a language tag; the folder is not a language.
    NotALanguage,
    /// Two folders name the same language; the first is kept.
    LanguageTwice,
    /// The file is not UTF-8 text; it is skipped.
    NotText,
    /// The file has entries Fluent could not parse; the rest of the file is kept.
    Syntax {
        /// How many parse errors.
        errors: usize,
    },
    /// A key is defined a second time in one language; the first definition is kept.
    DefinedTwice {
        /// The key.
        key: String,
    },
    /// The file nests placeables deeper than a catalogue does; it is skipped, not handed to a parser that goes down
    /// one call per level.
    TooDeep {
        /// The deepest nesting the reader takes.
        limit: usize,
    },
    /// The language lacks its own name (`language-name`); its code is shown instead.
    NoSelfName,
    /// The folder holds no message at all; it is not a language.
    NoWords,
}

/// A fault met while reading the catalogue: where, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueProblem {
    /// The plugin whose catalogue it is; none for the program's own.
    pub plugin: Option<PluginId>,
    /// The language folder.
    pub folder: String,
    /// The file, when the fault is in one file.
    pub file: Option<String>,
    /// What went wrong.
    pub kind: ProblemKind,
}

/// The deepest placeables of a catalogue nest. Fluent's parser goes down one call per placeable: a file of 92 253
/// placeables each inside the one before ran the stack of a check's thread out. A message of the program nests two
/// or three (a selector inside a placeable inside a selector), and a person's file no more.
const MOST_NESTING: usize = 64;

/// Whether `text` opens placeables deeper than `most`: braces counted outside the string literals inside them,
/// stopping at the first level past the limit, so the count costs one pass at most.
fn nesting_past(text: &str, most: usize) -> bool {
    let mut depth = 0_usize;
    let mut in_literal = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_literal {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_literal = false,
                _ => {}
            }
            continue;
        }
        match c {
            '{' => {
                depth += 1;
                if depth > most {
                    return true;
                }
            }
            '}' => depth = depth.saturating_sub(1),
            '"' if depth > 0 => in_literal = true,
            _ => {}
        }
    }
    false
}

/// One language: its own name, the Fluent bundle that formats it, and its entries for the checks.
pub(crate) struct Language {
    self_name: String,
    bundle: FluentBundle<FluentResource>,
    entries: Vec<CatalogueEntry>,
}

impl Language {
    /// The text of `key` with `args`; none when the language has no such message or it has no value.
    ///
    /// A substitution the arguments lack is shown by Fluent as `{$name}`; the contract test over the catalogue holds
    /// every language to the placeholders of English, so it does not reach a release.
    pub(crate) fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        let pattern = self.bundle.get_message(key)?.value()?;
        let mut errors = Vec::new();
        let text = self.bundle.format_pattern(pattern, args, &mut errors);
        Some(text.chars().filter(|c| !ISOLATES.contains(c)).collect())
    }
}

/// Every language of the program's catalogue, and of each plugin's.
pub struct Catalogue {
    languages: BTreeMap<LanguageCode, Language>,
    plugins: BTreeMap<PluginId, BTreeMap<LanguageCode, Language>>,
    problems: Vec<CatalogueProblem>,
}

impl Catalogue {
    /// The catalogue baked into the binary: the program works without any file beside it.
    #[must_use]
    pub fn embedded() -> Catalogue {
        Catalogue::from_sources(embedded_sources())
    }

    /// A catalogue of the given language folders. Used for the embedded one and for checks that need a language
    /// with gaps, without slipping files into the repository.
    #[must_use]
    pub fn from_sources(sources: Vec<LanguageSource>) -> Catalogue {
        let mut problems = Vec::new();
        let languages = read_languages(sources, None, &mut problems);
        Catalogue { languages, plugins: BTreeMap::new(), problems }
    }

    /// The catalogue with a plugin's own languages added: a plugin brings its keys at run time, and its phrases
    /// ([`MessageKey::Plugin`]) are looked up only there.
    #[must_use]
    pub fn with_plugin(mut self, plugin: PluginId, sources: Vec<LanguageSource>) -> Catalogue {
        let languages = read_languages(sources, Some(&plugin), &mut self.problems);
        self.plugins.insert(plugin, languages);
        self
    }

    /// The languages of the program's catalogue, by code.
    #[must_use]
    pub fn languages(&self) -> Vec<LanguageEntry> {
        self.languages
            .iter()
            .map(|(code, language)| LanguageEntry { code: code.clone(), self_name: language.self_name.clone() })
            .collect()
    }

    /// True when the program's catalogue holds the language.
    #[must_use]
    pub fn has(&self, code: &LanguageCode) -> bool {
        self.languages.contains_key(code)
    }

    /// Every message of a language of the program's catalogue, in file order; empty for a language it lacks.
    #[must_use]
    pub fn entries(&self, code: &LanguageCode) -> &[CatalogueEntry] {
        self.languages.get(code).map_or(&[][..], |language| language.entries.as_slice())
    }

    /// Whether the English catalogue, the one every language falls back to, holds the words of `key`.
    #[must_use]
    pub fn holds_english(&self, key: &qymcad_phrase::Key) -> bool {
        self.entries(&LanguageCode::english()).iter().any(|entry| entry.key == key.as_str())
    }

    /// Every fault met while reading, the plugins' included.
    #[must_use]
    pub fn problems(&self) -> &[CatalogueProblem] {
        &self.problems
    }

    /// The language the words speak for a choice on a machine: the chosen language when the catalogue holds it;
    /// for "follow the system", the machine's exact tag, else its base language (`ru` for `ru-RU`); English
    /// otherwise.
    #[must_use]
    pub fn resolve(&self, choice: &LanguageChoice, system: &SystemLocale) -> LanguageCode {
        match choice {
            LanguageChoice::Chosen(code) if self.has(code) => code.clone(),
            LanguageChoice::Chosen(_) => LanguageCode::english(),
            LanguageChoice::FollowSystem => system
                .language()
                .and_then(|code| {
                    let base = code.base();
                    if self.has(&code) {
                        Some(code)
                    } else if self.has(&base) {
                        Some(base)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(LanguageCode::english),
        }
    }

    /// The language that holds the words of `key` in `code`, the program's or a plugin's.
    pub(crate) fn language(&self, key: &MessageKey, code: &LanguageCode) -> Option<&Language> {
        match key {
            MessageKey::Builtin(_) => self.languages.get(code),
            MessageKey::Plugin(plugin) => self.plugins.get(&plugin.plugin)?.get(code),
        }
    }
}

/// The language folders baked into the binary. Only files directly inside a language folder are read: the
/// `macos/` notes beside them belong to the packaging.
fn embedded_sources() -> Vec<LanguageSource> {
    EMBEDDED
        .dirs()
        .map(|folder| LanguageSource {
            folder: folder.path().file_name().and_then(OsStr::to_str).unwrap_or_default().to_owned(),
            files: folder
                .files()
                .filter(|file| file.path().extension().and_then(OsStr::to_str) == Some("ftl"))
                .map(|file| FtlFile {
                    name: file.path().file_name().and_then(OsStr::to_str).unwrap_or_default().to_owned(),
                    bytes: file.contents().to_vec(),
                })
                .collect(),
        })
        .collect()
}

/// Where a language being read belongs, for the problems it records.
struct Reading<'a> {
    plugin: Option<&'a PluginId>,
    folder: &'a str,
}

impl Reading<'_> {
    /// A problem of this folder.
    fn problem(&self, file: Option<&str>, kind: ProblemKind) -> CatalogueProblem {
        CatalogueProblem {
            plugin: self.plugin.cloned(),
            folder: self.folder.to_owned(),
            file: file.map(str::to_owned),
            kind,
        }
    }
}

/// Every language of `sources`.
fn read_languages(
    sources: Vec<LanguageSource>,
    plugin: Option<&PluginId>,
    problems: &mut Vec<CatalogueProblem>,
) -> BTreeMap<LanguageCode, Language> {
    let mut languages = BTreeMap::new();
    for source in sources {
        let reading = Reading { plugin, folder: &source.folder };
        let Some(code) = LanguageCode::parse(&source.folder) else {
            problems.push(reading.problem(None, ProblemKind::NotALanguage));
            continue;
        };
        if languages.contains_key(&code) {
            problems.push(reading.problem(None, ProblemKind::LanguageTwice));
            continue;
        }
        if let Some(language) = read_language(&reading, &code, source.files, problems) {
            languages.insert(code, language);
        }
    }
    languages
}

/// One language folder; none when it holds no message.
fn read_language(
    reading: &Reading<'_>,
    code: &LanguageCode,
    mut files: Vec<FtlFile>,
    problems: &mut Vec<CatalogueProblem>,
) -> Option<Language> {
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let id: LanguageIdentifier = code.as_str().parse().unwrap_or_default();
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // Fluent puts invisible marks around every substitution by default; in a short caption they are glyphs too many.
    bundle.set_use_isolating(false);
    let mut entries: Vec<CatalogueEntry> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for file in files {
        let Ok(text) = String::from_utf8(file.bytes) else {
            problems.push(reading.problem(Some(&file.name), ProblemKind::NotText));
            continue;
        };
        if nesting_past(&text, MOST_NESTING) {
            problems.push(reading.problem(Some(&file.name), ProblemKind::TooDeep { limit: MOST_NESTING }));
            continue;
        }
        let resource = match FluentResource::try_new(text) {
            Ok(resource) => resource,
            Err((resource, errors)) => {
                problems.push(reading.problem(Some(&file.name), ProblemKind::Syntax { errors: errors.len() }));
                resource
            }
        };
        for entry in messages_of(&resource, &file.name) {
            if seen.insert(entry.key.clone()) {
                entries.push(entry);
            } else {
                problems.push(reading.problem(Some(&file.name), ProblemKind::DefinedTwice { key: entry.key }));
            }
        }
        // Every error `add_resource` returns is a second definition of a key, recorded just above; the bundle keeps
        // the first one, as the entries do.
        let _ = bundle.add_resource(resource);
    }
    if entries.is_empty() {
        problems.push(reading.problem(None, ProblemKind::NoWords));
        return None;
    }
    let mut language = Language { self_name: String::new(), bundle, entries };
    language.self_name = language.format(SELF_NAME, None).unwrap_or_else(|| {
        problems.push(reading.problem(None, ProblemKind::NoSelfName));
        code.as_str().to_owned()
    });
    Some(language)
}

/// The messages of one file as entries. Terms, comments and the junk of a parse error are not messages; a message
/// with attributes only has no value to show and is not one either.
fn messages_of(resource: &FluentResource, file: &str) -> Vec<CatalogueEntry> {
    let mut out = Vec::new();
    for entry in resource.entries() {
        match entry {
            ast::Entry::Message(message) => {
                if let Some(pattern) = &message.value {
                    let mut walked = Walked::default();
                    walked.pattern(pattern);
                    out.push(CatalogueEntry {
                        key: message.id.name.to_owned(),
                        value: walked.text,
                        placeholders: walked.placeholders,
                        file: file.to_owned(),
                    });
                }
            }
            ast::Entry::Term(_)
            | ast::Entry::Comment(_)
            | ast::Entry::GroupComment(_)
            | ast::Entry::ResourceComment(_)
            | ast::Entry::Junk { .. } => {}
        }
    }
    out
}

/// The text and the substitutions of a value, collected by walking its syntax tree.
#[derive(Default)]
struct Walked {
    text: String,
    placeholders: BTreeSet<String>,
}

impl Walked {
    /// A pattern: literal text and placeables.
    fn pattern(&mut self, pattern: &ast::Pattern<&str>) {
        for element in &pattern.elements {
            match element {
                ast::PatternElement::TextElement { value } => self.text.push_str(value),
                ast::PatternElement::Placeable { expression } => self.expression(expression),
            }
        }
    }

    /// A placeable's expression: a selector contributes its own substitution and every variant's text.
    fn expression(&mut self, expression: &ast::Expression<&str>) {
        match expression {
            ast::Expression::Select { selector, variants } => {
                self.inline(selector);
                for variant in variants {
                    self.text.push(' ');
                    self.pattern(&variant.value);
                }
            }
            ast::Expression::Inline(inline) => self.inline(inline),
        }
    }

    /// An inline expression: a string literal is text (`{ "word " }` keeps an edge space), a variable is a
    /// placeholder, a reference to another message is written as its id.
    fn inline(&mut self, inline: &ast::InlineExpression<&str>) {
        match inline {
            ast::InlineExpression::StringLiteral { value } | ast::InlineExpression::NumberLiteral { value } => {
                self.text.push_str(value);
            }
            ast::InlineExpression::FunctionReference { arguments, .. } => {
                for positional in &arguments.positional {
                    self.inline(positional);
                }
                for named in &arguments.named {
                    self.inline(&named.value);
                }
            }
            ast::InlineExpression::MessageReference { id, .. } | ast::InlineExpression::TermReference { id, .. } => {
                self.text.push_str("{ ");
                self.text.push_str(id.name);
                self.text.push_str(" }");
            }
            ast::InlineExpression::VariableReference { id } => {
                self.placeholders.insert(id.name.to_owned());
                self.text.push_str("{ $");
                self.text.push_str(id.name);
                self.text.push_str(" }");
            }
            ast::InlineExpression::Placeable { expression } => self.expression(expression),
        }
    }
}
