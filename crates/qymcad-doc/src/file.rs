//! The file schema of a document and the one reader that turns a file back into a [`Document`].
//!
//! [`DocumentFile`] is what a document file holds, and nothing else: one field per authored part of a [`Document`],
//! every map ordered, the records themselves as they are stored. It is a type of its own, apart from [`Document`], so
//! the file is changed only when that is intended, and it is the only serialisation of a document in the program.
//! Nothing derived is in it: meshes, faces, rebuild errors, evaluated values and topological names are the rebuild's
//! and travel, if at all, in the bundle's cache beside the document.
//!
//! The maps are ordered (`BTreeMap`) because the file is diffed: a hash map iterates in an order that changes between
//! runs of one binary, and one document saved twice gave two files 6,608 lines apart with nothing edited between.
//!
//! Reading has two halves. [`from_ron`] reads the text into a [`DocumentFile`] under one recursion limit
//! ([`Limits::MAX_FILE_DEPTH`]); [`from_file`] checks the file and builds the document: every number finite, nothing
//! nested past the limit, every literal value inside its declared spec, and [`Document::audit`] clean. A file that
//! fails is refused with a [`LoadError`] naming the place; nothing is repaired or guessed. Old shapes of the file are
//! not read: there is no migration code, and a field added later reads through a serde default.
//!
//! The embedded originals of imports ([`SourceEntry::bytes`]) are not in the text: the bundle (`qymcad-io`) writes
//! them as files of their own beside the document text and puts them back into the [`DocumentFile`] it read before it
//! calls [`from_file`].

mod error;
mod probe;

pub(crate) use probe::all_finite;

pub use error::*;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use qymcad_value::{Code, Limits};

use crate::document::{DocFields, DocParts, NameGiven, Names};
use crate::records::{
    AxisRec, Colours, CompPatternRec, ComponentRec, ConnectorRec, ExternalRefRec, FreeContourRec, JointRec, MateRec,
    Node, ParamRec, PartBar, PlaneRec, PointRec, RelationRec, RollbackBar, SideRec, SketchRec, SourceRec,
};
use crate::{
    BodyMarks, ComponentTree, DocMeta, DocSettings, DocView, Document, Id, IdAlloc, Sections, SpecSource, Store,
    Timeline, value_keys,
};

/// Which build of the program wrote a file: a stamp of the file, passed to the writer, never a property of the
/// document. Kept for diagnosis of a file a person sends in; the reader does not act on it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Producer {
    /// The build as the program names itself: name, version and platform.
    pub build: String,
}

