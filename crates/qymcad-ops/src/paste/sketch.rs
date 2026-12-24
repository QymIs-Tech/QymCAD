//! The paste of a sketch onto a plane and of sketch geometry at a click: the one job of putting copied sketch records
//! back under fresh ids; and the copy of picked sketch geometry ([`GeomClip::of`]), the one door from curves picked
//! to what the clipboard holds of them.
//!
//! A cut of geometry keeps the originals until the paste lands, which takes them out of the sketch they were copied
//! from in the same step, by the delete of sketch items: one undo puts them back where they were.
//!
//! Every copied record is given a fresh id and its references are taken through the one map of old ids to new ones
//! ([`Record::remap`]), so a copy cannot keep a reference to the original that a list of fields forgot. A reference to
//! something that was not copied (a body a projection follows) keeps pointing at the same record, as the original's
//! does.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, CurvesLeaving, DocView, Edit, EntityRec, Evaluation, FigureRec, Id, IdMap,
    IdMove, Name, NoNumber, Record, RefSet, Refusal, RefusalPlace, SketchFrame, SketchPointRec, SketchRec, Store,
    StoreEdit, is_sketch_item,
};
use qymcad_math::Point2;
use qymcad_phrase::{Phrase, key};

use crate::operation::said;
use crate::{
    Applied, ApplyCtx, CheckCtx, ClipHow, DeleteItems, GeomClip, NewSketch, Operation, PasteGeometry, PasteSketch,
    SketchItems, SketchOp,
};

/// Why a sketch may not be pasted: the sketch family refuses a sketch on that seat in that part.
pub(super) fn sketch_refusal(ctx: &CheckCtx<'_>, paste: &PasteSketch) -> Option<Refusal> {
    create_of(paste).refusal(ctx)
}

/// Why geometry may not be pasted: the sketch is gone, nothing was copied, the click or the base point is not a finite
/// point, or a copied curve stands on a point that was not copied.
pub(super) fn geometry_refusal(view: DocView<'_>, paste: &PasteGeometry) -> Option<Refusal> {
    if view.sketch(paste.sketch).is_none() {
        return Some(Refusal::gone(AnyId::Sketch(paste.sketch)));
    }
    let clip = &paste.clip;
    if clip.points.is_empty() && clip.entities.is_empty() {
        return Some(said(Phrase::new(key!("paste-geometry-empty")), RefusalPlace::Whole));
    }
    let finite = paste.at.is_finite() && clip.base.is_finite() && clip.points.iter().all(|p| p.at.is_finite());
    if !finite {
        return Some(said(Phrase::new(key!("paste-geometry-not-finite")), RefusalPlace::Whole));
    }
    let copied: BTreeSet<AnyId> = clip.points.iter().map(|p| AnyId::SketchPoint(p.id)).collect();
    let loose = clip
        .entities
        .iter()
        .any(|e| refs_of(e).ids().any(|id| matches!(id, AnyId::SketchPoint(_)) && !copied.contains(&id)));
    loose.then(|| said(Phrase::new(key!("paste-geometry-loose")), RefusalPlace::Whole))
}

/// Pastes a sketch: made on its seat by the sketch family's create, then filled with the copied items.
///
/// # Errors
///
/// The refusal of the create, or of a store of the new sketch.
pub(super) fn paste_sketch(edit: &mut Edit<'_>, paste: &PasteSketch, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    pasted_sketch(edit, paste, ctx).map(|pasted| pasted.applied)
}

/// A sketch pasted: what the paste made, the new sketch, and the map of the copied ids to the new ones - what a reader
/// of the copied sketch's records is taken onto the copy by ([`qymcad_doc::Record::remap`]).
pub(crate) struct PastedSketch {
    /// What the paste made.
    pub(crate) applied: Applied,
    /// The new sketch.
    pub(crate) sketch: Id<SketchRec>,
    /// The copied ids to the new ones.
    pub(crate) map: IdMap,
}

