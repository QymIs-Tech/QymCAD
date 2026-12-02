//! Every recursive reader of stored or typed data bounds its nesting before it recurses: a formula, a document, a
//! nested assembly, the settings, a scheme, an icon theme's manifest, a plugin's manifest, a library category, a
//! catalogue of words, a help article and the files of every format whose syntax nests (XML, SVG, glTF) are each fed
//! every nesting form of their syntax, from no nesting to 100 000 levels. Each read must end - a stack overflow aborts
//! this binary, which fails it at once on the 2 MiB stack of a test thread - in what the data holds or in a refusal
//! said in words; shallow nesting is read, and nesting no person writes is refused.
//!
//! The depths are a fixed table (each limit of the program, either side of it, and far past it) and generated depths
//! over the whole range, shrunk to the smallest that fails.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use qymcad_doc::{
    ComponentKind, ComponentRec, DocView, Document, Edit, Grounding, History, IdAlloc, Name, Producer,
    Refusal as DocRefusal, Settle, SpecSource, UndoCap, ValueKey, Visibility, from_file, from_ron, to_file, to_ron,
};
use qymcad_home::{Home, Resource, ResourceBytes, ResourceName};
use qymcad_icons::IconManifest;
use qymcad_io::{FormatId, NoSideFiles, ReadLimits, read_drawing, read_mesh};
use qymcad_library::Category;
use qymcad_math::Placement;
use qymcad_phrase::{LanguageChoice, LanguageCode, Phrase, Said};
use qymcad_plugin_host::PluginManifest;
use qymcad_scheme::Palette;
use qymcad_settings::SettingsStore;
use qymcad_value::{Formula, NumberKind, Quantity, Range, ValueSpec, ZeroRule};
use qymcad_words::{Catalogue, FtlFile, KeyStyle, LanguageSource, SystemLocale, Words};

/// What a read of nested data gave.
#[derive(Debug)]
enum Outcome {
    /// The data was read.
    Read,
    /// The data was refused with these words.
    Refused(Phrase),
    /// The data was refused as a problem listed for the checks, which the person never sees (a catalogue file).
    Listed,
}

/// What a reader must give for shallow nesting, as a person writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shallow {
    /// Shallow nesting is read.
    Reads,
    /// The form is not one the reader takes at any depth (a whole file wrapped in brackets, a field the reader does
    /// not know - every reader of a file of the program refuses a misspelt field rather than pass it over - a chain of
    /// nodes holding no mesh, which is an empty file); it must still end, refused in words.
    Refused,
}

/// What a reader must give for nesting far past any person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deep {
    /// Refused.
    Refused,
    /// Read: the syntax nests only in its look (a quote inside a quote of a help article), the reader walks it flat.
    Flat,
}

/// One nesting form of one reader.
struct Member {
    /// The reader.
    reader: &'static str,
    /// The form of nesting.
    form: &'static str,
    /// The input nested `depth` levels.
    input: fn(usize) -> Vec<u8>,
    /// The read.
    read: fn(&[u8]) -> Outcome,
    /// Shallow nesting.
    shallow: Shallow,
    /// Deep nesting.
    deep: Deep,
}

/// Up to this depth every form a person writes is read.
const SHALLOW: usize = 4;

/// Past this depth no person's data nests; every form that nests in the reader is refused.
const DEEP: usize = 20_000;

/// The deepest nesting fed.
const DEEPEST: usize = 100_000;

/// The table of depths: nothing, shallow, either side of each limit of the program, far past them.
const DEPTHS: [usize; 17] = [0, 1, 2, 4, 8, 32, 33, 64, 65, 127, 128, 129, 256, 257, 1025, DEEP, DEEPEST];

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or("")
}

/// What a nesting is made of: what opens a level, what stands in the middle, what closes a level.
struct Nesting<'t> {
    open: &'t str,
    inner: &'t str,
    close: &'t str,
}

fn nest(nesting: &Nesting<'_>, depth: usize) -> Vec<u8> {
    let Nesting { open, inner, close } = nesting;
    format!("{}{inner}{}", open.repeat(depth), close.repeat(depth)).into_bytes()
}

/// `text` with `field: <depth brackets>,` put after its first `(`: a field the reader does not know, holding nested
/// lists.
fn with_field(text: &str, depth: usize) -> Vec<u8> {
    let deep = format!("zz_nested: {}{},", "[".repeat(depth), "]".repeat(depth));
    text.replacen('(', &format!("({deep}"), 1).into_bytes()
}