/// What a document file holds: one field per authored part of a [`Document`], every map ordered by id.
///
/// The fields are public because a file is unchecked data until [`from_file`] has read it: the bundle fills in the
/// bytes of the embedded originals, and a test spoils a field to see the reader refuse it. Unknown fields are refused,
/// so a misspelt or retired field is reported, not dropped in silence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentFile {
    /// The build that wrote the file.
    pub saved_by: Producer,
    /// The next id the document's allocator hands out. The reader's allocator starts past both this and every id in
    /// the file ([`IdAlloc::past`]), so a file edited by hand cannot make it hand out an id in use.
    pub next_id: u64,
    /// The properties the person writes.
    pub meta: DocMeta,
    /// The units.
    pub settings: DocSettings,
    /// The global parameters.
    pub params: BTreeMap<Id<ParamRec>, ParamRec>,
    /// The names given to values other than parameters, in the order they were given.
    pub names: Vec<NameGiven>,
    /// The sketches, each with its own items.
    pub sketches: BTreeMap<Id<SketchRec>, SketchRec>,
    /// The timeline: the nodes, their order and the rollback bar.
    pub timeline: TimelineFile,
    /// The datum planes.
    pub planes: BTreeMap<Id<PlaneRec>, PlaneRec>,
    /// The datum points.
    pub points: BTreeMap<Id<PointRec>, PointRec>,
    /// The datum axes.
    pub axes: BTreeMap<Id<AxisRec>, AxisRec>,
    /// The parts and assemblies and which of them is the root.
    pub components: ComponentsFile,
    /// The mate connectors.
    pub connectors: BTreeMap<Id<ConnectorRec>, ConnectorRec>,
    /// The joints.
    pub joints: BTreeMap<Id<JointRec>, JointRec>,
    /// The mates (groups, widths, tangents).
    pub mates: BTreeMap<Id<MateRec>, MateRec>,
    /// The relations between joints.
    pub relations: BTreeMap<Id<RelationRec>, RelationRec>,
    /// The patterns of components.
    pub comp_patterns: BTreeMap<Id<CompPatternRec>, CompPatternRec>,
    /// The references into another component's geometry.
    pub external_refs: BTreeMap<Id<ExternalRefRec>, ExternalRefRec>,
    /// The embedded originals of imports, without their bytes in the text.
    pub sources: BTreeMap<Id<SourceRec>, SourceEntry>,
    /// The free contours, standing outside every sketch; none in a file that has none.
    #[serde(default)]
    pub free_contours: BTreeMap<Id<FreeContourRec>, FreeContourRec>,
    /// The colours files gave to parts, faces and triangles.
    pub colours: Colours,
    /// The names kept for bodies; none in a file that keeps none.
    #[serde(default, skip_serializing_if = "BodyMarks::is_empty")]
    pub body_marks: BodyMarks,
    /// The sections add-ons keep, byte for byte. Not written into the document text: the bundle writes each as files
    /// of its own (`workbenches/<code>.ron` and its side files) and puts them back after [`from_ron`], as it does the
    /// bytes of the embedded originals.
    #[serde(skip)]
    pub sections: BTreeMap<Code, crate::Section>,
}

/// The timeline as the file holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimelineFile {
    /// The node ids in building order. The audit checks that it lists every node once.
    pub order: Vec<Id<Node>>,
    /// The nodes by id.
    pub nodes: BTreeMap<Id<Node>, Node>,
    /// The one bar of a file written before every part had a bar of its own, read into the bars of the parts: after a
    /// node into the bar of its part, at the start into the bar of every part. Written only at the end, so never.
    #[serde(default = "bar_at_end", skip_serializing_if = "bar_is_at_end")]
    pub bar: RollbackBar,
    /// The bars of the parts rolled back; a part not listed has its bar at the end.
    #[serde(default)]
    pub bars: Vec<PartBar>,
}

/// The bar a file of no `bar` holds: at the end.
fn bar_at_end() -> RollbackBar {
    RollbackBar::AtEnd
}

/// Whether the one bar of an older file stands at the end, so it is not written.
fn bar_is_at_end(bar: &RollbackBar) -> bool {
    *bar == RollbackBar::AtEnd
}

/// THE BARS OF THE PARTS a file holds, the one bar of an older file read as it was built: that bar put aside every node
/// below it, of every part, so each part with a node below it is rolled back to its last node above it, to its start
/// when none is above; at the start, every part that holds a node is. A bar after a node the file does not hold puts
/// nothing aside, as the older program built it. The bars of the file come after it, a bar at the end or of a part of
/// no node not kept, and a bar after a sketch or a datum stood among the operations
/// ([`crate::document::among_operations`]).
fn bars_read(timeline: &TimelineFile) -> BTreeMap<Id<ComponentRec>, RollbackBar> {
    let part_of = |id: &Id<Node>| timeline.nodes.get(id).map(|node| node.part);
    let parts: BTreeSet<Id<ComponentRec>> = timeline.nodes.values().map(|node| node.part).collect();
    let mut bars = BTreeMap::new();
    let below = match timeline.bar {
        RollbackBar::After(held) => timeline.order.iter().position(|id| *id == held).map(|at| at + 1),
        RollbackBar::AtStart => Some(0),
        RollbackBar::AtEnd => None,
    };
    if let Some(below) = below {
        let above = timeline.order.get(..below).unwrap_or(&[]);
        let under = timeline.order.get(below..).unwrap_or(&[]);
        for part in &parts {
            if !under.iter().any(|id| part_of(id) == Some(*part)) {
                continue;
            }
            let last = above.iter().rev().find(|id| part_of(id) == Some(*part));
            bars.insert(*part, last.map_or(RollbackBar::AtStart, |id| RollbackBar::After(*id)));
        }
    }
    for PartBar { part, bar } in &timeline.bars {
        if *bar == RollbackBar::AtEnd || !parts.contains(part) {
            bars.remove(part);
        } else {
            bars.insert(*part, *bar);
        }
    }
    stood_among_operations(timeline, &mut bars);
    bars
}

