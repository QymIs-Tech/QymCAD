//! The contours of a sketch kept with stable ids. After every run that changed the curves or the texts of a sketch the
//! regions they enclose are found again ([`qymcad_curve2::arrange::regions`], THE regions door) and matched to the
//! contours the sketch held by the curves their boundaries are cut from, or by the loop of a text they are
//! ([`super::glyphs`]), so a contour keeps its id while the sketch around it is edited and a node of the timeline reads
//! its profile by that id, never by a place in a list.
//!
//! Reported behaviour: a prism stored as "the first closed contour" jumped to an inner loop after the sketch was edited
//! (#296); a circle inside an extruded square made no hole (#297). Here each region is its own contour, the region
//! inside another names it as its parent, and the id goes with the curves, not with an order. Regions cut from one set
//! of curves (the two pieces a chord cuts off a circle) go to the contours whose marks ([`RegionMark`]) stand nearest
//! them, and every contour of a region is written with the mark of the region as found.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use qymcad_curve2::arrange::{KeptArrangement, Pieces, Region, TaggedCurve, tied};
use qymcad_curve2::weld::chains;
use qymcad_curve2::{Closure, Contour, Curve, TaggedEdge};
use qymcad_doc::{
    AnyId, ContourClosure, ContourRec, DependencyIndex, Edit, EntityRec, Evaluation, GlyphOf, Id, LaidCurves,
    NameLinks, Refusal, RegionMark, SketchRec, StoreEdit,
};
use qymcad_math::{Best, Box2, Point2, Span2, tol};

use super::glyphs::{GlyphLoopAt, text_loops};
use crate::Cascade;
use crate::remove::{deletion, remove_all};

mod regions;
use regions::{Nesting, boundary, glyph_parent, region_around};

/// How far inside a region, from the middle of its first edge, the point that stands for the region is taken: ten
/// welds (0.001 mm). A region is never thinner than a weld, and the step stays far below any drawn size.
const INSIDE: f64 = 10.0 * tol::WELD.mm;

/// A contour found in the curves and texts as they stand.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    /// The curves its boundary is cut from, in order along it, each once; empty for the loop of a text.
    boundary: Vec<Id<EntityRec>>,
    /// The loop of a text it is.
    glyph: Option<GlyphOf>,
    /// Whether it closes.
    closure: ContourClosure,
    /// The place of the contour it lies directly inside, among the found ones.
    parent: Option<usize>,
    /// Where its region stands; `None` for an open chain and the loop of a text.
    mark: Option<RegionMark>,
    /// The box of its region's outer loop; `None` for an open chain and the loop of a text.
    place: Option<Span2>,
}

/// What the contours of a sketch are found again from.
#[derive(Clone, Copy)]
pub(super) struct Refound<'r> {
    /// The sketch.
    pub(super) sketch: Id<SketchRec>,
    /// The values of the draft: the heights of its texts.
    pub(super) evaluation: &'r Evaluation,
    /// The curves of its projections that follow their body, as the last rebuild laid them again
    /// ([`super::relaid`]): read in place of the stored points of those curves.
    pub(super) relaid: &'r BTreeMap<Id<EntityRec>, Curve>,
    /// How far the contours are found again.
    pub(super) pass: ContourPass,
}

/// How far the contours of a sketch are found again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContourPass {
    /// Every region of the sketch found and matched to the contours it held, the contours of regions gone removed.
    Whole,
    /// A frame of a drag that follows the frame before ([`super::DragHold`], [`qymcad_doc::History::gesture_follow`]):
    /// only the regions of the curves tied to the curves that moved are found again and matched, and a contour of the group no region of
    /// it holds goes or waits as in the whole pass. What a frame leaves is provisional: the finish of the gesture finds
    /// every contour again from the contours the gesture began with ([`after_frames`]), so the contours it ends with
    /// are those of a whole pass. On the sketch of 566 curves of the shipped case example the whole pass was 37 % of a
    /// frame, 2 ms, for the four lines of one rectangle moved.
    Frame,
}

/// Finds the contours of a sketch again when its curves, points or texts changed since the revision the edit started
/// from, or when it has projected curves the rebuild laid again (they may stand elsewhere than its points say), keeps
/// the id of every contour whose region is still there, and removes the others by the one delete policy (a node that
/// read a removed contour stays, red with the cause). A projected curve is read as the rebuild laid it, every other
/// curve as its points stand.
pub(super) fn refresh(edit: &mut Edit<'_>, refound: &Refound<'_>, kept: &mut KeptCurves) -> Result<(), Refusal> {
    let Refound { sketch: id, evaluation, relaid, pass } = *refound;
    let Some(sketch) = edit.view().sketch(id).cloned() else {
        return Ok(());
    };
    let changed = match edit.base().view().sketch(id) {
        Some(was) => {
            was.entities != sketch.entities
                || was.points != sketch.points
                || was.texts != sketch.texts
                || !relaid.is_empty()
                || texts_resized(edit, &sketch, evaluation)
        }
        None => !sketch.entities.is_empty() || !sketch.texts.is_empty(),
    };
    if !changed {
        return Ok(());
    }
    if pass == ContourPass::Frame {
        return frame(edit, &sketch, refound, kept);
    }
    whole(edit, &sketch, Whole { refound, known: None, arranged: &mut kept.arranged })
}

