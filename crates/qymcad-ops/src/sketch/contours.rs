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

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use qymcad_curve2::arrange::{KeptArrangement, Pieces, Region, TaggedCurve};
use qymcad_curve2::weld::chains;
use qymcad_curve2::{Closure, Contour, Curve, TaggedEdge};
use qymcad_doc::{
    AnyId, ArrangedCurves, ContourClosure, ContourRec, DependencyIndex, Edit, EntityRec, Evaluation, GlyphOf, Id,
    LaidCurves, Refusal, RegionMark, RegionsByCurves, SketchRec, Store, StoreEdit,
};
use qymcad_math::{Best, Box2, Point2, Span2, tol};
use qymcad_threads::ThreadBudget;

use super::glyphs::{GlyphLoopAt, text_loops};
use crate::Cascade;
use crate::remove::{deletion, remove_all};

mod frame;
mod regions;
mod standing;
use super::caught::Caught;
use frame::frame;
use regions::{boundary, glyph_parent, region_around};
use standing::ContourIndex;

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
    /// The threads the curves are met on; `None` for the calling thread alone.
    pub(super) threads: Option<&'r ThreadBudget>,
}

/// How far the contours of a sketch are found again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContourPass {
    /// Every region of the sketch found and matched to the contours it held, the contours of regions gone removed.
    Whole,
    /// A frame of a drag that follows the frame before ([`super::DragHold`], [`qymcad_doc::History::gesture_follow`]):
    /// only the regions of the curves tied to the curves that moved are found again and matched, and a contour of the
    /// group no region of it holds goes or waits as in the whole pass. What a frame leaves is provisional: the finish
    /// of the gesture finds every contour again from the contours the gesture began with ([`after_frames`]), so the
    /// contours it ends with are those of a whole pass. On the sketch of 566 curves of the shipped case example the
    /// whole pass was 37 % of a frame, 2 ms, for the four lines of one rectangle moved.
    Frame,
}

/// Finds the contours of a sketch again when its curves, points or texts changed since the revision the edit started
/// from, or when it has projected curves the rebuild laid again (they may stand elsewhere than its points say), keeps
/// the id of every contour whose region is still there, and removes the others by the one delete policy (a node that
/// read a removed contour stays, red with the cause). A projected curve is read as the rebuild laid it, every other
/// curve as its points stand.
pub(super) fn refresh(edit: &mut Edit<'_>, refound: &Refound<'_>, kept: &mut KeptCurves) -> Result<(), Refusal> {
    let Refound { sketch: id, pass, threads, .. } = *refound;
    let Some(sketch) = edit.view().sketch(id).cloned() else {
        return Ok(());
    };
    if let Some(threads) = threads {
        kept.followed.spread_on(threads);
        kept.group.spread_on(threads);
        sketch.remembered.spread_on(threads);
    }
    if !drawn_otherwise(edit, &sketch, refound) {
        return Ok(());
    }
    if pass == ContourPass::Frame {
        return frame(edit, &sketch, refound, kept);
    }
    let standing = ContourIndex::caught_up(&mut kept.standing, &sketch);
    whole(edit, &sketch, refound, None, standing)?;
    // the contours this pass wrote read into the index now: left to the next pass, a step after a copy of 2 048
    // rectangles read 2 048 contours for one rectangle resized
    if let Some(written) = edit.view().sketch(id) {
        let _standing = ContourIndex::caught_up(&mut kept.standing, written);
    }
    Ok(())
}

/// Whether the contours of `sketch` are drawn of anything but what they were before the edit: its curves, its points
/// and its texts, the size of the letters, the curves of its projections.
fn drawn_otherwise(edit: &Edit<'_>, sketch: &SketchRec, refound: &Refound<'_>) -> bool {
    let Some(was) = edit.base().view().sketch(sketch.id) else {
        return !sketch.entities.is_empty() || !sketch.texts.is_empty();
    };
    was.entities != sketch.entities
        || was.points != sketch.points
        || was.texts != sketch.texts
        || !refound.relaid.is_empty()
        || texts_resized(edit, sketch, refound.evaluation)
}