fn said<E: Said>(result: Result<impl Sized, E>) -> Outcome {
    match result {
        Ok(_) => Outcome::Read,
        Err(error) => Outcome::Refused(error.phrase()),
    }
}

// --- formulas

fn formula(bytes: &[u8]) -> Outcome {
    said(Formula::parse(text(bytes)))
}

// --- documents and nested assemblies

/// A settle and a spec source that take every document as it stands.
struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), DocRefusal> {
        Ok(())
    }
}

fn component(ids: &mut IdAlloc, parent: Option<qymcad_doc::Id<ComponentRec>>) -> ComponentRec {
    ComponentRec {
        id: ids.fresh(),
        name: Name::Given("Unit".to_owned()),
        kind: ComponentKind::Assembly,
        parent,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    }
}

/// The text of a document whose assemblies nest `depth` levels, each the only child of the one above. The chain is
/// written into the file the document makes, not inserted step by step: an insert checks the new component's
/// ancestry, so a chain of 100 000 built by edits costs 5e9 steps before the reader under test is reached.
fn nested_assemblies(depth: usize) -> Vec<u8> {
    let mut ids = IdAlloc::past(1, None);
    let mut root = component(&mut ids, None);
    root.grounding = Grounding::Grounded;
    let mut parent = root.id;
    let history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Plain);
    let chain: Vec<ComponentRec> = (0..depth)
        .map(|_| {
            let link = component(&mut ids, Some(parent));
            parent = link.id;
            link
        })
        .collect();
    let mut file = to_file(&history.head().doc, &Producer { build: "depth".to_owned() }, &ids);
    file.components.items.extend(chain.into_iter().map(|link| (link.id, link)));
    to_ron(&file).expect("the document is written").into_bytes()
}

/// The text of an empty document.
fn empty_document() -> String {
    text(&nested_assemblies(0)).to_owned()
}

fn document(bytes: &[u8]) -> Outcome {
    match from_ron(text(bytes)) {
        Ok(file) => said(from_file(file, &Plain)),
        Err(error) => Outcome::Refused(error.phrase()),
    }
}

// --- the person's settings, through the store that opens them

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-depth").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("an old scratch folder removed");
    }
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

fn settings(bytes: &[u8]) -> Outcome {
    let home = Home::under(scratch("settings"));
    let file = home.settings_file();
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).expect("the settings folder");
    }
    std::fs::write(&file, bytes).expect("the settings written");
    let opened = SettingsStore::open(home);
    match opened.notes.into_iter().next() {
        None => Outcome::Read,
        Some(note) => Outcome::Refused(note),
    }
}

// --- resources

fn scheme_text() -> String {
    match qymcad_scheme::dark().to_file() {
        Ok(ResourceBytes::File(bytes)) => String::from_utf8(bytes).expect("a scheme is text"),
        other => panic!("the dark scheme is not written as one file: {other:?}"),
    }
}

fn scheme(bytes: &[u8]) -> Outcome {
    said(Palette::parse(bytes))
}

const ICON_MANIFEST: &str = include_str!("../../qymcad-icons/themes/flat/manifest.ron");

fn icon_manifest(bytes: &[u8]) -> Outcome {
    said(IconManifest::parse(text(bytes)))
}

const PLUGIN_MANIFEST: &str =
    "(id: \"qymcad.box\", version: \"0.1.0\", api: \"0.1\", asks: [Ui, DocRead, DocOps], component: \"box.wasm\")";

fn plugin_manifest(bytes: &[u8]) -> Outcome {
    said(PluginManifest::read(text(bytes)))
}

const CATEGORY: &str = "(title: \"Profiles\", order: 1, icon: \"cube\")";

fn category(bytes: &[u8]) -> Outcome {
    let name = ResourceName::new("profiles").expect("a name");
    match Category::read_named(&name, ResourceBytes::File(bytes.to_vec())) {
        Ok(_) => Outcome::Read,
        Err(refusal) => Outcome::Refused(refusal.phrase),
    }
}

/// A catalogue of one language whose one file is `bytes`.
fn catalogue(bytes: &[u8]) -> Outcome {
    let file = FtlFile { name: "main.ftl".to_owned(), bytes: bytes.to_vec() };
    let source = LanguageSource { folder: "en".to_owned(), files: vec![file] };
    let catalogue = Catalogue::from_sources(vec![source]);
    if catalogue.problems().is_empty() { Outcome::Read } else { Outcome::Listed }
}

