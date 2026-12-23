//! The edit transaction: the only place a mutable document exists.
//!
//! An [`Edit`] holds a draft: a copy of the revision it started from, whose stores are shared with that revision until
//! the edit first touches one ([`Store`] copies on write). It is created only by [`crate::History`] (`pub(crate)`), and
//! it lives only inside one call of [`crate::History::run`] or of a gesture update: there is no edit to forget to close,
//! no nested edit, and no commit on drop. Whatever the body of the run does, the draft becomes a revision only through
//! the history's one commit pipeline, or is dropped.
//!
//! Writes go through one accessor per store. Each returns a guard over that store alone and records the store in
//! [`Touched`], so the commit knows what changed without comparing documents, and a check can say which stores an
//! operation wrote. The guards keep what the store alone can keep: ids unique ([`StoreEdit::insert`]), the component
//! tree acyclic with one root ([`ComponentEdit`]), the timeline order respecting what each node reads
//! ([`TimelineEdit`]).

use core::ops::Deref;
use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::records::{
    AxisRec, Colours, CompPatternRec, ComponentRec, ConnectorRec, ConstraintRec, ContourRec, EntityRec, ExternalRefRec,
    FigureRec, FreeContourRec, JointRec, MateRec, Node, NoteRec, OffsetRec, ParamRec, PatternRec, PlaneRec, PointRec,
    ProjectionRec, RelationRec, SketchPointRec, SketchRec, SourceRec, TextRec,
};
use crate::{
    BodyMarks, DocMeta, DocSettings, DocState, DocView, Document, Id, IdAlloc, Names, Refusal, RefusalCode,
    RefusalPlace, Sections, Store, StructureRefusal, Units,
};

mod components;
mod timeline;

pub use components::*;
pub use timeline::*;

/// The name of an undo step: a catalogue key with typed arguments, turned into words only by the UI. History holds
/// no translated text, so a step made in one language reads right after the language changes.
#[derive(Clone, Debug, PartialEq)]
pub struct OpName {
    /// What the step is called.
    pub phrase: Phrase,
}

impl OpName {
    /// A step name from a phrase.
    #[must_use]
    pub fn new(phrase: Phrase) -> OpName {
        OpName { phrase }
    }
}

/// One part of a document as an edit writes it: a store, or one of the parts that are not stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StoreKind {
    /// The document's properties ([`DocMeta`]).
    Meta,
    /// Units and quality ([`DocSettings`]).
    Settings,
    /// The global parameters.
    Params,
    /// The names of values other than parameters.
    Names,
    /// The sketches, with everything inside them.
    Sketches,
    /// The timeline: nodes, order, rollback bar.
    Timeline,
    /// The datum planes.
    Planes,
    /// The datum points.
    Points,
    /// The datum axes.
    Axes,
    /// The component tree.
    Components,
    /// The mate connectors.
    Connectors,
    /// The joints.
    Joints,
    /// The mates.
    Mates,
    /// The relations between joints.
    Relations,
    /// The patterns of components.
    CompPatterns,
    /// The references into other components' geometry.
    ExternalRefs,
    /// The embedded originals of imports.
    Sources,
    /// The free contours.
    FreeContours,
    /// The colours files gave.
    Colours,
    /// The names kept for bodies.
    BodyMarks,
    /// The sections add-ons keep.
    Sections,
}

impl StoreKind {
    /// Every part of a document, in key order.
    pub const ALL: [StoreKind; 21] = [
        StoreKind::Meta,
        StoreKind::Settings,
        StoreKind::Params,
        StoreKind::Names,
        StoreKind::Sketches,
        StoreKind::Timeline,
        StoreKind::Planes,
        StoreKind::Points,
        StoreKind::Axes,
        StoreKind::Components,
        StoreKind::Connectors,
        StoreKind::Joints,
        StoreKind::Mates,
        StoreKind::Relations,
        StoreKind::CompPatterns,
        StoreKind::ExternalRefs,
        StoreKind::Sources,
        StoreKind::FreeContours,
        StoreKind::Colours,
        StoreKind::BodyMarks,
        StoreKind::Sections,
    ];
}

/// The parts of a document an edit wrote (or took for writing).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    stores: BTreeSet<StoreKind>,
}

impl Touched {
    /// Whether part `kind` alone was written.
    #[must_use]
    pub fn only(&self, kind: StoreKind) -> bool {
        self.stores.len() == 1 && self.stores.contains(&kind)
    }

    /// Whether part `kind` was written.
    #[must_use]
    pub fn contains(&self, kind: StoreKind) -> bool {
        self.stores.contains(&kind)
    }