/// Each bar of `bars` a file holds after a sketch or a datum stood after the operation above it, as every write of a
/// bar stands it ([`crate::document::among_operations`]).
fn stood_among_operations(timeline: &TimelineFile, bars: &mut BTreeMap<Id<ComponentRec>, RollbackBar>) {
    let parts: Vec<Id<ComponentRec>> = bars.keys().copied().collect();
    for part in parts {
        if let Some(bar) = bars.get_mut(&part) {
            let asked = PartBar { part, bar: *bar };
            *bar = crate::document::among_operations(&timeline.order, |id| timeline.nodes.get(&id), asked);
        }
    }
}

/// The component tree as the file holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentsFile {
    /// The root assembly.
    pub root: Id<ComponentRec>,
    /// Every component by id.
    pub items: BTreeMap<Id<ComponentRec>, ComponentRec>,
    /// The part or assembly the person worked in when the file was saved; opening the file goes back there, as the
    /// released program did with its `active_component`. `None`: the root. Not part of the document: moving into a
    /// component is no edit, so [`to_file`] writes `None` and the writer of the bundle sets it.
    #[serde(default)]
    pub opened_in: Option<Id<ComponentRec>>,
}

/// An embedded original of an import as the file holds it: its names in the text, its bytes beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceEntry {
    /// The original file name, for example `frame.dxf`.
    pub file_name: String,
    /// The extension the bundle stores the bytes under, for example `dxf`.
    pub extension: String,
    /// The bytes of the file. Not written into the document text: a drawing of megabytes would make the text
    /// unreadable and every save a rewrite of it. Empty after [`from_ron`] until the bundle puts them back.
    #[serde(skip)]
    pub bytes: Arc<[u8]>,
    /// The files it read beside itself ([`SourceRec::side`]), their bytes beside the text as the original's are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub side: Vec<SideEntry>,
}

/// A file an embedded original reads beside itself, as the file holds it: its name in the text, its bytes beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideEntry {
    /// The name the original gives it.
    pub name: String,
    /// The bytes. Not written into the document text; empty after [`from_ron`] until the bundle puts them back.
    #[serde(skip)]
    pub bytes: Arc<[u8]>,
}

/// A document read from a file, with what the file says beside it.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The document, audited.
    pub document: Document,
    /// The `next_id` the file stored, for [`crate::History::from_loaded`].
    pub next_id: u64,
    /// The build that wrote the file.
    pub saved_by: Producer,
    /// The component the file was saved in, when it is one of the document's ([`ComponentsFile::opened_in`]).
    pub opened_in: Option<Id<ComponentRec>>,
}