fn ftl(depth: usize, nesting: &Nesting<'_>) -> Vec<u8> {
    let Nesting { open, inner, close } = nesting;
    let mut bytes = b"language-name = English\n".to_vec();
    bytes.extend(format!("deep = {}{inner}{}\n", open.repeat(depth), close.repeat(depth)).into_bytes());
    bytes
}

fn help(bytes: &[u8]) -> Outcome {
    let _ = qymcad_help::parse(text(bytes));
    Outcome::Read
}

// --- formats whose syntax nests

fn amf(bytes: &[u8]) -> Outcome {
    said(read_mesh(bytes, FormatId::Amf, &ReadLimits::STANDARD, &NoSideFiles))
}

fn svg(bytes: &[u8]) -> Outcome {
    said(read_drawing(bytes, FormatId::Svg, &ReadLimits::STANDARD))
}

fn gltf(bytes: &[u8]) -> Outcome {
    said(read_mesh(bytes, FormatId::Glb, &ReadLimits::STANDARD, &NoSideFiles))
}

/// A glTF whose nodes form a chain `depth` long, each the only child of the one before.
fn gltf_nodes(depth: usize) -> Vec<u8> {
    let nodes: Vec<String> = (0..=depth)
        .map(|at| if at < depth { format!("{{\"children\":[{}]}}", at + 1) } else { "{}".to_owned() })
        .collect();
    format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{}]}}",
        nodes.join(",")
    )
    .into_bytes()
}

/// Every recursive reader of the program: the input it is given nested as deep as asked, what it must do.
fn members() -> Vec<Member> {
    let mut all = formula_and_document_members();
    all.extend(resource_members());
    all.extend(file_members());
    all
}

/// The readers of the formulas and the documents.
fn formula_and_document_members() -> Vec<Member> {
    use Deep::Refused as DeepRefused;
    use Shallow::{Reads, Refused};
    vec![
        Member {
            reader: "formula",
            form: "parentheses",
            input: |d| nest(&Nesting { open: "(", inner: "1", close: ")" }, d),
            read: formula,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "formula",
            form: "unary minus",
            input: |d| nest(&Nesting { open: "-", inner: "1", close: "" }, d),
            read: formula,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "formula",
            form: "function",
            input: |d| nest(&Nesting { open: "abs(", inner: "1", close: ")" }, d),
            read: formula,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "formula",
            form: "power",
            input: |d| nest(&Nesting { open: "2^", inner: "1", close: "" }, d),
            read: formula,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "formula",
            form: "mixed",
            input: |d| nest(&Nesting { open: "-abs((2^", inner: "1", close: "))" }, d),
            read: formula,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "document",
            form: "nested assemblies",
            input: nested_assemblies,
            read: document,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "document",
            form: "unknown field",
            input: |d| with_field(&empty_document(), d),
            read: document,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "document",
            form: "wrapped",
            input: |d| nest(&Nesting { open: "[", inner: &empty_document(), close: "]" }, d),
            read: document,
            shallow: Refused,
            deep: DeepRefused,
        },
    ]
}

/// The readers of the settings and the resources of the person.
fn resource_members() -> Vec<Member> {
    use Deep::Refused as DeepRefused;
    use Shallow::{Reads, Refused};
    vec![
        Member {
            reader: "settings",
            form: "unknown field",
            input: |d| with_field("()", d),
            read: settings,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "settings",
            form: "wrapped",
            input: |d| nest(&Nesting { open: "(", inner: "()", close: ")" }, d),
            read: settings,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "scheme",
            form: "unknown field",
            input: |d| with_field(&scheme_text(), d),
            read: scheme,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "scheme",
            form: "wrapped",
            input: |d| nest(&Nesting { open: "[", inner: &scheme_text(), close: "]" }, d),
            read: scheme,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "icon manifest",
            form: "unknown field",
            input: |d| with_field(ICON_MANIFEST, d),
            read: icon_manifest,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "plugin manifest",
            form: "unknown field",
            input: |d| with_field(PLUGIN_MANIFEST, d),
            read: plugin_manifest,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "library category",
            form: "unknown field",
            input: |d| with_field(CATEGORY, d),
            read: category,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "catalogue",
            form: "placeables",
            input: |d| ftl(d, &Nesting { open: "{ ", inner: "\"x\"", close: " }" }),
            read: catalogue,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "catalogue",
            form: "function calls",
            input: |d| ftl(d, &Nesting { open: "{ NUMBER(", inner: "\"x\"", close: ") }" }),
            read: catalogue,
            shallow: Reads,
            deep: DeepRefused,
        },
    ]
}

