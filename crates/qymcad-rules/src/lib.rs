//! The source rules of the workspace: the rules the compiler's lints cannot hold, checked over the whole tree.
//!
//! [`SourceTree::load`] parses every `.rs` file under `crates/` with `syn` and reads every manifest; a [`Rule`] walks
//! that tree and returns every [`Breach`] it finds, with its file and line, so one red run names all of them at once.
//! A rule that judges code reads the syntax tree, never the text of a comment: a call written in a comment is not a
//! call. The rules whose subject is text read the text: the `// SAFETY:` comment, a document of work named anywhere,
//! a line rooting a walk, the lines of code of a build script.
//!
//! The crate is a dev crate: nothing depends on it, and its tests in `tests/` are the gate's run of the rules.

mod layers;
mod manifest;
mod rules;
mod syntax;
mod tree;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub use layers::{CrateRow, Kind, LAYER_TABLE, SAME_LAYER_SIGHT, SameLayerSight, Within, row_of, sight_in_layer};
pub use manifest::{DepSection, Dependency, Manifest};
pub use rules::{
    BuildWatchesItsInputs, CatalogueKeys, DependencyTable, FileLength, MintSites, NamedParameters, NoColourAsANumber,
    NoPanics, NoRootedWalk, NoRussianLiterals, NoTestHooks, NoTuples, NoWorkDocuments, OneDeclaration,
    OneDoorForChecks, OneThreadBudget, OwnTools, PhraseArguments, UnsafeInItsPlace,
};
pub use tree::{LoadError, Place, SourceFile, SourceTree};

/// One place where a rule is broken: the file relative to the workspace root, the line, and what is wrong there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Breach {
    /// The file, relative to the workspace root (`crates/<crate>/src/...`).
    pub path: PathBuf,
    /// The line, counted from 1; 0 when the breach belongs to the whole file.
    pub line: usize,
    /// What is wrong, in one sentence.
    pub what: String,
}

impl Breach {
    /// A breach at a line of a file.
    #[must_use]
    pub fn new(path: &Path, line: usize, what: String) -> Breach {
        Breach { path: path.to_path_buf(), line, what }
    }

    /// The crate the breach lies in: the directory under `crates/`, or the first component for a file outside.
    #[must_use]
    pub fn crate_name(&self) -> String {
        let mut parts = self.path.components().map(|part| part.as_os_str().to_string_lossy().into_owned());
        match parts.next() {
            Some(first) if first == "crates" => parts.next().unwrap_or(first),
            Some(first) => first,
            None => String::new(),
        }
    }
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path.display(), self.line, self.what)
    }
}

/// What a rule reads of the tree. A rule that reads syntax also reports every file that did not parse, since it
/// could not check that file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    /// The parsed syntax trees of the source files.
    Syntax,
    /// The text of the source files only.
    Text,
    /// The manifests of the crates.
    Manifests,
}

/// One source rule. A rule collects every breach in the tree instead of stopping at the first, so one run names all.
pub trait Rule {
    /// The rule's name as the report shows it.
    fn name(&self) -> &'static str;

    /// What the rule reads, so the runner knows whether unparsed files are breaches of it.
    fn reads(&self) -> Reads;

    /// Every breach of the rule in the tree.
    fn check(&self, tree: &SourceTree) -> Vec<Breach>;
}

/// The reason a path is exempt from a rule, said in one sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reason(pub &'static str);

impl Reason {
    /// The fewest words a reason says why in: the shortest held, "the table of names itself", has five.
    const FEWEST_WORDS: usize = 4;

    /// Whether the reason says why in words, not one or two that name the place again.
    #[must_use]
    pub fn is_said(&self) -> bool {
        self.0.split_whitespace().count() >= Self::FEWEST_WORDS
    }
}

/// A path exempt from a rule, with the reason. A path matches every file whose relative path starts with it, so
/// `crates/qymcad-occt/src/ffi` covers `ffi.rs` and the files under `ffi/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowed {
    /// The start of the relative paths the exemption covers, with `/` separators.
    pub path: &'static str,
    /// Why the exemption exists.
    pub why: Reason,
}

impl Allowed {
    /// Whether the exemption covers a file.
    #[must_use]
    pub fn covers(&self, path: &Path) -> bool {
        slash_path(path).starts_with(self.path)
    }
}

/// Whether any exemption of a list covers a file.
#[must_use]
pub fn allowed(list: &[Allowed], path: &Path) -> bool {
    list.iter().any(|entry| entry.covers(path))
}

/// A relative path written with `/` separators on every system, as exemptions are written.
#[must_use]
pub fn slash_path(path: &Path) -> String {
    path.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The breaches of one rule over the tree, sorted by file and line. Its `Display` is the report a red test prints:
/// the count per crate, most first, then every breach.
#[derive(Clone, Debug)]
pub struct Findings {
    rule: &'static str,
    breaches: Vec<Breach>,
}

impl Findings {
    /// Whether the rule holds everywhere.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.breaches.is_empty()
    }

    /// Every breach, sorted by file and line.
    #[must_use]
    pub fn breaches(&self) -> &[Breach] {
        &self.breaches
    }
}

impl fmt::Display for Findings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "rule `{}`: {} breach(es)", self.rule, self.breaches.len())?;
        let mut per_crate: BTreeMap<String, usize> = BTreeMap::new();
        for breach in &self.breaches {
            *per_crate.entry(breach.crate_name()).or_default() += 1;
        }
        let mut counts: Vec<CrateCount> =
            per_crate.into_iter().map(|entry| CrateCount { name: entry.0, count: entry.1 }).collect();
        counts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        for count in &counts {
            writeln!(f, "  {:>5}  {}", count.count, count.name)?;
        }
        for breach in &self.breaches {
            writeln!(f, "{breach}")?;
        }
        Ok(())
    }
}

/// The number of breaches in one crate, for the summary of a report.
struct CrateCount {
    name: String,
    count: usize,
}

/// Runs one rule over the tree and gathers its breaches, adding the files that did not parse when the rule reads
/// syntax.
#[must_use]
pub fn run(rule: &dyn Rule, tree: &SourceTree) -> Findings {
    let mut breaches = rule.check(tree);
    if rule.reads() == Reads::Syntax {
        breaches.extend(tree.parse_faults().iter().cloned());
    }
    breaches.sort();
    breaches.dedup();
    Findings { rule: rule.name(), breaches }
}