/// THE PASTE OF A SKETCH with the map of its ids ([`paste_sketch`]): the one door a sketch copied into a part goes
/// through, by the person's paste or by the break of a reference to a sketch of another component.
///
/// # Errors
///
/// The refusal of the create, or of a store of the new sketch.
pub(crate) fn pasted_sketch(
    edit: &mut Edit<'_>,
    paste: &PasteSketch,
    ctx: &ApplyCtx<'_>,
) -> Result<PastedSketch, Refusal> {
    let before: BTreeSet<Id<SketchRec>> = edit.view().sketches().iter().map(|s| s.id).collect();
    let applied = create_of(paste).apply(edit, ctx)?;
    let made = edit
        .view()
        .sketches()
        .iter()
        .find(|s| !before.contains(&s.id))
        .map(|s| NewSketchAt { id: s.id, frame: s.frame });
    let Some(made) = made else {
        return Err(said(Phrase::new(key!("paste-sketch-not-made")), RefusalPlace::Whole));
    };
    // the copy stands in its plane as the sketch copied stood, turned as it was: the create lays the origin only
    if let Some(new) = edit.sketches().get_mut(made.id) {
        let shift = paste.sketch.frame.shift;
        new.frame.shift = qymcad_doc::FrameShift::of(shift.at(), shift.turn());
    }
    let clip = &paste.sketch;
    let mut map = IdMap::default();
    map.insert(IdMove { from: clip.id, to: made.id });
    map_frame(&mut map, FrameMove { from: &clip.frame, to: &made.frame });
    let not_frame = |id: Id<SketchPointRec>| !clip.frame.holds(id);
    fresh_ids(edit, clip.points.iter().filter(|p| not_frame(p.id)), &mut map);
    fresh_ids(edit, clip.entities.iter(), &mut map);
    fresh_ids(edit, clip.constraints.iter(), &mut map);
    fresh_ids(edit, clip.figures.iter(), &mut map);
    fresh_ids(edit, clip.patterns.iter(), &mut map);
    fresh_ids(edit, clip.texts.iter(), &mut map);
    fresh_ids(edit, clip.notes.iter(), &mut map);
    fresh_ids(edit, clip.projections.iter(), &mut map);
    fresh_ids(edit, clip.offsets.iter(), &mut map);
    fresh_ids(edit, clip.contours.iter(), &mut map);
    let mut sketches = edit.sketches();
    let record = sketches.get_mut(made.id).ok_or_else(|| Refusal::gone(AnyId::Sketch(made.id)))?;
    if let Name::Given(_) = clip.name {
        record.name = clip.name.clone();
    }
    record.source = clip.source;
    copy_into(clip.points.iter().filter(|p| not_frame(p.id)), &mut record.points, &map)?;
    copy_into(clip.entities.iter(), &mut record.entities, &map)?;
    copy_into(clip.constraints.iter(), &mut record.constraints, &map)?;
    copy_into(clip.figures.iter(), &mut record.figures, &map)?;
    copy_into(clip.patterns.iter(), &mut record.patterns, &map)?;
    copy_into(clip.texts.iter(), &mut record.texts, &map)?;
    copy_into(clip.notes.iter(), &mut record.notes, &map)?;
    copy_into(clip.projections.iter(), &mut record.projections, &map)?;
    copy_into(clip.offsets.iter(), &mut record.offsets, &map)?;
    copy_into(clip.contours.iter(), &mut record.contours, &map)?;
    Ok(PastedSketch { applied, sketch: made.id, map })
}

