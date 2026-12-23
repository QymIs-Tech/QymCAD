//! Every invariant of a document, checked in one place: [`Document::audit`].
//!
//! The loader runs it on every file read, the history checks what every edit wrote in a debug build
//! ([`Document::audit_since`]), and every test that changes a document runs it after each step. A fault is a fact
//! about the document as it stands, never a refusal of a request: the request that would leave one is refused with the
//! faults it would leave ([`crate::RefusalCode::Broken`]).
//!
//! What is checked: every id is stored under itself and used once; every structural reference resolves, and the items
//! of a sketch refer only to items of the same sketch; a record never reads one that stands later in the timeline;
//! the timeline lists every node once and every sketch, datum and pattern of components is held by one node; sketch
//! items keep their shapes (dimensions, figures, splines, offsets, contour nesting); stored queries are within their
//! depth; stored numbers are finite (a direction is made of length one as it is read); parameter names are unique;
//! the component tree has one root assembly and no loop; joints, mates, relations, patterns of components and external
//! references keep their rules.
//!
//! An input of building that is gone (the sketch of a deleted plane, the body of a deleted node) is not a fault: the
//! reader stays and its rebuild is red with the named cause. Only references that are part of a record's structure
//! must resolve.
//!
//! The topological names references hold are checked against the derived table of names by
//! [`crate::NameTable::audit`], which the rebuild that owns the table runs.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use crate::record::{RecordEntry, each_record, held_by, is_sketch_item, raw_of};
use crate::records::{NameId, SketchRec};
use crate::{AnyId, DocView, Document, Id};

mod assembly;
mod ids;
mod names;
mod since;
mod sketch;
mod timeline;
mod values;

pub use since::KeptReferrers;

/// The deepest a stored topological query may nest. A selection is stored flat however many elements it holds
/// ([`crate::TopoQuery::Picks`]); descriptions nest a few levels ("the edges between these faces and those"). The
/// file reader reads the whole document through one recursion limit of 128 levels, and a query stands about ten
/// levels down in it, so a query of 64 levels is still read back; a deeper one would save and never open again.
pub const MAX_QUERY_DEPTH: usize = 64;

/// One thing wrong with a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// What is wrong.
    pub code: FaultCode,
    /// Where.
    pub at: FaultPlace,
    /// The facts that go with it.
    pub facts: FaultFacts,
}

/// Where a fault is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FaultPlace {
    /// A record.
    Record(AnyId),
    /// The document as a whole: the name table, the rollback bar, the colours, the component tree without a root.
    Document,
}

/// The facts that go with a fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaultFacts {
    /// None beyond the code.
    None,
    /// The record the fault concerns besides its place: the missing record, the record read too late, the other
    /// holder of an id.
    Reference {
        /// The record.
        to: AnyId,
    },
    /// How many were found.
    Count {
        /// The count.
        found: usize,
    },
    /// How many were found against how many there should be.
    Expected {
        /// The count found.
        found: usize,
        /// The count there should be.
        expected: usize,
    },
    /// The topological names concerned.
    Names {
        /// The names.
        names: Vec<NameId>,
    },
    /// How deep something nests against its limit.
    Depth {
        /// The depth found.
        depth: usize,
        /// The limit.
        limit: usize,
    },
}