/// The whole pass: every contour found again and matched, the contours of regions gone removed.
/// `known` is what [`find`] finds in `sketch` where it was found already; `standing` the index of its contours, where
/// one is kept: without it every contour is matched.
fn whole(
    edit: &mut Edit<'_>,
    sketch: &SketchRec,
    refound: &Refound<'_>,
    known: Option<&[Found]>,
    standing: Option<&ContourIndex>,
) -> Result<(), Refusal> {
    let fresh;
    let found: &[Found] = if let Some(known) = known {
        known
    } else {
        fresh = find(sketch, refound);
        &fresh
    };
    let before = Before { matchable: matchable(sketch), awaiting: awaiting(sketch) };
    let ids = match_ids(standing, &before, found, || edit.new_id());
    let mut written = sketch.clone();
    let kept: BTreeSet<Id<ContourRec>> = ids.iter().copied().collect();
    let left: Vec<Id<ContourRec>> = sketch.contours.ids().filter(|c| !kept.contains(c)).collect();
    let past_touching = read_past_touching(edit, sketch, refound, Matched { ids: &ids, found });
    {
        let mut contours = StoreEdit::over(&mut written.contours);
        for (index, contour) in found.iter().enumerate() {
            let Some(id) = ids.get(index).copied() else {
                continue;
            };
            let kept = past_touching.get(&id).cloned();
            let record = ContourRec {
                id,
                boundary: kept.unwrap_or_else(|| contour.boundary.clone()),
                parent: contour.parent.and_then(|p| ids.get(p).copied()),
                closure: contour.closure,
                glyph: contour.glyph,
                mark: contour.mark,
                place: contour.place,
            };
            write_found(&mut contours, &sketch.contours, record)?;
        }
    }
    settle_left(edit, written, &left)
}

/// The contours found and the id each takes, place by place.
#[derive(Clone, Copy)]
struct Matched<'m> {
    ids: &'m [Id<ContourRec>],
    found: &'m [Found],
}

/// THE BOUNDARIES READ PAST CURVES THAT TOUCH THEM, KEPT, by contour: a contour that named its region without the
/// closed curves touching the loop at one point ([`RegionsByCurves::of_contour`]), before the edit as after it, goes on
/// naming it so. Written with those curves, it stood for the region with the touching disc taken out. Reported
/// behaviour: any dimension of the sketch of a case changed, a plate with a circle tangent to its edge from inside lost
/// the disc, and the hole cut through it there removed nothing.
fn read_past_touching(
    edit: &Edit<'_>,
    sketch: &SketchRec,
    refound: &Refound<'_>,
    matched: Matched<'_>,
) -> BTreeMap<Id<ContourRec>, Vec<Id<EntityRec>>> {
    let base = edit.base().view();
    let Some(was) = base.sketch(sketch.id) else { return BTreeMap::new() };
    let round = |curve: &Id<EntityRec>| {
        sketch.entities.get(*curve).and_then(|curve| sketch.curve(curve)).is_some_and(|curve| curve.is_closed())
    };
    let past = |id: &Id<ContourRec>, found: &Found| {
        let old = was.contours.get(*id).filter(|old| !old.boundary.is_empty())?;
        let (held, now) = (curve_set(&old.boundary), curve_set(&found.boundary));
        (now.is_superset(&held) && now.len() > held.len() && now.difference(&held).all(round)).then_some(old)
    };
    let asked: Vec<&ContourRec> =
        matched.ids.iter().zip(matched.found).filter_map(|(id, found)| past(id, found)).collect();
    if asked.is_empty() {
        return BTreeMap::new();
    }
    let before = was.arranged(LaidCurves::Over(refound.relaid), Pieces::Joined);
    let after = sketch.arranged(LaidCurves::Over(refound.relaid), Pieces::Joined);
    let (before, after) = (RegionsByCurves::of(&before.regions.list), RegionsByCurves::of(&after.regions.list));
    let past_both = |old: &&ContourRec| {
        [&before, &after].iter().all(|regions| matches!(regions.of_contour(old), Some(Cow::Owned(_))))
    };
    asked.into_iter().filter(past_both).map(|old| (old.id, old.boundary.clone())).collect()
}