    /// The parts written, in key order.
    pub fn kinds(&self) -> impl Iterator<Item = StoreKind> + '_ {
        self.stores.iter().copied()
    }

    /// Whether nothing was written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stores.is_empty()
    }

    fn mark(&mut self, kind: StoreKind) {
        self.stores.insert(kind);
    }
}

/// A record kept in a [`Store`]: it carries its own id, so the store can check that every id is used once.
pub trait Stored: Clone {
    /// The record's id.
    fn id(&self) -> Id<Self>;
}

/// Implements [`Stored`] for record types whose id is their `id` field.
macro_rules! stored_by_id_field {
    ($($record:ty),* $(,)?) => {
        $(
            impl Stored for $record {
                fn id(&self) -> Id<$record> {
                    self.id
                }
            }
        )*
    };
}

stored_by_id_field!(
    ParamRec,
    SketchRec,
    SketchPointRec,
    EntityRec,
    ConstraintRec,
    FigureRec,
    PatternRec,
    TextRec,
    NoteRec,
    ProjectionRec,
    OffsetRec,
    ContourRec,
    Node,
    PlaneRec,
    PointRec,
    AxisRec,
    ComponentRec,
    ConnectorRec,
    JointRec,
    MateRec,
    RelationRec,
    CompPatternRec,
    ExternalRefRec,
    SourceRec,
    FreeContourRec,
);

/// A record was inserted under an id its store already holds. Ids come from [`Edit::new_id`], so this is a fault of
/// the operation that built the record, not of the person; it is refused rather than overwriting the other record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdTaken {
    /// The id already in use.
    pub raw: u64,
}

impl Said for IdTaken {
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("edit-id-taken")).with("id", Arg::count(self.raw))
    }

    fn tone(&self) -> Tone {
        Tone::Error
    }
}

impl From<IdTaken> for Refusal {
    fn from(taken: IdTaken) -> Refusal {
        Refusal { cause: RefusalCode::Structure(StructureRefusal::IdTaken { raw: taken.raw }), at: RefusalPlace::Whole }
    }
}

/// Records part `kind` as written when a guard actually writes.
struct Mark<'e> {
    touched: &'e mut Touched,
    kind: StoreKind,
}

impl Mark<'_> {
    fn hit(&mut self) {
        self.touched.mark(self.kind);
    }
}

/// The draft as it stands, read with the same getters as a [`DocView`]: an operation checks its input against the
/// draft it is writing, not against the revision it started from.
#[derive(Clone, Copy, Debug)]
pub struct DraftView<'a> {
    view: DocView<'a>,
}

impl<'a> DraftView<'a> {
    /// The draft as a plain [`DocView`], for the checks that take one.
    #[must_use]
    pub fn as_view(&self) -> DocView<'a> {
        self.view
    }
}

impl<'a> Deref for DraftView<'a> {
    type Target = DocView<'a>;

    fn deref(&self) -> &DocView<'a> {
        &self.view
    }
}

/// A write guard over one store. Made by an [`Edit`] accessor (writes are recorded in [`Touched`]) or, for a store
/// nested in a record (the points of a sketch), by [`StoreEdit::over`] on the record the edit handed out.
pub struct StoreEdit<'e, T> {
    store: &'e mut Store<T>,
    mark: Option<Mark<'e>>,
}

impl<'e, T: Stored> StoreEdit<'e, T> {
    /// A guard over a store reached through a record already taken for writing (the record's own store was marked
    /// then), or over the store of a record being built.
    pub fn over(store: &'e mut Store<T>) -> StoreEdit<'e, T> {
        StoreEdit { store, mark: None }
    }

    fn marked(store: &'e mut Store<T>, touched: &'e mut Touched, kind: StoreKind) -> StoreEdit<'e, T> {
        StoreEdit { store, mark: Some(Mark { touched, kind }) }
    }

    fn hit(&mut self) {
        if let Some(mark) = self.mark.as_mut() {
            mark.hit();
        }
    }

