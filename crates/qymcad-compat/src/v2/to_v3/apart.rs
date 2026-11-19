//! The items of the sketches set apart by id. Schema 2 numbered the points, curves, constraints and the other items of
//! a sketch inside that sketch: a component copied in the released program kept the numbers of its sketches' items, so
//! two sketches of one file hold a point 4 each. Schema 3 numbers every record of the document once. The items of a
//! sketch that meet a number an earlier sketch holds are given fresh ids, and every reference that reads them through
//! that sketch follows: the sketch itself, the nodes that read the sketch, and the names of its values.
//!
//! Reported behaviour: a file with a copied part (two sketches holding point 4) was refused on opening as a document
//! whose ids are used twice and whose curves stand on points of another sketch.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, DimensionValue, Id, IdMap, IdMove, NameGiven, Record, RefSet, SketchItem, SketchItemValue, SketchRec, Store,
    TimelineFile, ValueKey,
};

use super::Ctx;
use crate::refusal::UpgradeRefusal;

/// The ids of one sketch already met and the fresh ids its items are moved to.
struct Moves<'m> {
    /// Every raw id met so far: of the records beside the sketches' items, and of the items of earlier sketches.
    met: &'m mut BTreeSet<u64>,
    /// The moves of this sketch's items.
    map: IdMap,
    /// Whether any item moved.
    moved: Moved,
}

/// Whether a sketch had an item moved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moved {
    No,
    Yes,
}

impl Moves<'_> {
    /// Each item of `store` whose id was met (a record beside the items, an item of an earlier sketch) gets a fresh id;
    /// every id of the store counts as met.
    fn store<T: Record + 'static>(&mut self, cx: &mut Ctx<'_>, store: &Store<T>) -> Result<(), UpgradeRefusal> {
        for from in store.ids() {
            let raw = from.raw();
            if self.met.insert(raw) {
                continue;
            }
            let to: Id<T> = cx.fresh()?;
            self.met.insert(to.raw());
            self.map.insert(IdMove { from, to });
            self.moved = Moved::Yes;
        }
        Ok(())
    }
}

/// The records a step of the sketches reads beside the sketches themselves.
pub(super) struct Readers<'r> {
    /// The nodes of the timeline.
    pub(super) timeline: &'r mut TimelineFile,
    /// The names given to values.
    pub(super) names: &'r mut Vec<NameGiven>,
}

/// The items of the sketches that meet a number an earlier sketch holds, and the fresh ids they move to: per sketch with
/// an item moved, the map of its items, keyed by the raw id the sketch keeps in both schemas.
#[derive(Clone, Debug, Default)]
pub(crate) struct Apart {
    /// The map of each sketch with an item moved.
    pub(crate) moved: BTreeMap<u64, IdMap>,
}

/// WHICH ITEMS OF THE SKETCHES MOVE: an item holding the number of a record beside the items (a sketch, a node, a
/// datum, a component), or a number an earlier sketch (by id) holds, is given a fresh id. Planned before the nodes are read, so the names of the faces a moved curve makes
/// are translated with the curve's new number.
///
/// # Errors
///
/// An id past the range of ids (a fault of the allocator).
pub(super) fn plan(cx: &mut Ctx<'_>, sketches: &BTreeMap<Id<SketchRec>, SketchRec>) -> Result<Apart, UpgradeRefusal> {
    // the numbers of the records beside the sketches' items count as met: schema 2 let an item of a sketch hold the
    // number of a sketch, a node or another record, as the shipped motor of the library holds point 7 beside sketch 7
    // and curve 12 beside node 12
    let mut met = beside_the_items(cx, sketches);
    let mut apart = Apart::default();
    for sketch in sketches.values() {
        let mut moves = Moves { met: &mut met, map: IdMap::default(), moved: Moved::No };
        moves.store(cx, &sketch.points)?;
        moves.store(cx, &sketch.entities)?;
        moves.store(cx, &sketch.constraints)?;
        moves.store(cx, &sketch.figures)?;
        moves.store(cx, &sketch.patterns)?;
        moves.store(cx, &sketch.texts)?;
        moves.store(cx, &sketch.notes)?;
        moves.store(cx, &sketch.projections)?;
        moves.store(cx, &sketch.offsets)?;
        moves.store(cx, &sketch.contours)?;
        if moves.moved == Moved::Yes {
            apart.moved.insert(sketch.id.raw(), moves.map);
        }
    }
    Ok(apart)
}