/// `record` WRITTEN AMONG `contours` where `was`, the contours before the pass, holds another under its id or none: a
/// contour written as it stood names it in the log of the store, and what reads the log reads every contour of the
/// sketch for one line moved.
fn write_found(
    contours: &mut StoreEdit<'_, ContourRec>,
    was: &Store<ContourRec>,
    record: ContourRec,
) -> Result<(), Refusal> {
    if was.get(record.id) == Some(&record) {
        return Ok(());
    }
    drop(contours.remove(record.id));
    contours.insert(record)?;
    Ok(())
}

/// THE SKETCH `written` PUT IN ITS SLOT with the contours `left` without a region settled ([`left_behind`]): those a
/// node reads emptied to wait, the rest removed by the delete policy.
fn settle_left(edit: &mut Edit<'_>, mut written: SketchRec, left: &[Id<ContourRec>]) -> Result<(), Refusal> {
    let Leftover { waits, gone } = left_behind(edit, left);
    empty_waiting(&mut written, &waits);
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

/// WHAT BECOMES OF THE CONTOURS `left` WITHOUT A REGION: one a node still reads waits for its region - the node builds
/// of its other contours meanwhile, red when none is left - and the region drawn again in its place takes its id
/// ([`match_ids`]); one nothing reads goes. A contour nested in another names it as its parent and reads nothing of it.
/// The readers are looked up over the whole document only when a contour is left: most passes keep every id.
fn left_behind(edit: &Edit<'_>, left: &[Id<ContourRec>]) -> Leftover {
    if left.is_empty() {
        return Leftover { waits: Vec::new(), gone: Vec::new() };
    }
    let readers = DependencyIndex::outside_sketches(edit.view().as_view());
    let read = |c: &Id<ContourRec>| {
        readers.dependents_of(AnyId::Contour(*c)).iter().any(|reader| !matches!(reader, AnyId::Contour(_)))
    };
    Leftover {
        waits: left.iter().copied().filter(|c| read(c)).collect(),
        gone: left.iter().copied().filter(|c| !read(c)).map(AnyId::Contour).collect(),
    }
}

/// THE CONTOURS `waits` OF `sketch` MADE TO WAIT for their region ([`ContourRec::waiting`]): the one place the
/// operations of a sketch make a contour wait - the pass of the contours, and the removal of a curve or a text.
pub(crate) fn empty_waiting(sketch: &mut SketchRec, waits: &[Id<ContourRec>]) {
    let mut contours = StoreEdit::over(&mut sketch.contours);
    for id in waits {
        if let Some(contour) = contours.get_mut(*id) {
            *contour = contour.clone().waiting();
        }
    }
}

/// WHAT THE FRAMES OF A DRAG FOUND THEIR CONTOURS FROM, kept by the gesture that holds them ([`super::DragHold`]): the
/// stores of points and curves of the last frame and the curves the rebuild laid again, with what was found in them,
/// and the groups of the curves.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptCurves {
    kept: Option<FoundFrom>,
    /// The groups of the curves of the frame before, each cut again only where its curves did more than go together
    /// ([`KeptArrangement::regions_followed`]).
    followed: KeptArrangement<Id<EntityRec>>,
    /// The group a frame looks at alone, apart from the memory of the whole sketch, which it would replace.
    group: KeptArrangement<Id<EntityRec>>,
    /// The contours of the sketch by what they are cut from, as the last pass read them ([`ContourIndex`]).
    standing: Option<Caught<ContourRec, ContourIndex>>,
}