/// The whole pass: every contour found again and matched, the contours of regions gone removed.
/// `known` is what [`find`] finds in `sketch` where it was found already.
fn whole(edit: &mut Edit<'_>, sketch: &SketchRec, asked: Whole<'_, '_>) -> Result<(), Refusal> {
    let Whole { refound, known, arranged } = asked;
    let fresh;
    let found: &[Found] = if let Some(known) = known {
        known
    } else {
        fresh = find(sketch, refound, arranged);
        &fresh
    };
    let before = Before { matchable: matchable(sketch), awaiting: awaiting(sketch) };
    let ids = match_ids(&before, found, || edit.new_id());
    let mut written = sketch.clone();
    let kept: BTreeSet<Id<ContourRec>> = ids.iter().copied().collect();
    let left: Vec<Id<ContourRec>> = sketch.contours.ids().filter(|c| !kept.contains(c)).collect();
    {
        let mut contours = StoreEdit::over(&mut written.contours);
        for (index, contour) in found.iter().enumerate() {
            let Some(id) = ids.get(index).copied() else {
                continue;
            };
            let record = ContourRec {
                id,
                boundary: contour.boundary.clone(),
                parent: contour.parent.and_then(|p| ids.get(p).copied()),
                closure: contour.closure,
                glyph: contour.glyph,
                mark: contour.mark,
                place: contour.place,
            };
            drop(contours.remove(id));
            contours.insert(record)?;
        }
    }
    settle_left(edit, written, &left)
}

/// THE SKETCH `written` PUT IN ITS SLOT with the contours `left` without a region settled ([`left_behind`]): those a
/// node reads emptied to wait, the rest removed by the delete policy.
fn settle_left(edit: &mut Edit<'_>, mut written: SketchRec, left: &[Id<ContourRec>]) -> Result<(), Refusal> {
    let Leftover { waits, gone } = left_behind(edit, left);
    empty_waiting(&mut written, &waits)?;
    if let Some(slot) = edit.sketches().get_mut(written.id) {
        *slot = written;
    }
    if !gone.is_empty() {
        let doomed = deletion(edit.view().as_view(), &gone, Cascade::Alone);
        remove_all(edit, &doomed)?;
    }
    Ok(())
}

/// The contours a pass left without a region, by what becomes of them.
struct Leftover {
    /// Read by a record: each waits for its region, its boundary emptied.
    waits: Vec<Id<ContourRec>>,
    /// Read by nothing: each goes by the delete policy.
    gone: Vec<AnyId>,
}

/// WHAT BECOMES OF THE CONTOURS `left` WITHOUT A REGION: one a node still reads waits for its region, so the node stays
/// red meanwhile and the region drawn again in its place takes its id ([`match_ids`]); one nothing reads goes. A
/// contour nested in another names it as its parent and reads nothing of it. The readers are looked up over the whole
/// document only when a contour is left: most passes keep every id.
fn left_behind(edit: &Edit<'_>, left: &[Id<ContourRec>]) -> Leftover {
    if left.is_empty() {
        return Leftover { waits: Vec::new(), gone: Vec::new() };
    }
    let readers = DependencyIndex::of(edit.view().as_view(), NameLinks::IdsOnly);
    let read = |c: &Id<ContourRec>| {
        readers.dependents_of(AnyId::Contour(*c)).iter().any(|reader| !matches!(reader, AnyId::Contour(_)))
    };
    Leftover {
        waits: left.iter().copied().filter(|c| read(c)).collect(),
        gone: left.iter().copied().filter(|c| !read(c)).map(AnyId::Contour).collect(),
    }
}

/// The contours `waits` of `sketch` emptied to wait for their region: no boundary, no parent.
fn empty_waiting(sketch: &mut SketchRec, waits: &[Id<ContourRec>]) -> Result<(), Refusal> {
    let mut contours = StoreEdit::over(&mut sketch.contours);
    for id in waits {
        if let Some(was) = contours.get(*id).cloned() {
            drop(contours.remove(*id));
            contours.insert(ContourRec { boundary: Vec::new(), parent: None, ..was })?;
        }
    }
    Ok(())
}