/// The raw ids of every record of the document that is not an item of a sketch: the sketches themselves, the nodes,
/// the components, the datums and the records of the assembly.
fn beside_the_items(cx: &Ctx<'_>, sketches: &BTreeMap<Id<SketchRec>, SketchRec>) -> BTreeSet<u64> {
    let old = cx.old;
    let mut ids: BTreeSet<u64> = sketches.keys().map(|id| id.raw()).collect();
    ids.insert(old.root);
    ids.extend(old.timeline.iter().map(|n| n.id));
    ids.extend(old.components.iter().map(|c| c.id));
    ids.extend(old.planes.iter().map(|p| p.id));
    ids.extend(old.datum_points.iter().map(|p| p.id));
    ids.extend(old.datum_axes.iter().map(|a| a.id));
    ids.extend(old.connectors.iter().map(|c| c.id));
    ids.extend(old.joints.iter().map(|j| j.id));
    ids.extend(old.mate_constraints.iter().map(|m| m.id));
    ids.extend(old.relations.iter().map(|r| r.id));
    ids.extend(old.external_refs.iter().map(|r| r.id));
    ids.extend(old.sources.iter().map(|s| s.id));
    ids
}

/// SETS THE ITEMS OF THE SKETCHES APART as `apart` planned: each sketch with an item moved, the nodes that read it and
/// the names of its values.
pub(super) fn sketch_items_apart(
    apart: &Apart,
    sketches: &mut BTreeMap<Id<SketchRec>, SketchRec>,
    readers: &mut Readers<'_>,
) {
    for sketch in sketches.values_mut() {
        let Some(map) = apart.moved.get(&sketch.id.raw()) else { continue };
        let own: BTreeSet<AnyId> = held_by(sketch);
        sketch.remap(map);
        for node in readers.timeline.nodes.values_mut() {
            let mut refs = RefSet::new();
            node.refs(&mut refs);
            if refs.ids().any(|id| own.contains(&id)) {
                node.remap(map);
            }
        }
        for given in readers.names.iter_mut() {
            given.key = moved_key(given.key.clone(), sketch.id, map);
        }
    }
}

/// The sketch and the records it holds that a node reads it by: the sketch, and its contours.
fn held_by(sketch: &SketchRec) -> BTreeSet<AnyId> {
    let mut own: BTreeSet<AnyId> = sketch.contours.ids().map(AnyId::Contour).collect();
    own.insert(AnyId::Sketch(sketch.id));
    own
}

/// A key of a value of the sketch `sketch` with its item taken through `map`; any other key as it is.
fn moved_key(key: ValueKey, sketch: Id<SketchRec>, map: &IdMap) -> ValueKey {
    match key {
        ValueKey::Dimension(dimension) if dimension.sketch == sketch => {
            ValueKey::Dimension(DimensionValue { sketch, constraint: map.get(dimension.constraint) })
        }
        ValueKey::SketchItem(value) if value.sketch == sketch => {
            let item = match value.item {
                SketchItem::Pattern(mut number) => {
                    number.pattern = map.get(number.pattern);
                    SketchItem::Pattern(number)
                }
                SketchItem::TextHeight(text) => SketchItem::TextHeight(map.get(text)),
                SketchItem::PolygonSides(figure) => SketchItem::PolygonSides(map.get(figure)),
                SketchItem::PolygonTurn(figure) => SketchItem::PolygonTurn(map.get(figure)),
                SketchItem::EllipseWidth(entity) => SketchItem::EllipseWidth(map.get(entity)),
                SketchItem::EllipseHeight(entity) => SketchItem::EllipseHeight(map.get(entity)),
                SketchItem::EllipseTurn(entity) => SketchItem::EllipseTurn(map.get(entity)),
            };
            ValueKey::SketchItem(SketchItemValue { sketch, item })
        }
        ValueKey::Dimension(_)
        | ValueKey::SketchItem(_)
        | ValueKey::Param(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::CompPattern(_) => key,
    }
}