    /// The record with this id, read without taking the store for writing.
    #[must_use]
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.store.get(id)
    }

    /// Adds a record under the id it carries.
    ///
    /// # Errors
    ///
    /// [`IdTaken`] when the store already holds that id; the store is left as it was.
    pub fn insert(&mut self, record: T) -> Result<Id<T>, IdTaken> {
        let id = record.id();
        if self.store.contains(id) {
            return Err(IdTaken { raw: id.raw() });
        }
        self.hit();
        self.store.map_mut_at(id).insert(id, record);
        Ok(id)
    }

    /// The record with this id, to change in place. The store is copied from the revision on the first write of the
    /// edit, not before: asking for a missing id copies nothing.
    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut T> {
        if !self.store.contains(id) {
            return None;
        }
        self.hit();
        self.store.map_mut_at(id).get_mut(&id)
    }

    /// Takes a record out; answers it, or `None` when there was none.
    pub fn remove(&mut self, id: Id<T>) -> Option<T> {
        if !self.store.contains(id) {
            return None;
        }
        self.hit();
        self.store.map_mut_at(id).remove(&id)
    }
}

/// A write guard over the document's units and quality.
pub struct DocSettingsEdit<'e> {
    settings: &'e mut DocSettings,
    mark: Mark<'e>,
}

impl DocSettingsEdit<'_> {
    /// The settings as they stand in the draft.
    #[must_use]
    pub fn get(&self) -> DocSettings {
        *self.settings
    }

    /// Sets the units.
    pub fn set_units(&mut self, units: Units) {
        self.mark.hit();
        self.settings.units = units;
    }
}

/// What an edit leaves when it closes: the draft, the step's final name and what was written.
pub(crate) struct Drafted {
    pub(crate) draft: Document,
    pub(crate) name: OpName,
    pub(crate) touched: Touched,
}

/// The write transaction of one run or one gesture update. See the module documentation.
pub struct Edit<'h> {
    base: DocState,
    draft: Document,
    ids: &'h mut IdAlloc,
    name: OpName,
    touched: Touched,
}

impl<'h> Edit<'h> {
    /// Opens an edit on `base`. Only the history calls it.
    pub(crate) fn open(base: DocState, ids: &'h mut IdAlloc, name: OpName) -> Edit<'h> {
        let draft = Document::clone(&base.doc);
        Edit { base, draft, ids, name, touched: Touched::default() }
    }

    /// Closes the edit and hands its draft to the commit.
    pub(crate) fn close(self) -> Drafted {
        Drafted { draft: self.draft, name: self.name, touched: self.touched }
    }

    /// The draft as it stands: the document of the revision the edit started from while nothing is written, so a check
    /// asked first knows it for that revision and reads its values, key and check instead of working them out again.
    #[must_use]
    pub fn view(&self) -> DraftView<'_> {
        let doc = if self.touched.is_empty() { self.base.doc.as_ref() } else { &self.draft };
        DraftView { view: doc.view() }
    }

    /// The revision the edit started from.
    #[must_use]
    pub fn base(&self) -> &DocState {
        &self.base
    }

    /// A fresh id. Ids grow monotonically for the life of the document, across undo and redo and across dropped
    /// edits, so an id is never handed out twice.
    pub fn new_id<T>(&mut self) -> Id<T> {
        self.ids.fresh()
    }

    /// The name the step will carry.
    #[must_use]
    pub fn name(&self) -> &OpName {
        &self.name
    }

    /// Refines the step's name before it is committed (a delete that took dependents along says so).
    pub fn rename(&mut self, name: OpName) {
        self.name = name;
    }

    /// The parts written so far.
    #[must_use]
    pub fn touched(&self) -> &Touched {
        &self.touched
    }