/// What is wrong. One code per invariant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FaultCode {
    /// A record is stored under an id other than its own.
    IdMismatch,
    /// One id is used by two records.
    IdTwice,
    /// A structural reference names a record that does not exist.
    Dangling,
    /// An item of a sketch refers to an item of another sketch.
    ElsewhereInSketch,
    /// A constraint carries a dimension and is not one of the eight dimension kinds, or is one and carries none.
    DimensionMismatch,
    /// A curve of a figure's frame (a side, a diagonal, the circle of a polygon) is not among the figure's curves.
    FigureFrame,
    /// A spline has fewer than two nodes.
    SplineTooShort,
    /// The dimension driving an offset is not a curve distance.
    OffsetDimension,
    /// A contour lies inside itself through its chain of parents.
    ContourLoop,
    /// The curves of a free contour do not make a contour: none, one not finite, or an end that does not meet the
    /// next start.
    FreeContourBroken,
    /// A sketch, datum or pattern of components is held by no node of the timeline, or by several.
    HolderNodes,
    /// The order of the timeline does not list every node exactly once.
    TimelineOrder,
    /// An operation reads an operation that stands later in the timeline, itself or through sketches and datums, or
    /// nodes read one another round.
    ReadsLater,
    /// A node that makes or changes a body belongs to an assembly, which holds no body of its own.
    BodyInAssembly,
    /// The name table holds names under ids that are not their hashes. Found by [`crate::NameTable::audit`].
    NameMisfiled,
    /// The name table records a merge between names it does not hold, or one that follows another merge. Found by
    /// [`crate::NameTable::audit`].
    AbsorptionDangling,
    /// A reference holds a topological name the table does not know. Found by [`crate::NameTable::audit`].
    NameUnknown,
    /// A stored topological query nests deeper than [`MAX_QUERY_DEPTH`].
    QueryTooDeep,
    /// A stored number is not finite.
    NotFinite,
    /// Two parameters have the same name.
    ParamNameTwice,
    /// A joint slot's lower limit is above its upper limit.
    LimitsCrossed,
    /// The triangle colours of a part name a colour outside their palette, or the palette is too large.
    PaletteUnsound,
    /// The document has no root component, or several.
    RootCount,
    /// The root component is a part.
    RootNotAssembly,
    /// A component is its own ancestor.
    ParentLoop,
    /// Components nest deeper than [`qymcad_value::Limits::MAX_COMPONENT_DEPTH`].
    TreeTooDeep,
    /// A component stands in a part; components stand only in assemblies.
    ParentNotAssembly,
    /// A connector made for one joint or one width mate is used by none of them, or by several.
    OfJointUse,
    /// A joint joins a connector to itself.
    JointSameConnector,
    /// A group mate holds fewer than two distinct components.
    GroupTooFew,
    /// A width mate's two walls and tab are not three distinct connectors.
    WidthNotDistinct,
    /// A relation ties a slot to itself.
    RelationSlotsSame,
    /// A relation ties slots of one joint where its kind ties two joints, or the other way round.
    RelationJoints,
    /// The source or a copy of a pattern of components does not stand in the pattern's assembly.
    PatternParent,
    /// The source of a pattern of components is the root.
    PatternSource,
    /// The copies of a pattern of components repeat, or include the source.
    PatternCopies,
    /// A pattern of components holds a number of copies other than its total less one, or a total below two.
    PatternCount,
    /// An external reference reads the geometry of the component that consumes it.
    ExternalOwnSource,
}

impl FaultCode {
    /// Every code, for a table test over all of them.
    pub const ALL: [FaultCode; 38] = [
        FaultCode::IdMismatch,
        FaultCode::IdTwice,
        FaultCode::Dangling,
        FaultCode::ElsewhereInSketch,
        FaultCode::DimensionMismatch,
        FaultCode::FigureFrame,
        FaultCode::SplineTooShort,
        FaultCode::OffsetDimension,
        FaultCode::ContourLoop,
        FaultCode::FreeContourBroken,
        FaultCode::HolderNodes,
        FaultCode::TimelineOrder,
        FaultCode::ReadsLater,
        FaultCode::BodyInAssembly,
        FaultCode::NameMisfiled,
        FaultCode::AbsorptionDangling,
        FaultCode::NameUnknown,
        FaultCode::QueryTooDeep,
        FaultCode::NotFinite,
        FaultCode::ParamNameTwice,
        FaultCode::LimitsCrossed,
        FaultCode::PaletteUnsound,
        FaultCode::RootCount,
        FaultCode::RootNotAssembly,
        FaultCode::ParentLoop,
        FaultCode::TreeTooDeep,
        FaultCode::ParentNotAssembly,
        FaultCode::OfJointUse,
        FaultCode::JointSameConnector,
        FaultCode::GroupTooFew,
        FaultCode::WidthNotDistinct,
        FaultCode::RelationSlotsSame,
        FaultCode::RelationJoints,
        FaultCode::PatternParent,
        FaultCode::PatternSource,
        FaultCode::PatternCopies,
        FaultCode::PatternCount,
        FaultCode::ExternalOwnSource,
    ];