/// The fewest curves a frame looks for the group of what moved among: the group is found from the box of every curve,
/// a spline laid as points for it, and among a few curves the whole pass costs no more.
const GROUPED_FROM: usize = 16;

/// How the whole pass is asked: what it finds again, the contours a held gesture found already, and the regions of the
/// groups of the curves kept from the pass before.
struct Whole<'r, 'k> {
    refound: &'r Refound<'r>,
    known: Option<&'r [Found]>,
    arranged: &'k mut KeptArrangement<Id<EntityRec>>,
}

/// THE PASS OF A FRAME that follows the frame before (see [`ContourPass::Frame`]): the curves that moved since the
/// frame before and the curves tied to them ([`qymcad_curve2::arrange::tied`]) have their regions and open chains
/// found again and matched to the contours of those curves; a contour of the group no region of it holds goes or waits
/// as in the whole pass ([`left_behind`]); every other contour stands as it was. Where the curves were added or taken
/// away, the texts changed, or the group is most of the sketch, every contour is found again.
fn frame(edit: &mut Edit<'_>, sketch: &SketchRec, refound: &Refound<'_>, kept: &mut KeptCurves) -> Result<(), Refusal> {
    let laid = LaidCurves::Over(refound.relaid);
    let base = edit.base().view().sketch(sketch.id).filter(|was| was.texts == sketch.texts);
    let was: Option<Vec<TaggedCurve<Id<EntityRec>>>> =
        base.map(|was| kept.take_for(was, refound.relaid).unwrap_or_else(|| was.geometry_curves(laid)));
    let now = match (base, &was) {
        (Some(base), Some(curves)) => {
            laid_again(&Relay { was: base, now: sketch, curves, laid }).unwrap_or_else(|| sketch.geometry_curves(laid))
        }
        (Some(_) | None, Some(_) | None) => sketch.geometry_curves(laid),
    };
    let now = kept.keep(sketch, refound.relaid, now);
    let same_curves =
        was.as_ref().is_some_and(|was| was.len() == now.len() && was.iter().zip(&now).all(|(a, b)| a.tag == b.tag));
    // the group of the curves that moved, or none where every contour is found again
    let group: Option<Vec<usize>> = if let Some(was) = was.filter(|_| same_curves) {
        let moved: Vec<usize> =
            now.iter().zip(&was).enumerate().filter(|(_, (a, b))| a.curve != b.curve).map(|(k, _)| k).collect();
        if moved.is_empty() {
            return Ok(());
        }
        // what the moved curves touched before the frame and touch after it: a curve that leaves the curves it
        // crossed leaves a cell of them to be made whole again, found only from the curves it touched before.
        // Reported behaviour: a line dragged off the grid it crossed left one cell of the grid with no loop.
        // The memory of the groups answers it from the groups the moved curves stood in and reach, without a try of
        // every pair: taken first to the curves before the frame (it may stand on an older drawing, whose groups are
        // not those the moved curves left), then to the curves after it. Where it joined every group again the pass
        // over every curve answers.
        let group = if now.len() < GROUPED_FROM {
            Vec::new()
        } else {
            let _before = kept.arranged.changed_groups(&was, tol::SKETCH_WELD);
            kept.arranged.changed_groups(&now, tol::SKETCH_WELD).unwrap_or_else(|| {
                let before = tied(&was, &moved, tol::SKETCH_WELD);
                tied(&now, &before, tol::SKETCH_WELD)
            })
        };
        (!group.is_empty() && 2 * group.len() <= now.len()).then_some(group)
    } else {
        None
    };
    let found = match &group {
        // a group alone is laid out apart from the memory of the whole sketch, which it would replace
        Some(group) => {
            found_in(group.iter().filter_map(|k| now.get(*k).cloned()).collect(), &mut KeptArrangement::default()).found
        }
        None => find(sketch, refound, &mut kept.arranged),
    };
    // the contours looked at: those on a curve of a region found, and those on a curve of the group searched, so a
    // contour of the group whose region is gone with none of its curves bounding a region found goes or waits too
    let mut tags: BTreeSet<Id<EntityRec>> = found.iter().flat_map(|f| f.boundary.iter().copied()).collect();
    match &group {
        Some(group) => tags.extend(group.iter().filter_map(|k| now.get(*k).map(|curve| curve.tag))),
        None => tags.extend(sketch.entities.ids()),
    }
    let old: Vec<&ContourRec> = matchable(sketch)
        .into_iter()
        .filter(|c| c.glyph.is_some() || c.boundary.iter().any(|b| tags.contains(b)))
        .collect();
    // a contour emptied in a frame takes its id back at the finish of the gesture ([`after_frames`]), not within it
    let before = Before { matchable: old, awaiting: Vec::new() };
    let ids = match_ids(&before, &found, || edit.new_id());
    let old = before.matchable;
    let parents: BTreeMap<Id<ContourRec>, Option<Id<ContourRec>>> = old.iter().map(|c| (c.id, c.parent)).collect();
    let refound_ids: BTreeSet<Id<ContourRec>> = ids.iter().copied().collect();
    let mut written = sketch.clone();
    {
        let mut contours = StoreEdit::over(&mut written.contours);
        for (index, contour) in found.iter().enumerate() {
            let Some(id) = ids.get(index).copied() else {
                continue;
            };
            // a region alone among its curves lies where the contour it keeps the id of lay, unless that one lay in
            // a region of the group: the regions of other groups are not looked at in a frame
            let parent = match contour.parent.and_then(|p| ids.get(p).copied()) {
                Some(parent) => Some(parent),
                None => parents.get(&id).copied().flatten().filter(|p| !refound_ids.contains(p)),
            };
            let record = ContourRec {
                id,
                boundary: contour.boundary.clone(),
                parent,
                closure: contour.closure,
                glyph: contour.glyph,
                mark: contour.mark,
                place: contour.place,
            };
            drop(contours.remove(id));
            contours.insert(record)?;
        }
    }
    // a contour of the group no region of it holds now goes or waits, as in the whole pass: left standing, a frame
    // showed a loop of no area and open loops a run of the same drag does not have. The loops of a text are found
    // only when every contour is: a group lays no text curves, so they stand as they were
    let left: Vec<Id<ContourRec>> = old
        .iter()
        .filter(|c| group.is_none() || c.glyph.is_none())
        .map(|c| c.id)
        .filter(|c| !refound_ids.contains(c))
        .collect();
    settle_left(edit, written, &left)?;
    // what the whole pass finds in the sketch as it stands, kept for the finish of the gesture
    if group.is_none() && sketch.texts.is_empty() {
        kept.keep_found(found);
    }
    Ok(())
}