/// Pastes geometry into a sketch: the copied points shifted from the base point to the click, the curves on them, and
/// the constraints that tie only copied items (one that tied a copied item to the rest of the sketch would pin the
/// copy back onto the original); a cut takes out the originals still in the sketch they were copied from.
///
/// # Errors
///
/// The refusal of a store of the sketch, or of the delete of the originals.
pub(super) fn paste_geometry(edit: &mut Edit<'_>, paste: &PasteGeometry) -> Result<Applied, Refusal> {
    let mut applied = paste_copy(edit, paste)?;
    if paste.how == ClipHow::Move {
        let left = originals_left(edit.view().as_view(), &paste.clip);
        if !left.entities.is_empty() {
            let gone = DeleteItems { sketch: paste.clip.from, items: left };
            let taken = crate::sketch::delete_items(edit, &gone)?;
            applied.removed.extend(taken.removed);
        }
    }
    Ok(applied)
}

/// The curves of a clip still in the sketch they were copied from: what a cut takes out when its paste lands.
fn originals_left(view: DocView<'_>, clip: &GeomClip) -> SketchItems {
    let Some(sketch) = view.sketch(clip.from) else {
        return SketchItems::default();
    };
    let entities = clip.entities.iter().map(|e| e.id).filter(|id| sketch.entities.contains(*id)).collect();
    SketchItems { entities, ..SketchItems::default() }
}

/// The copies of a clip laid in the sketch pasted into.
fn paste_copy(edit: &mut Edit<'_>, paste: &PasteGeometry) -> Result<Applied, Refusal> {
    let clip = &paste.clip;
    let shift = paste.at - clip.base;
    let copied: BTreeSet<AnyId> = clip
        .points
        .iter()
        .map(|p| AnyId::SketchPoint(p.id))
        .chain(clip.entities.iter().map(|e| AnyId::Entity(e.id)))
        .collect();
    let inside = |c: &&ConstraintRec| refs_of(*c).ids().all(|id| !is_sketch_item(id) || copied.contains(&id));
    let mut map = IdMap::default();
    fresh_ids(edit, clip.points.iter(), &mut map);
    fresh_ids(edit, clip.entities.iter(), &mut map);
    fresh_ids(edit, clip.constraints.iter().filter(inside), &mut map);
    fresh_ids(edit, clip.figures.iter(), &mut map);
    let made: Vec<AnyId> = clip.entities.iter().map(|e| AnyId::Entity(map.get(e.id))).collect();
    let mut sketches = edit.sketches();
    let record = sketches.get_mut(paste.sketch).ok_or_else(|| Refusal::gone(AnyId::Sketch(paste.sketch)))?;
    let shifted =
        clip.points.iter().map(|p| SketchPointRec { id: p.id, at: p.at + shift, made: p.made }).collect::<Vec<_>>();
    copy_into(shifted.iter(), &mut record.points, &map)?;
    copy_into(clip.entities.iter(), &mut record.entities, &map)?;
    copy_into(clip.constraints.iter().filter(inside), &mut record.constraints, &map)?;
    copy_into(clip.figures.iter(), &mut record.figures, &map)?;
    Ok(Applied { made, removed: Vec::new() })
}