    /// The catalogue key of the code.
    #[must_use]
    pub fn key(self) -> Key {
        match self {
            FaultCode::IdMismatch => key!("fault-id-mismatch"),
            FaultCode::IdTwice => key!("fault-id-twice"),
            FaultCode::Dangling => key!("fault-dangling"),
            FaultCode::ElsewhereInSketch => key!("fault-elsewhere-in-sketch"),
            FaultCode::DimensionMismatch => key!("fault-dimension-mismatch"),
            FaultCode::FigureFrame => key!("fault-figure-frame"),
            FaultCode::SplineTooShort => key!("fault-spline-too-short"),
            FaultCode::OffsetDimension => key!("fault-offset-dimension"),
            FaultCode::ContourLoop => key!("fault-contour-loop"),
            FaultCode::FreeContourBroken => key!("fault-free-contour-broken"),
            FaultCode::HolderNodes => key!("fault-holder-nodes"),
            FaultCode::TimelineOrder => key!("fault-timeline-order"),
            FaultCode::ReadsLater => key!("fault-reads-later"),
            FaultCode::BodyInAssembly => key!("fault-body-in-assembly"),
            FaultCode::NameMisfiled => key!("fault-name-misfiled"),
            FaultCode::AbsorptionDangling => key!("fault-absorption-dangling"),
            FaultCode::NameUnknown => key!("fault-name-unknown"),
            FaultCode::QueryTooDeep => key!("fault-query-too-deep"),
            FaultCode::NotFinite => key!("fault-not-finite"),
            FaultCode::ParamNameTwice => key!("fault-param-name-twice"),
            FaultCode::LimitsCrossed => key!("fault-limits-crossed"),
            FaultCode::PaletteUnsound => key!("fault-palette-unsound"),
            FaultCode::RootCount => key!("fault-root-count"),
            FaultCode::RootNotAssembly => key!("fault-root-not-assembly"),
            FaultCode::ParentLoop => key!("fault-parent-loop"),
            FaultCode::TreeTooDeep => key!("fault-tree-too-deep"),
            FaultCode::ParentNotAssembly => key!("fault-parent-not-assembly"),
            FaultCode::OfJointUse => key!("fault-of-joint-use"),
            FaultCode::JointSameConnector => key!("fault-joint-same-connector"),
            FaultCode::GroupTooFew => key!("fault-group-too-few"),
            FaultCode::WidthNotDistinct => key!("fault-width-not-distinct"),
            FaultCode::RelationSlotsSame => key!("fault-relation-slots-same"),
            FaultCode::RelationJoints => key!("fault-relation-joints"),
            FaultCode::PatternParent => key!("fault-pattern-parent"),
            FaultCode::PatternSource => key!("fault-pattern-source"),
            FaultCode::PatternCopies => key!("fault-pattern-copies"),
            FaultCode::PatternCount => key!("fault-pattern-count"),
            FaultCode::ExternalOwnSource => key!("fault-external-own-source"),
        }
    }
}

impl Said for Fault {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.code.key());
        match &self.facts {
            FaultFacts::None | FaultFacts::Reference { to: _ } => phrase,
            FaultFacts::Count { found } => phrase.with("found", Arg::count(*found)),
            FaultFacts::Expected { found, expected } => {
                phrase.with("found", Arg::count(*found)).with("expected", Arg::count(*expected))
            }
            FaultFacts::Names { names } => phrase.with("count", Arg::count(names.len())),
            FaultFacts::Depth { depth, limit } => {
                phrase.with("depth", Arg::count(*depth)).with("limit", Arg::count(*limit))
            }
        }
    }

    fn tone(&self) -> Tone {
        Tone::Error
    }
}