/// The curves of a sketch laid before its points moved, and the sketch now.
struct Relay<'r> {
    /// The sketch the curves were laid from.
    was: &'r SketchRec,
    /// The sketch now.
    now: &'r SketchRec,
    /// The geometry curves of `was`, as [`SketchRec::geometry_curves`] laid them through `laid`.
    curves: &'r [TaggedCurve<Id<EntityRec>>],
    /// The curves the rebuild laid again, read in place of their points.
    laid: LaidCurves<'r>,
}

/// THE GEOMETRY CURVES OF THE SKETCH NOW, what [`SketchRec::geometry_curves`] lays, from the curves laid before its
/// points moved: a curve none of whose points moved is the curve it was; only the curves of the points that moved are
/// laid again. `None` where the curves or the points of the two differ otherwise than by where points stand. A frame
/// of a drag of a point of the sketch of 566 curves of the case example laid all of them, 25 % of the frame, for the
/// curves of the point dragged.
fn laid_again(relay: &Relay<'_>) -> Option<Vec<TaggedCurve<Id<EntityRec>>>> {
    let Relay { was, now, curves, laid } = *relay;
    if !was.entities.shares(&now.entities) || was.points.len() != now.points.len() {
        return None;
    }
    let mut moved: BTreeSet<Id<qymcad_doc::SketchPointRec>> = BTreeSet::new();
    if !was.points.shares(&now.points) {
        for (before, after) in was.points.iter().zip(now.points.iter()) {
            if before.id != after.id {
                return None;
            }
            if before != after {
                moved.insert(after.id);
            }
        }
    }
    let mut kept = curves.iter().peekable();
    let mut out = Vec::with_capacity(curves.len());
    for entity in now.entities.iter().filter(|e| e.usage == qymcad_doc::EntityUse::Geometry) {
        let laid_before = kept.next_if(|curve| curve.tag == entity.id);
        if !moved.is_empty() && entity.kind.points().iter().any(|p| moved.contains(p)) {
            if let Some(curve) = now.curve_as_laid(entity, laid) {
                out.push(TaggedCurve { curve, tag: entity.id });
            }
        } else if let Some(curve) = laid_before {
            out.push(curve.clone());
        }
    }
    Some(out)
}