    /// The global parameters.
    pub fn params(&mut self) -> StoreEdit<'_, ParamRec> {
        StoreEdit::marked(self.draft.fields_mut().params, &mut self.touched, StoreKind::Params)
    }

    /// The sketches. A sketch's own stores are written through [`StoreEdit::over`] on the sketch taken here.
    pub fn sketches(&mut self) -> StoreEdit<'_, SketchRec> {
        StoreEdit::marked(self.draft.fields_mut().sketches, &mut self.touched, StoreKind::Sketches)
    }

    /// The timeline.
    pub fn timeline(&mut self) -> TimelineEdit<'_> {
        TimelineEdit::new(&mut self.draft, Mark { touched: &mut self.touched, kind: StoreKind::Timeline })
    }

    /// The datum planes.
    pub fn planes(&mut self) -> StoreEdit<'_, PlaneRec> {
        StoreEdit::marked(self.draft.fields_mut().planes, &mut self.touched, StoreKind::Planes)
    }

    /// The datum points.
    pub fn points(&mut self) -> StoreEdit<'_, PointRec> {
        StoreEdit::marked(self.draft.fields_mut().points, &mut self.touched, StoreKind::Points)
    }

    /// The datum axes.
    pub fn axes(&mut self) -> StoreEdit<'_, AxisRec> {
        StoreEdit::marked(self.draft.fields_mut().axes, &mut self.touched, StoreKind::Axes)
    }

    /// The component tree.
    pub fn components(&mut self) -> ComponentEdit<'_> {
        ComponentEdit::new(
            self.draft.fields_mut().components,
            Mark { touched: &mut self.touched, kind: StoreKind::Components },
        )
    }

    /// The mate connectors.
    pub fn connectors(&mut self) -> StoreEdit<'_, ConnectorRec> {
        StoreEdit::marked(self.draft.fields_mut().connectors, &mut self.touched, StoreKind::Connectors)
    }

    /// The joints.
    pub fn joints(&mut self) -> StoreEdit<'_, JointRec> {
        StoreEdit::marked(self.draft.fields_mut().joints, &mut self.touched, StoreKind::Joints)
    }

    /// The mates.
    pub fn mates(&mut self) -> StoreEdit<'_, MateRec> {
        StoreEdit::marked(self.draft.fields_mut().mates, &mut self.touched, StoreKind::Mates)
    }

    /// The relations between joints.
    pub fn relations(&mut self) -> StoreEdit<'_, RelationRec> {
        StoreEdit::marked(self.draft.fields_mut().relations, &mut self.touched, StoreKind::Relations)
    }

    /// The patterns of components.
    pub fn comp_patterns(&mut self) -> StoreEdit<'_, CompPatternRec> {
        StoreEdit::marked(self.draft.fields_mut().comp_patterns, &mut self.touched, StoreKind::CompPatterns)
    }

    /// The references into other components' geometry.
    pub fn external_refs(&mut self) -> StoreEdit<'_, ExternalRefRec> {
        StoreEdit::marked(self.draft.fields_mut().external_refs, &mut self.touched, StoreKind::ExternalRefs)
    }

    /// The embedded originals of imports.
    pub fn sources(&mut self) -> StoreEdit<'_, SourceRec> {
        StoreEdit::marked(self.draft.fields_mut().sources, &mut self.touched, StoreKind::Sources)
    }

    /// The free contours.
    pub fn free_contours(&mut self) -> StoreEdit<'_, FreeContourRec> {
        StoreEdit::marked(self.draft.fields_mut().free_contours, &mut self.touched, StoreKind::FreeContours)
    }

    /// The colours files gave, to change. Taking them marks them written.
    pub fn colours(&mut self) -> &mut Colours {
        self.touched.mark(StoreKind::Colours);
        Arc::make_mut(self.draft.fields_mut().colours)
    }

    /// The names kept for bodies, to change. Taking them marks them written.
    pub fn body_marks(&mut self) -> &mut BodyMarks {
        self.touched.mark(StoreKind::BodyMarks);
        Arc::make_mut(self.draft.fields_mut().body_marks)
    }

    /// The sections add-ons keep, to change. Taking them marks them written. A section changes only through the
    /// operation of the document that writes it, so a change of a section is an undo step like any other.
    pub fn sections(&mut self) -> &mut Sections {
        self.touched.mark(StoreKind::Sections);
        Arc::make_mut(self.draft.fields_mut().sections)
    }

    /// The document's properties, to change. Taking them marks them written.
    pub fn meta(&mut self) -> &mut DocMeta {
        self.touched.mark(StoreKind::Meta);
        self.draft.fields_mut().meta
    }

    /// The document's units and quality.
    pub fn settings(&mut self) -> DocSettingsEdit<'_> {
        DocSettingsEdit {
            settings: self.draft.fields_mut().settings,
            mark: Mark { touched: &mut self.touched, kind: StoreKind::Settings },
        }
    }

    /// EVERY READER OF THE BODY `change.from` READS `change.to` INSTEAD: the nodes, the sketches seated on its faces and
    /// the projections inside them, the connectors, the references of other parts - every record holding the body,
    /// through the one walk over every record. Only the body moves: a face or an edge is read by its name, which a
    /// face the body above left as it was keeps in the body below. The name and the hidden tick of `change.from` stay
    /// with it.
    pub fn hand_body_on(&mut self, change: crate::BodyChange) {
        crate::record::repoint_every(self, change);
    }

    /// The names of values. A name is given only by the value doors, after checking it against every other name and
    /// parameter ([`crate::name_value`]); outside this crate the names can only be taken off ([`Names::take`]), which
    /// the delete of a record holding a named value does. Taking them marks them written.
    pub fn names(&mut self) -> &mut Names {
        self.touched.mark(StoreKind::Names);
        Arc::make_mut(self.draft.fields_mut().names)
    }
}