impl GeomClip {
    /// The copy of the curves `picked` of `sketch`, laid relative to `base`: the curves, every point they stand on,
    /// and the constraints that tie only those (a constraint to the frame, a fixed point, a dimension to a curve left
    /// behind does not come along: pasted, it would pin the copy back onto the original). The one door from picked
    /// curves to what the clipboard holds of them.
    ///
    /// # Errors
    ///
    /// A curve picked that the sketch does not hold (gone), or nothing picked.
    pub fn of(sketch: &SketchRec, picked: &[Id<EntityRec>], base: Point2) -> Result<GeomClip, Refusal> {
        if picked.is_empty() {
            return Err(said(Phrase::new(key!("paste-geometry-empty")), RefusalPlace::Whole));
        }
        let mut entities: Vec<EntityRec> = Vec::new();
        let mut inside: BTreeSet<AnyId> = BTreeSet::new();
        for id in picked {
            let entity = sketch.entities.get(*id).ok_or(Refusal::gone(AnyId::Entity(*id)))?;
            if inside.insert(AnyId::Entity(*id)) {
                inside.extend(entity.kind.points().into_iter().map(AnyId::SketchPoint));
                entities.push(entity.clone());
            }
        }
        // A figure every curve of which is copied comes along with the points it stands on beyond its curves (the
        // centre of a rectangle): pasted, a rectangle is a rectangle and not four lines.
        let figures: Vec<FigureRec> = sketch
            .figures
            .iter()
            .filter(|figure| !figure.curves.is_empty())
            .filter(|figure| figure.curves.iter().all(|curve| inside.contains(&AnyId::Entity(*curve))))
            .cloned()
            .collect();
        for figure in &figures {
            inside.extend(refs_of(figure).ids().filter(|id| matches!(id, AnyId::SketchPoint(_))));
        }
        let points = sketch.points.iter().filter(|p| inside.contains(&AnyId::SketchPoint(p.id))).copied().collect();
        let constraints = sketch
            .constraints
            .iter()
            .filter(|c| !matches!(c.kind, ConstraintKind::Fixed { .. }))
            .filter(|c| {
                let refs: Vec<AnyId> = refs_of(*c).ids().collect();
                !refs.is_empty() && refs.iter().all(|r| inside.contains(r))
            })
            .cloned()
            .collect();
        let drawn = entities.iter().filter_map(|entity| sketch.curve(entity)).collect();
        Ok(GeomClip { from: sketch.id, points, entities, drawn, constraints, figures, base })
    }

    /// The copy leaves the document it was taken from, the values of which stood at `evaluation`
    /// ([`CurvesLeaving::leave`]): its numbers read no variable of another document.
    ///
    /// # Errors
    ///
    /// [`NoNumber`] for a formula with no number.
    pub fn leave_document(&mut self, evaluation: &Evaluation) -> Result<(), NoNumber> {
        let GeomClip { from, points: _, entities, drawn: _, constraints, figures, base: _ } = self;
        CurvesLeaving { sketch: *from, entities, constraints, figures }.leave(evaluation)
    }
}

/// The new sketch a paste made, and its frame.
#[derive(Clone, Copy)]
struct NewSketchAt {
    id: Id<SketchRec>,
    frame: SketchFrame,
}

/// The create of the sketch a pasted sketch lands in, its origin where the copied sketch had it.
fn create_of(paste: &PasteSketch) -> SketchOp {
    let origin = paste.sketch.frame.shift.at();
    SketchOp::Create(NewSketch { seat: paste.seat.clone(), part: paste.part, origin })
}

/// The frame of the copied sketch and the frame of the sketch it lands in.
#[derive(Clone, Copy)]
struct FrameMove<'a> {
    from: &'a SketchFrame,
    to: &'a SketchFrame,
}

/// Files the points of the copied frame as the points of the new sketch's frame: what was tied to the copied origin
/// is tied to the new one.
fn map_frame(map: &mut IdMap, frames: FrameMove<'_>) {
    for (old, new) in frames.from.points().zip(frames.to.points()) {
        map.insert(IdMove { from: old, to: new });
    }
}

/// A fresh id for every record of `records`, filed in `map`.
fn fresh_ids<'r, T: Record + 'static>(edit: &mut Edit<'_>, records: impl Iterator<Item = &'r T>, map: &mut IdMap) {
    for record in records {
        map.insert(IdMove { from: record.id(), to: edit.new_id() });
    }
}

/// Copies of `records` with their ids taken through `map`, put into `store`.
fn copy_into<'r, T: Record + 'r>(
    records: impl Iterator<Item = &'r T>,
    store: &mut Store<T>,
    map: &IdMap,
) -> Result<(), Refusal> {
    let mut writer = StoreEdit::over(store);
    for record in records {
        let mut copy = record.clone();
        copy.remap(map);
        writer.insert(copy)?;
    }
    Ok(())
}

/// The references of a record.
fn refs_of<T: Record>(record: &T) -> RefSet {
    let mut refs = RefSet::new();
    record.refs(&mut refs);
    refs
}