/// THE CURVES THE FRAME BEFORE FOUND ITS CONTOURS FROM, kept by the gesture that holds the frames of a drag
/// ([`super::DragHold`]): the curves of the revision a frame starts from are the curves of the frame before, which laid
/// them already. Kept with the stores of points and curves they were laid from and the curves the rebuild laid again,
/// and taken only for a sketch that still shares those stores and reads the same laid curves. On the case example the
/// curves of "Sketch 26" (566) were laid twice a frame, 21 % of it.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptCurves {
    kept: Option<LaidFrom>,
    /// The regions of the groups of the curves of the pass before, each group laid out again only where its curves
    /// changed ([`KeptArrangement`]).
    arranged: KeptArrangement<Id<EntityRec>>,
}

/// Curves laid and what they were laid from, and what the whole pass found in them where a frame made it.
#[derive(Clone, Debug)]
struct LaidFrom {
    points: qymcad_doc::Store<qymcad_doc::SketchPointRec>,
    entities: qymcad_doc::Store<EntityRec>,
    relaid: BTreeMap<Id<EntityRec>, Curve>,
    curves: Vec<TaggedCurve<Id<EntityRec>>>,
    found: Option<Vec<Found>>,
}

impl KeptCurves {
    /// The curves kept, where they were laid from the points and curves of `sketch` and from `relaid`.
    fn take_for(
        &mut self,
        sketch: &SketchRec,
        relaid: &BTreeMap<Id<EntityRec>, Curve>,
    ) -> Option<Vec<TaggedCurve<Id<EntityRec>>>> {
        let kept = self.kept.take()?;
        (kept.points.shares(&sketch.points) && kept.entities.shares(&sketch.entities) && kept.relaid == *relaid)
            .then_some(kept.curves)
    }

    /// Keeps `curves`, laid from `sketch` and `relaid`, for the next frame, and answers them.
    fn keep(
        &mut self,
        sketch: &SketchRec,
        relaid: &BTreeMap<Id<EntityRec>, Curve>,
        curves: Vec<TaggedCurve<Id<EntityRec>>>,
    ) -> Vec<TaggedCurve<Id<EntityRec>>> {
        self.kept = Some(LaidFrom {
            points: sketch.points.clone(),
            entities: sketch.entities.clone(),
            relaid: relaid.clone(),
            curves: curves.clone(),
            found: None,
        });
        curves
    }

    /// Keeps `found`, what [`find`] found in the sketch whose curves were kept last, a sketch of no text.
    fn keep_found(&mut self, found: Vec<Found>) {
        if let Some(kept) = &mut self.kept {
            kept.found = Some(found);
        }
    }

    /// WHAT THE WHOLE PASS FINDS IN `sketch`, where the last frame found it: the sketch has no text (the loops of texts
    /// are found apart from the curves) and its points and curves are the stores the kept curves were laid from, with
    /// the same curves laid again by the rebuild, so [`find`] would lay the same curves and find the same. The finish
    /// of a drag of a sketch of fewer than [`GROUPED_FROM`] curves or of a group of more than half of it found every
    /// contour again after the last frame had just found them: 66-88 % of the finish of a drag of the sample
    /// `pref_sketch`.
    pub(crate) fn found_for(&self, sketch: &SketchRec, relaid: &BTreeMap<Id<EntityRec>, Curve>) -> Option<&[Found]> {
        let kept = self.kept.as_ref()?;
        let same = sketch.texts.is_empty()
            && kept.points.shares(&sketch.points)
            && kept.entities.shares(&sketch.entities)
            && kept.relaid == *relaid;
        kept.found.as_deref().filter(|_| same)
    }
}

/// THE CONTOURS AFTER A GESTURE WHOSE FRAMES FOLLOWED ONE ANOTHER: every sketch the gesture changed has the contours
/// it began with put back and every contour found again from them by the whole pass, the contours of regions gone
/// removed - what the whole pass of the last frame made when every frame was applied to where the gesture began. The
/// ids of the contours a gesture ends with do not depend on the frames it went through. `hold`, the hold of the
/// frames of a drag, gives what the last frame found by the whole pass where it found that ([`DragHold::found_for`]).
///
/// [`DragHold::found_for`]: super::DragHold
///
/// # Errors
///
/// The refusal of writing a contour or of removing one.
pub fn after_frames(
    edit: &mut Edit<'_>,
    began: &qymcad_doc::DocState,
    facts: &dyn crate::DerivedFacts,
    hold: Option<&super::DragHold>,
) -> Result<(), Refusal> {
    let changed: Vec<Id<SketchRec>> = edit
        .view()
        .sketches()
        .iter()
        .filter(|s| began.view().sketch(s.id).is_none_or(|was| *was != **s))
        .map(|s| s.id)
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    // a held frame is shown with the values of what it shows (`tests/doors/held.rs` in the session checks it)
    let evaluation = super::work::numbers(edit);
    for id in changed {
        let Some(mut sketch) = edit.view().sketch(id).cloned() else { continue };
        if let Some(was) = began.view().sketch(id) {
            sketch.contours.clone_from(&was.contours);
        }
        if let Some(slot) = edit.sketches().get_mut(id) {
            *slot = sketch.clone();
        }
        let relaid = super::relaid::relaid(&sketch, facts);
        let known = hold.and_then(|hold| hold.found_for(&sketch, &relaid));
        let refound = Refound { sketch: id, evaluation: &evaluation, relaid: &relaid, pass: ContourPass::Whole };
        whole(edit, &sketch, Whole { refound: &refound, known, arranged: &mut KeptArrangement::default() })?;
    }
    Ok(())
}