/// The file of a document: every authored part, the allocator's next id and the stamp of the build writing it.
///
/// The document is destructured field by field, so a part added to [`Document`] does not compile until the file has
/// decided where it goes.
#[must_use]
pub fn to_file(doc: &Document, producer: &Producer, ids: &IdAlloc) -> DocumentFile {
    let DocFields {
        meta,
        settings,
        params,
        names,
        sketches,
        timeline,
        planes,
        points,
        axes,
        components,
        connectors,
        joints,
        mates,
        relations,
        comp_patterns,
        external_refs,
        sources,
        free_contours,
        colours,
        body_marks,
        sections,
    } = doc.fields();
    let named = names.given().to_vec();
    let mut embedded = BTreeMap::new();
    for source in sources.iter() {
        let entry = SourceEntry {
            file_name: source.file_name.clone(),
            extension: source.extension.clone(),
            bytes: Arc::clone(&source.bytes),
            side: source
                .side
                .iter()
                .map(|side| SideEntry { name: side.name.clone(), bytes: Arc::clone(&side.bytes) })
                .collect(),
        };
        embedded.insert(source.id, entry);
    }
    DocumentFile {
        saved_by: producer.clone(),
        next_id: ids.stored_next(),
        meta: meta.clone(),
        settings: *settings,
        params: map_of(params),
        names: named,
        sketches: map_of(sketches),
        timeline: TimelineFile {
            order: timeline.order().to_vec(),
            nodes: map_of(timeline.nodes()),
            bar: RollbackBar::AtEnd,
            bars: timeline.bars().collect(),
        },
        planes: map_of(planes),
        points: map_of(points),
        axes: map_of(axes),
        components: ComponentsFile { root: components.root(), items: map_of(components.store()), opened_in: None },
        connectors: map_of(connectors),
        joints: map_of(joints),
        mates: map_of(mates),
        relations: map_of(relations),
        comp_patterns: map_of(comp_patterns),
        external_refs: map_of(external_refs),
        sources: embedded,
        free_contours: map_of(free_contours),
        colours: Colours::clone(colours),
        body_marks: BodyMarks::clone(body_marks),
        sections: sections.map().clone(),
    }
}

/// The document a file holds, checked.
///
/// The checks run in a fixed order, so one file gets one answer: every number finite and nothing nested past
/// [`Limits::MAX_FILE_DEPTH`] (the first place met, in the order of the file); then [`Document::audit`]; then every
/// value stored as a plain number against the spec `specs` declares for it, as the field and Apply judge it. A value
/// stored as a formula over names is not judged here: what it comes to depends on other values, and the evaluation
/// reports it as a fault of that value, which the person can mend in the open document.
///
/// # Errors
///
/// [`LoadError::NotFinite`], [`LoadError::TooDeep`], [`LoadError::Broken`] with every fault of the audit, or
/// [`LoadError::OutOfRange`] for the first value outside its spec.
pub fn from_file(file: DocumentFile, specs: &dyn SpecSource) -> Result<Loaded, LoadError> {
    probe::check(&file, Limits::MAX_FILE_DEPTH)?;
    let DocumentFile {
        saved_by,
        next_id,
        meta,
        settings,
        params,
        names,
        sketches,
        timeline,
        planes,
        points,
        axes,
        components,
        connectors,
        joints,
        mates,
        relations,
        comp_patterns,
        external_refs,
        sources,
        free_contours,
        colours,
        body_marks,
        sections,
    } = file;
    let opened_in = components.opened_in.filter(|id| components.items.contains_key(id));
    let mut named = Names::default();
    for NameGiven { name, key } in names {
        let _before = named.give(name, key);
    }
    let mut embedded = BTreeMap::new();
    for (id, entry) in sources {
        let SourceEntry { file_name, extension, bytes, side } = entry;
        let side = side.into_iter().map(|SideEntry { name, bytes }| SideRec { name, bytes }).collect();
        embedded.insert(id, SourceRec { id, file_name, extension, bytes, side });
    }
    let bars = bars_read(&timeline);
    let document = Document::from_parts(DocParts {
        meta,
        settings,
        params: store_of(params),
        names: named,
        sketches: store_of(sketches),
        timeline: Timeline::new(timeline.order, store_of(timeline.nodes), bars),
        planes: store_of(planes),
        points: store_of(points),
        axes: store_of(axes),
        components: ComponentTree::new(store_of(components.items), components.root),
        connectors: store_of(connectors),
        joints: store_of(joints),
        mates: store_of(mates),
        relations: store_of(relations),
        comp_patterns: store_of(comp_patterns),
        external_refs: store_of(external_refs),
        sources: store_of(embedded),
        free_contours: store_of(free_contours),
        colours,
        body_marks,
        sections: Sections::of(sections),
    });
    let faults = document.audit();
    if !faults.is_empty() {
        return Err(LoadError::Broken { faults });
    }
    judge_literals(document.view(), specs)?;
    Ok(Loaded { document, next_id, saved_by, opened_in })
}