/// The readers of the help and the files of other programs.
fn file_members() -> Vec<Member> {
    use Deep::{Flat, Refused as DeepRefused};
    use Shallow::{Reads, Refused};
    vec![
        Member {
            reader: "help",
            form: "quotes",
            input: |d| nest(&Nesting { open: "> ", inner: "text", close: "" }, d),
            read: help,
            shallow: Reads,
            deep: Flat,
        },
        Member {
            reader: "help",
            form: "lists",
            input: |d| nest(&Nesting { open: "  ", inner: "- item", close: "" }, d),
            read: help,
            shallow: Reads,
            deep: Flat,
        },
        Member {
            reader: "amf",
            form: "elements",
            input: |d| {
                format!("<amf>{}</amf>", text(&nest(&Nesting { open: "<a>", inner: "", close: "</a>" }, d)))
                    .into_bytes()
            },
            read: amf,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "svg",
            form: "groups",
            input: |d| svg_of(&nest(&Nesting { open: "<g>", inner: LINE, close: "</g>" }, d)),
            read: svg,
            shallow: Reads,
            deep: DeepRefused,
        },
        Member {
            reader: "gltf",
            form: "json",
            input: |d| {
                nest(&Nesting { open: "{\"asset\":{\"version\":\"2.0\"},\"extras\":", inner: "[]", close: "}" }, d)
            },
            read: gltf,
            shallow: Refused,
            deep: DeepRefused,
        },
        Member {
            reader: "gltf",
            form: "node chain",
            input: gltf_nodes,
            read: gltf,
            shallow: Refused,
            deep: DeepRefused,
        },
    ]
}

/// A line of an SVG drawing.
const LINE: &str = "<line x1=\"0\" y1=\"0\" x2=\"9\" y2=\"0\"/>";

fn svg_of(inner: &[u8]) -> Vec<u8> {
    let mut bytes =
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10mm\" height=\"10mm\" viewBox=\"0 0 10 10\">".to_vec();
    bytes.extend_from_slice(inner);
    bytes.extend_from_slice(b"</svg>");
    bytes
}

fn words() -> Words {
    Words::new(
        Arc::new(Catalogue::embedded()),
        &LanguageChoice::Chosen(LanguageCode::english()),
        &SystemLocale::stand_in("en"),
        KeyStyle::Plain,
    )
}

/// What is wrong with the read of `member` at `depth`, if anything.
fn judge(member: &Member, depth: usize, words: &Words) -> Option<String> {
    let input = (member.input)(depth);
    let outcome = (member.read)(&input);
    let what = format!("{} ({}) at depth {depth}", member.reader, member.form);
    if let Outcome::Refused(phrase) = &outcome {
        let spoken = words.say_in(&LanguageCode::english(), phrase);
        if spoken.as_deref().is_none_or(|text| text.trim().is_empty()) {
            return Some(format!("{what}: refused without words: {phrase:?}"));
        }
    }
    let read = matches!(outcome, Outcome::Read);
    if depth <= SHALLOW && member.shallow == Shallow::Reads && !read {
        return Some(format!("{what}: shallow nesting is refused: {outcome:?}"));
    }
    if depth >= DEEP && member.deep == Deep::Refused && read {
        return Some(format!("{what}: nesting no person writes is read"));
    }
    None
}

#[test]
fn every_recursive_reader_refuses_deep_nesting_in_words_and_never_runs_the_stack_out() {
    let words = words();
    let failures: Vec<String> = members()
        .iter()
        .flat_map(|member| DEPTHS.iter().filter_map(|depth| judge(member, *depth, &words)).collect::<Vec<_>>())
        .collect();
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// A generated read: which member, how deep.
#[derive(Clone, Debug)]
struct Generated {
    member: usize,
    depth: usize,
}

#[test]
fn every_recursive_reader_ends_at_any_generated_depth() {
    let words = words();
    let members = members();
    let strategy = (0..members.len(), 0..=DEEPEST).prop_map(|(member, depth)| Generated { member, depth });
    let mut runner = TestRunner::new(Config { cases: 64, failure_persistence: None, ..Config::default() });
    let result = runner.run(&strategy, |generated| {
        let member = &members[generated.member];
        match judge(member, generated.depth, &words) {
            None => Ok(()),
            Some(failure) => Err(TestCaseError::fail(failure)),
        }
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
}