/// The contours a found one may keep the id of: those cut from curves, and the loops of texts.
fn matchable(sketch: &SketchRec) -> Vec<&ContourRec> {
    sketch.contours.iter().filter(|c| !c.waits()).collect()
}

/// The contours waiting for their region or chain: cut from no curve any more, kept because a node reads them.
fn awaiting(sketch: &SketchRec) -> Vec<&ContourRec> {
    sketch.contours.iter().filter(|c| c.waits()).collect()
}

/// The contours a sketch held before the pass, as the matching reads them.
struct Before<'a> {
    /// Those a found one may keep the id of by its curves ([`matchable`]).
    matchable: Vec<&'a ContourRec>,
    /// Those waiting for their region ([`awaiting`]).
    awaiting: Vec<&'a ContourRec>,
}

/// Whether the height of a text of the sketch came out otherwise than in the revision the edit started from.
fn texts_resized(edit: &Edit<'_>, sketch: &SketchRec, evaluation: &Evaluation) -> bool {
    let before = &edit.base().evaluation;
    sketch.texts.iter().any(|t| {
        let key = qymcad_doc::ValueKey::SketchItem(qymcad_doc::SketchItemValue {
            sketch: sketch.id,
            item: qymcad_doc::SketchItem::TextHeight(t.id),
        });
        match (before.number(&key), evaluation.number(&key)) {
            (Ok(a), Ok(b)) => (a - b).abs() > tol::VALUE,
            (Ok(_), Err(_)) | (Err(_), Ok(_)) => true,
            (Err(_), Err(_)) => false,
        }
    })
}

/// Whether the region `found` stands where the one `old` names stood: their boxes meet. A record that never kept its
/// place, and a found contour of no box (an open chain), stand anywhere.
fn in_place(found: &Found, old: &ContourRec) -> bool {
    let Some(now) = found.place else { return true };
    let Some(was) = old.place else { return true };
    Box2::Spanned(now).meets(Box2::Spanned(was))
}

/// The id of every found contour: the id of the contour it was before when one matches, else a new one.
///
/// A contour matches first the one that was the same loop of a text, or that was cut from the same curves closing
/// alike; where one set of curves bounds several regions, the pairs of the set go nearest marks first
/// ([`RegionMark::apart`]), so each piece keeps its own id. Then the rest pair by the most curves shared. Last, a
/// profile drawn again of new curves in the place of one deleted: when the curves leave exactly one closed contour that
/// was unmatched or waits for its region, and exactly one closed region that is new, the new one takes its id - the
/// delete and the drawing are two steps of a person, so the contour of the delete waits between them - so the caps of
/// its prism, and what stands on them, keep their names, as the released program kept them through a rectangle redrawn
/// as an L. An open chain a sweep runs along is drawn again the same way, open for open. More than one each is no
/// longer a redraw of one profile, and each gets an id of its own. A closed region takes the id only where it meets the
/// box the old region stood in ([`ContourRec::place`]): a circle drawn in another corner of the sketch after a side of
/// the rectangle a prism stood on was deleted is another profile, and the prism stays red with its profile lost instead
/// of building quietly from the circle. A record that never kept its place takes it as before.
fn match_ids(before: &Before<'_>, found: &[Found], mut fresh: impl FnMut() -> Id<ContourRec>) -> Vec<Id<ContourRec>> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, before.matchable.len() + found.len());
    let mut ids: Vec<Option<Id<ContourRec>>> = vec![None; found.len()];
    let mut free = same_first(&before.matchable, found, &mut ids);
    most_shared(&mut free, found, &mut ids);
    redrawn(before, &free, found, &mut ids);
    ids.into_iter().map(|id| id.unwrap_or_else(&mut fresh)).collect()
}

/// The curves of a boundary as a set.
fn curve_set(boundary: &[Id<EntityRec>]) -> BTreeSet<Id<EntityRec>> {
    boundary.iter().copied().collect()
}