/// What the contours of a frame were found from, and what the whole pass found in it where the frame made one.
#[derive(Clone, Debug)]
struct FoundFrom {
    points: Store<qymcad_doc::SketchPointRec>,
    entities: Store<EntityRec>,
    relaid: BTreeMap<Id<EntityRec>, Curve>,
    found: Option<Vec<Found>>,
}

impl KeptCurves {
    /// Keeps what the contours of this frame are found from: the points and the curves of `sketch`, and `relaid`.
    fn keep(&mut self, sketch: &SketchRec, relaid: &BTreeMap<Id<EntityRec>, Curve>) {
        self.kept = Some(FoundFrom {
            points: sketch.points.clone(),
            entities: sketch.entities.clone(),
            relaid: relaid.clone(),
            found: None,
        });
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
    /// of a drag of a sketch of fewer than [`frame::GROUPED_FROM`] curves or of a group of more than half of it found
    /// every contour again after the last frame had just found them: 66-88 % of the finish of a drag of the sample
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
/// frames of a drag, gives what the last frame found by the whole pass where it found that ([`DragHold::found_for`]);
/// how far a drag carried what it moves as one body is written by its last frame ([`super::DragHold::landed`]).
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
        // what the frames carried is let go: the contours the gesture ends with are found from the curves themselves
        sketch.remembered.forget_followed();
        let refound =
            Refound { sketch: id, evaluation: &evaluation, relaid: &relaid, pass: ContourPass::Whole, threads: None };
        whole(edit, &sketch, &refound, known, None)?;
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
///
/// A found contour `standing` says can only be one contour ([`ContourIndex::only_ones`]) takes its id at once: the
/// first matching would pair the two whatever the rest is, so the others are matched as if the pair were in it. In a
/// grid of 128 by 128 a line dragged leaves every cell cut from the lines it was cut from, and none of 15 876 is
/// matched.
fn match_ids(
    standing: Option<&ContourIndex>,
    before: &Before<'_>,
    found: &[Found],
    mut fresh: impl FnMut() -> Id<ContourRec>,
) -> Vec<Id<ContourRec>> {
    let mut ids = standing.map_or_else(|| vec![None; found.len()], |standing| standing.only_ones(found));
    let taken: BTreeSet<Id<ContourRec>> = ids.iter().flatten().copied().collect();
    let left: Vec<&ContourRec> = before.matchable.iter().copied().filter(|c| !taken.contains(&c.id)).collect();
    let unmatched = ids.iter().filter(|id| id.is_none()).count();
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, left.len() + unmatched);
    let mut free = same_first(&left, found, &mut ids);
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
    for (index, contour) in found.iter().enumerate().filter(|(index, _)| ids[*index].is_none()) {
        groups.entry(Same::as_found(contour)).or_default().found.push(index);
    }
    for (at, old) in free.iter().enumerate() {
        if let Some(group) = groups.get_mut(&Same::as_stored(old)) {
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
    // the sets are made once: a line led across a drawing left some tens of either, each made anew for every other
    let mut stood: Vec<BTreeSet<Id<EntityRec>>> = free.iter().map(|old| curve_set(&old.boundary)).collect();
    let unmatched = found.iter().enumerate().filter(|(index, c)| ids[*index].is_none() && c.glyph.is_none());
    let wanted: BTreeMap<usize, BTreeSet<Id<EntityRec>>> =
        unmatched.map(|(index, contour)| (index, curve_set(&contour.boundary))).collect();
    loop {
        let mut best = Best::most();
        for (&index, wanted) in wanted.iter().filter(|(index, _)| ids[**index].is_none()) {
            let closure = found.get(index).map(|contour| contour.closure);
            for (at, _) in free.iter().enumerate().filter(|(_, old)| Some(old.closure) == closure) {
                let shared = stood.get(at).map_or(0, |stood| stood.intersection(wanted).count());
                if shared > 0 {
                    best.offer(shared, Pairing { found: index, old: at });
                }
            }
        }
        let Some(pairing) = best.found() else {
            break;
        };
        ids[pairing.found] = Some(free.swap_remove(pairing.old).id);
        stood.swap_remove(pairing.old);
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
        /// The curves its boundary is cut from, ascending, each once.
        curves: Vec<Id<EntityRec>>,
    },
}

impl Same {
    /// The key of a contour found.
    fn as_found(found: &Found) -> Same {
        Same::of(found.glyph, found.closure, &found.boundary)
    }

    /// The key of a contour that stands.
    fn as_stored(contour: &ContourRec) -> Same {
        Same::of(contour.glyph, contour.closure, &contour.boundary)
    }

    /// The key of a contour of `glyph`, or else of the curves of `boundary` closing as `closure` says.
    fn of(glyph: Option<GlyphOf>, closure: ContourClosure, boundary: &[Id<EntityRec>]) -> Same {
        if let Some(glyph) = glyph {
            return Same::Glyph(glyph);
        }
        let mut curves = boundary.to_vec();
        curves.sort_unstable();
        curves.dedup();
        Same::Curves { closure, curves }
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
fn find(sketch: &SketchRec, refound: &Refound<'_>) -> Vec<Found> {
    let arranged = sketch.arranged(LaidCurves::Over(refound.relaid), Pieces::Joined);
    found_with_texts(sketch, refound, &arranged)
}

/// The contours `arranged` holds, and the loops of the texts of `sketch` among them.
fn found_with_texts(sketch: &SketchRec, refound: &Refound<'_>, arranged: &ArrangedCurves) -> Vec<Found> {
    let mut found = found_in(arranged);
    let arranged = &arranged.regions.list;
    let loops = text_loops(sketch, refound.evaluation);
    let base = found.len();
    for (index, one) in loops.iter().enumerate() {
        let parent = match glyph_parent(index, &loops) {
            Some(glyph) => Some(base + glyph),
            None => region_around(&one.contour, arranged),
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

/// `curves` and the regions they enclose, by the rule the sketch is read by ([`SketchRec::arranged`]), a group gone
/// whole since the frame before carried.
fn followed(curves: Arc<[TaggedCurve<Id<EntityRec>>]>, kept: &mut KeptArrangement<Id<EntityRec>>) -> ArrangedCurves {
    let regions = kept.regions_followed(&curves, tol::SKETCH_WELD, Pieces::Joined);
    ArrangedCurves { curves, regions }
}

/// The contours `arranged` holds: every region, with the region it lies directly inside, then every open chain of the
/// curves that bound no region.
fn found_in(arranged: &ArrangedCurves) -> Vec<Found> {
    let ArrangedCurves { curves, regions: arranged } = arranged;
    let marks = RegionMark::of_all(&arranged.list);
    let mut found: Vec<Found> = arranged
        .list
        .iter()
        .zip(marks)
        .zip(&arranged.inside)
        .map(|((r, mark), inside)| Found {
            boundary: boundary(&r.outer),
            glyph: None,
            closure: ContourClosure::Closed,
            parent: *inside,
            mark,
            place: match r.outer.bounds() {
                Box2::Spanned(span) => Some(span),
                Box2::Empty => None,
            },
        })
        .collect();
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
        .iter()
        .filter(|c| !bounding.contains(&c.tag) && !covered.contains(&c.tag) && !c.curve.is_closed())
        .map(|c| TaggedEdge { curve: c.curve.clone(), tag: c.tag })
        .collect();
    for chain in chains(open, tol::WELD).contours {
        let closure = match chain.closure() {
            Closure::Open => ContourClosure::Open,
            Closure::Closed => ContourClosure::Closed,
        };
        found.push(Found { boundary: boundary(&chain), glyph: None, closure, parent: None, mark: None, place: None });
    }
    found
}