impl Document {
    /// Every fault of the document, in the order the checks run; empty for a sound document.
    #[must_use]
    pub fn audit(&self) -> Vec<Fault> {
        let view = self.view();
        let mut entries = Vec::new();
        each_record(view, &mut |entry| entries.push(entry));
        audited(view, &entries, &Census::of(&entries))
    }
}

/// The faults the checks find, those of single records looked for among `entries`.
fn audited(view: DocView<'_>, entries: &[RecordEntry<'_>], census: &Census<'_>) -> Vec<Fault> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordAudited, entries.len());
    let mut faults = Faults::default();
    ids::check(view, entries, census, &mut faults);
    sketch::check(view, entries, &mut faults);
    timeline::check(view, &mut faults);
    values::check(view, entries, &mut faults);
    assembly::check(view, &mut faults);
    faults.list
}

/// The faults found so far.
#[derive(Default)]
pub(crate) struct Faults {
    list: Vec<Fault>,
}

impl Faults {
    /// Records a fault.
    pub(crate) fn say(&mut self, code: FaultCode, at: FaultPlace, facts: FaultFacts) {
        self.list.push(Fault { code, at, facts });
    }

    /// Records a fault of a record with no facts beyond its code.
    pub(crate) fn plain(&mut self, code: FaultCode, at: AnyId) {
        self.say(code, FaultPlace::Record(at), FaultFacts::None);
    }
}

/// Where a record lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Home {
    /// Outside every sketch.
    Outside,
    /// Inside this sketch.
    Sketch(Id<SketchRec>),
}

impl Home {
    /// The sketch, for an item of a sketch.
    pub(crate) fn sketch(self) -> Option<Id<SketchRec>> {
        match self {
            Home::Outside => None,
            Home::Sketch(sketch) => Some(sketch),
        }
    }
}

/// Where every record lives: whether it exists, and the sketch an item lives in.
pub(crate) struct Census<'a> {
    /// The own id of every entry -> the sketch it lives in, for the items of a sketch. Asked only by id: hashed, as
    /// every reference of every record is looked up here (a sketch of 4096 rectangles audited in 0.1 s a step this way).
    homes: rustc_hash::FxHashMap<AnyId, Home>,
    /// Where the items not among the entries are looked up; `None` where the entries are every record.
    others: Option<Others<'a>>,
}

/// The document an item not among the entries is looked up in.
#[derive(Clone, Copy)]
pub(crate) struct Others<'a> {
    /// The document.
    view: DocView<'a>,
    /// The numbers the entries were asked by: an item of one of them is among the entries or does not exist.
    asked: &'a BTreeSet<u64>,
}

impl<'a> Census<'a> {
    /// The census of a document whose every record is in `entries`.
    pub(crate) fn of(entries: &[RecordEntry<'_>]) -> Census<'a> {
        let mut homes = rustc_hash::FxHashMap::default();
        homes.reserve(entries.len());
        for entry in entries {
            homes.insert(entry.id(), entry.sketch().map_or(Home::Outside, Home::Sketch));
        }
        Census { homes, others: None }
    }

    /// The census of `entries`, the items not among them looked up in `others`.
    pub(crate) fn among(entries: &[RecordEntry<'_>], others: Others<'a>) -> Census<'a> {
        Census { others: Some(others), ..Census::of(entries) }
    }

    /// Whether a record with this id exists.
    pub(crate) fn exists(&self, id: AnyId) -> bool {
        self.home(id).is_some()
    }

    /// Where an existing record lives; `None` when the record does not exist.
    pub(crate) fn home(&self, id: AnyId) -> Option<Home> {
        if let Some(home) = self.homes.get(&id) {
            return Some(*home);
        }
        let Others { view, asked } = self.others?;
        if !is_sketch_item(id) || asked.contains(&raw_of(id)) {
            return None;
        }
        view.sketch_of(id).map(Home::Sketch)
    }
}