/// The contours found matched to the ones that were the same ([`Same`]), the pairs of a group nearest marks first;
/// answers the contours that were and are still unmatched.
fn same_first<'a>(
    matchable: &[&'a ContourRec],
    found: &[Found],
    ids: &mut [Option<Id<ContourRec>>],
) -> Vec<&'a ContourRec> {
    let mut free: Vec<&ContourRec> = matchable.to_vec();
    let mut groups: HashMap<Same, Group> = HashMap::new();
    for (index, contour) in found.iter().enumerate() {
        let key = Same::of(contour.glyph, contour.closure, curve_set(&contour.boundary));
        groups.entry(key).or_default().found.push(index);
    }
    for (at, old) in free.iter().enumerate() {
        if let Some(group) = groups.get_mut(&Same::of(old.glyph, old.closure, curve_set(&old.boundary))) {
            group.old.push(at);
        }
    }
    let mut taken = vec![false; free.len()];
    let mut close: Vec<Close> = Vec::new();
    for group in groups.values().filter(|g| !g.old.is_empty()) {
        close.clear();
        for &index in &group.found {
            for &at in &group.old {
                let now = found.get(index);
                let was = free.get(at);
                let apart = match (now.and_then(|f| f.mark), was.and_then(|o| o.mark)) {
                    (Some(now), Some(was)) => now.apart(&was),
                    // a region alone in being cut from its curves stood with no mark: the one standing nearest the box
                    // it stood in takes it. Taken by the order found, the region an upright moved off a spline left
                    // beside it took the contour of the one a prism stood on, and the prism moved over
                    _ => match (now.and_then(|f| f.place), was.and_then(|o| o.place)) {
                        (Some(now), Some(was)) => now.centre().distance(was.centre()),
                        _ => 0.0,
                    },
                };
                close.push(Close { found: index, old: at, apart });
            }
        }
        close.sort_by(|a, b| a.apart.total_cmp(&b.apart).then(a.found.cmp(&b.found)).then(a.old.cmp(&b.old)));
        for pair in &close {
            if ids[pair.found].is_none() && !taken[pair.old] {
                ids[pair.found] = free.get(pair.old).map(|c| c.id);
                taken[pair.old] = true;
            }
        }
    }
    let mut left = taken.iter();
    free.retain(|_| left.next().is_some_and(|t| !*t));
    free
}

/// The contours left paired by the most curves shared, greedily, a closed one only with a closed one.
fn most_shared(free: &mut Vec<&ContourRec>, found: &[Found], ids: &mut [Option<Id<ContourRec>>]) {
    // Then the contour of curves sharing the most curves with one that was, greedily, a closed one only with a closed
    // one: an L of six lines drawn line by line is an open chain of five before the sixth closes it, and a closed loop
    // paired with that chain leaves the deleted profile waiting in its place with no loop. Reported behaviour: a
    // profile drawn again in the place of a deleted one did not build again.
    loop {
        let mut best = Best::most();
        for (index, contour) in found.iter().enumerate().filter(|(i, c)| ids[*i].is_none() && c.glyph.is_none()) {
            let wanted = curve_set(&contour.boundary);
            for (at, old) in free.iter().enumerate().filter(|(_, old)| old.closure == contour.closure) {
                let shared = curve_set(&old.boundary).intersection(&wanted).count();
                if shared > 0 {
                    best.offer(shared, Pairing { found: index, old: at });
                }
            }
        }
        let Some(pairing) = best.found() else {
            break;
        };
        ids[pairing.found] = Some(free.swap_remove(pairing.old).id);
    }
}

/// A profile drawn again of new curves in the place of one deleted: one new contour of each closure and one gone of
/// the same take its id where it stands in the old one's place.
fn redrawn(before: &Before<'_>, free: &[&ContourRec], found: &[Found], ids: &mut [Option<Id<ContourRec>>]) {
    for closure in [ContourClosure::Closed, ContourClosure::Open] {
        let new: Vec<usize> = found
            .iter()
            .enumerate()
            .filter(|(i, c)| ids[*i].is_none() && c.glyph.is_none() && c.closure == closure)
            .map(|(i, _)| i)
            .collect();
        let gone: Vec<&ContourRec> = free
            .iter()
            .chain(before.awaiting.iter())
            .copied()
            .filter(|c| c.glyph.is_none() && c.closure == closure)
            .collect();
        if let [index] = new.as_slice()
            && let [old] = gone.as_slice()
            && found.get(*index).is_some_and(|f| in_place(f, old))
        {
            ids[*index] = Some(old.id);
        }
    }
}

/// What makes a found contour the same as one that was: the loop of a text it is, or the curves it is cut from and
/// whether it closes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Same {
    /// The loop of a text.
    Glyph(GlyphOf),
    /// A contour of curves.
    Curves {
        /// Whether it closes.
        closure: ContourClosure,
        /// The curves its boundary is cut from.
        curves: BTreeSet<Id<EntityRec>>,
    },
}