/// The text of a file, as the document file stores it.
///
/// The writer refuses what the reader would refuse: a number that is not finite or nesting past
/// [`Limits::MAX_FILE_DEPTH`] is found before writing, and the text written is read back once before it is handed out.
/// Reported behaviour: a selection of 52 edges was written as 51 levels of nesting, the file saved, and it never opened
/// again.
///
/// # Errors
///
/// [`LoadError::NotFinite`] or [`LoadError::TooDeep`] for the file, or the error reading the written text back gave.
pub fn to_ron(file: &DocumentFile) -> Result<String, LoadError> {
    probe::check(file, Limits::MAX_FILE_DEPTH)?;
    let text = ron::Options::default()
        .to_string_pretty(file, ron::ser::PrettyConfig::default())
        .map_err(|refused| LoadError::Syntax { message: refused.to_string() })?;
    from_ron(&text)?;
    Ok(text)
}

/// A file read from its text, not yet checked: [`from_file`] checks it. The bytes of the embedded originals are empty
/// until the bundle puts them back.
///
/// # Errors
///
/// [`LoadError::TooDeep`] at the place in the text where the reader passed [`Limits::MAX_FILE_DEPTH`];
/// [`LoadError::Syntax`] for any other text the schema does not read, an old shape of the file included. A formula
/// whose text does not read - nested past [`Limits::MAX_FORMULA_DEPTH`], or written wrong by hand - leaves the file
/// readable: it keeps its text and names its error wherever it is evaluated, as the released program named it.
pub fn from_ron(text: &str) -> Result<DocumentFile, LoadError> {
    ron::Options::default()
        .with_recursion_limit(Limits::MAX_FILE_DEPTH)
        .from_str(text)
        .map_err(|refused| read_error(&refused))
}

/// The [`LoadError`] of a refusal of the text reader.
fn read_error(refused: &ron::error::SpannedError) -> LoadError {
    let at = FieldPath::Text(TextSpot { line: refused.span.start.line, column: refused.span.start.col });
    if refused.code == ron::Error::ExceededRecursionLimit {
        return LoadError::TooDeep { at, limit: Limits::MAX_FILE_DEPTH };
    }
    LoadError::Syntax { message: refused.to_string() }
}

/// Every value stored as a plain number, judged against its declared spec; the first outside it refuses the file.
fn judge_literals(view: DocView<'_>, specs: &dyn SpecSource) -> Result<(), LoadError> {
    for keyed in value_keys(&view) {
        let Some(number) = keyed.value.input().plain_number() else { continue };
        if let Err(error) = specs.spec(view, &keyed.key).judge(number) {
            return Err(LoadError::OutOfRange { at: FieldPath::Value(keyed.key), error });
        }
    }
    Ok(())
}

/// The records of a store as an ordered map by id.
fn map_of<T: Clone>(store: &Store<T>) -> BTreeMap<Id<T>, T> {
    let mut map = BTreeMap::new();
    for id in store.ids() {
        if let Some(record) = store.get(id) {
            map.insert(id, record.clone());
        }
    }
    map
}

/// A store holding the records of an ordered map.
fn store_of<T: Clone>(map: BTreeMap<Id<T>, T>) -> Store<T> {
    let mut store = Store::default();
    *store.map_mut() = map;
    store
}
