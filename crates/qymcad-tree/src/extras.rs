//! THE ROWS OF THE TREE BESIDE THE ROWS OF RECORDS, as the released tree laid them: under the Origin the three base
//! planes of the component worked in - each a click away from a sketch on it, or the plane of the tool in hand that
//! takes one - and its origin point; under the tree the kept files of the imports, each by its name and size, to be
//! brought in again. What a row says is a phrase of the catalogue and what it asks is the request it carries; the
//! window draws the one and sends the other.

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, BasePlane, ComponentRec, DependencyIndex, DocView, Id, NameLinks, SourceRec};
use qymcad_math::Point2;
use qymcad_ops::{NewSketch, OpRequest, SketchOp, SketchSeat};
use qymcad_phrase::{Arg, Measure, Phrase, Precision, key};

/// A ROW UNDER THE ORIGIN: its words, what it says under the pointer, the request a click on it makes, and the base
/// plane it gives a tool in hand that takes a plane.
#[derive(Clone, Debug, PartialEq)]
pub struct OriginRow {
    /// The words of the row.
    pub words: Phrase,
    /// What the row says under the pointer; none for the origin point.
    pub hint: Option<Phrase>,
    /// What a click on the row asks; none for the origin point, which a click does not use.
    pub asks: Option<OpRequest>,
    /// The base plane the row stands for, which a click gives the tool in hand that takes a plane; none for the
    /// origin point.
    pub base: Option<BasePlane>,
}

/// A base plane under the Origin and its words.
struct BaseRow {
    base: BasePlane,
    words: qymcad_phrase::Key,
}

/// The base planes as the released tree listed them under the Origin.
const BASE_ROWS: [BaseRow; 3] = [
    BaseRow { base: BasePlane::Xy, words: key!("plane-xy") },
    BaseRow { base: BasePlane::Xz, words: key!("plane-xz") },
    BaseRow { base: BasePlane::Yz, words: key!("plane-yz") },
];

/// THE REQUEST OF A NEW SKETCH ON A BASE PLANE of `part`, its origin at the plane's origin: what a base plane under
/// the Origin asks and what the card of nothing picked asks - one builder for both.
#[must_use]
pub fn sketch_on_base_plane(part: Id<ComponentRec>, base: BasePlane) -> OpRequest {
    let new = NewSketch { seat: SketchSeat::World(base), part, origin: Point2::ORIGIN };
    OpRequest::Sketch(SketchOp::Create(new))
}

/// THE ROWS UNDER THE ORIGIN of the component `context`: the three base planes, each asking a sketch on it or given
/// to a tool in hand that takes a plane, then the origin point.
#[must_use]
pub fn origin_rows(context: Id<ComponentRec>) -> Vec<OriginRow> {
    let hint = Phrase::new(key!("tree-base-plane-hint"));
    let mut rows: Vec<OriginRow> = BASE_ROWS
        .iter()
        .map(|row| OriginRow {
            words: Phrase::new(row.words),
            hint: Some(hint.clone()),
            asks: Some(sketch_on_base_plane(context, row.base)),
            base: Some(row.base),
        })
        .collect();
    rows.push(OriginRow { words: Phrase::new(key!("tree-origin")), hint: None, asks: None, base: None });
    rows
}

/// THE KEPT FILES OF THE IMPORTS under the tree: their heading with their count, and a row for each.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRows {
    /// The heading.
    pub heading: Phrase,
    /// A row for each kept file, in the order the document keeps them.
    pub rows: Vec<SourceRow>,
}

/// A KEPT FILE: its name and size in words, and the file a click brings in again.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRow {
    /// The name and the size.
    pub words: Phrase,
    /// The kept file.
    pub source: Id<SourceRec>,
}

/// A kilobyte in bytes, as the released tree counted the size of a kept file.
const KILO_PER_BYTE: f64 = 1.0 / 1024.0;

/// THE KEPT FILES OF `doc` THE LEVEL `worked` SHOWS; none when it shows none. The root shows every kept file - a file
/// no import reads any more is reached there alone; an assembly or a part shows the files read by an import, a piece
/// of a mesh or a drawing of a sketch of itself or of a component inside it, so a part modelled here shows none.
/// Reported behaviour: the list of the sources of imports stood in every part.
#[must_use]
pub fn source_rows(doc: DocView<'_>, worked: Id<ComponentRec>) -> Option<SourceRows> {
    let inside = |part: Id<ComponentRec>| doc.components().within(qymcad_doc::Nest { inner: part, outer: worked });
    let read: BTreeSet<Id<SourceRec>> = if worked == doc.root() {
        doc.sources().iter().map(|source| source.id).collect()
    } else {
        // who reads a kept file is the one index of dependents: an import, a piece of a mesh, a drawing of a sketch
        let index = DependencyIndex::of(doc, NameLinks::IdsOnly);
        let read_inside = |source: Id<SourceRec>| {
            index
                .dependents_of(AnyId::Source(source))
                .into_iter()
                .any(|reader| qymcad_doc::item_owner(doc, qymcad_doc::ItemRef::Record(reader)).is_ok_and(inside))
        };
        doc.sources().iter().map(|source| source.id).filter(|source| read_inside(*source)).collect()
    };
    let kept: Vec<&SourceRec> = doc.sources().iter().filter(|source| read.contains(&source.id)).collect();
    if kept.is_empty() {
        return None;
    }
    let heading = Phrase::new(key!("tree-import-sources")).with("n", Arg::count(kept.len()));
    let rows = kept
        .iter()
        .map(|source| {
            let bytes = qymcad_value::real(source.bytes.bytes().len());
            let kb = Measure { value: KILO_PER_BYTE * bytes, precision: Precision::Tenths };
            let words = Phrase::new(key!("tree-source-size"))
                .with("name", Arg::Text(source.file_name.clone()))
                .with("kb", Arg::Number(kb));
            SourceRow { words, source: source.id }
        })
        .collect();
    Some(SourceRows { heading, rows })
}