impl Same {
    /// The key of a contour of `glyph`, or else of `curves` closing as `closure` says.
    fn of(glyph: Option<GlyphOf>, closure: ContourClosure, curves: BTreeSet<Id<EntityRec>>) -> Same {
        match glyph {
            Some(glyph) => Same::Glyph(glyph),
            None => Same::Curves { closure, curves },
        }
    }
}

/// The found contours of one key and the contours that were, by their places.
#[derive(Default)]
struct Group {
    /// The places of the found ones.
    found: Vec<usize>,
    /// The places of the ones that were, among the free ones.
    old: Vec<usize>,
}

/// A found contour and one that was of the same key, and how far apart their marks stand.
struct Close {
    /// The place of the found contour.
    found: usize,
    /// The place of the contour that was, among the free ones.
    old: usize,
    /// How far apart the marks stand, in mm; 0 where either has none.
    apart: f64,
}

/// A found contour paired with one that was.
struct Pairing {
    /// The place of the found contour.
    found: usize,
    /// The place of the contour that was, among the free ones.
    old: usize,
}

/// The contours the geometry curves and texts of the sketch make: every region, with the region it lies directly
/// inside, then every open chain of the curves that bound no region, then every loop of a text.
fn find(sketch: &SketchRec, refound: &Refound<'_>, kept: &mut KeptArrangement<Id<EntityRec>>) -> Vec<Found> {
    let curves: Vec<TaggedCurve<Id<EntityRec>>> = sketch.geometry_curves(LaidCurves::Over(refound.relaid));
    let FoundIn { mut found, regions: arranged } = found_in(curves, kept);
    let loops = text_loops(sketch, refound.evaluation);
    let base = found.len();
    for (index, one) in loops.iter().enumerate() {
        let parent = match glyph_parent(index, &loops) {
            Some(glyph) => Some(base + glyph),
            None => region_around(&one.contour, &arranged),
        };
        let glyph = Some(one.of);
        found.push(Found {
            boundary: Vec::new(),
            glyph,
            closure: ContourClosure::Closed,
            parent,
            mark: None,
            place: None,
        });
    }
    found
}

/// The contours `curves` make, and the regions they were found from.
struct FoundIn {
    found: Vec<Found>,
    regions: Vec<Region<Id<EntityRec>>>,
}

/// The contours `curves` make: every region, with the region it lies directly inside, then every open chain of the
/// curves that bound no region.
fn found_in(curves: Vec<TaggedCurve<Id<EntityRec>>>, kept: &mut KeptArrangement<Id<EntityRec>>) -> FoundIn {
    let arranged = kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    let marks = RegionMark::of_all(&arranged.list);
    let mut found: Vec<Found> = arranged
        .list
        .iter()
        .zip(marks)
        .map(|(r, mark)| Found {
            boundary: boundary(&r.outer),
            glyph: None,
            closure: ContourClosure::Closed,
            parent: None,
            mark,
            place: match r.outer.bounds() {
                Box2::Spanned(span) => Some(span),
                Box2::Empty => None,
            },
        })
        .collect();
    let nesting = Nesting::of(&arranged.list);
    for (index, contour) in found.iter_mut().enumerate() {
        contour.parent = nesting.parent_of(index, &arranged.list);
    }
    let bounding: BTreeSet<Id<EntityRec>> = arranged
        .list
        .iter()
        .flat_map(|r| core::iter::once(&r.outer).chain(&r.holes))
        .flat_map(|c| c.edges().iter().map(|e| e.tag))
        .collect();
    // a curve drawn again on top of others bounds no region by its own tag and is no loose chain: the side of a
    // rectangle drawn along a side of another was a fourth contour, open, beside the three regions of the two
    let covered: BTreeSet<Id<EntityRec>> =
        arranged.covered.iter().filter_map(|&index| curves.get(index)).map(|c| c.tag).collect();
    let open: Vec<TaggedEdge<Id<EntityRec>>> = curves
        .into_iter()
        .filter(|c| !bounding.contains(&c.tag) && !covered.contains(&c.tag) && !c.curve.is_closed())
        .map(|c| TaggedEdge { curve: c.curve, tag: c.tag })
        .collect();
    for chain in chains(open, tol::WELD).contours {
        let closure = match chain.closure() {
            Closure::Open => ContourClosure::Open,
            Closure::Closed => ContourClosure::Closed,
        };
        found.push(Found { boundary: boundary(&chain), glyph: None, closure, parent: None, mark: None, place: None });
    }
    FoundIn { found, regions: arranged.list }
}
