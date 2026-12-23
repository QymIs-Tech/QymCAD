//! The pass of a frame of a held gesture over the contours of a sketch: only the curves that moved since the frame
//! before, and the curves tied to them, have their regions found again; every other contour stands as it was. The one
//! job owned here: the contours of one frame of a drag.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_curve2::arrange::{Pieces, TaggedCurve, tied};
use qymcad_doc::{ContourRec, Edit, EntityRec, HeldAs, Id, LaidCurves, Refusal, SketchRec, StoreEdit};
use qymcad_math::tol;

use super::{
    Before, Found, KeptCurves, Refound, followed, found_in, found_with_texts, match_ids, matchable, settle_left,
    write_found,
};

/// The fewest curves a frame looks for the group of what moved among: the group is found from the box of every curve,
/// a spline laid as points for it, and among a few curves the whole pass costs no more.
pub(super) const GROUPED_FROM: usize = 16;

/// THE PASS OF A FRAME that follows the frame before (see [`super::ContourPass::Frame`]): the curves that moved since
/// the frame before and the curves tied to them ([`qymcad_curve2::arrange::tied`]) have their regions and open chains
/// found again and matched to the contours of those curves; a contour of the group no region of it holds goes or waits
/// as in the whole pass ([`super::left_behind`]); every other contour stands as it was. Where the curves were added or
/// taken away, the texts changed, or the group is most of the sketch, every contour is found again.
pub(super) fn frame(
    edit: &mut Edit<'_>,
    sketch: &SketchRec,
    refound: &Refound<'_>,
    kept: &mut KeptCurves,
) -> Result<(), Refusal> {
    let curves = frame_curves(edit, sketch, refound, kept);
    let group = match moved_group(&curves, kept) {
        Moved::Nothing => return Ok(()),
        Moved::Group(group) => Some(group),
        Moved::Whole => None,
    };
    let now = &curves.now;
    let found = if let Some(group) = &group {
        let group = group.iter().filter_map(|k| now.get(*k).cloned()).collect();
        found_in(&followed(group, &mut kept.group))
    } else {
        begun_from(edit, sketch.id, refound, kept);
        let arranged = Arc::new(followed(now.clone(), &mut kept.followed));
        // what the view asks of the sketch next is what was just worked out
        let held_as = if kept.followed.carried() { HeldAs::Followed } else { HeldAs::Exact };
        sketch.remember_frame(LaidCurves::Over(refound.relaid), held_as, &arranged);
        found_with_texts(sketch, refound, &arranged)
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
    // a contour emptied in a frame takes its id back at the finish of the gesture ([`super::after_frames`]), not within
    // it
    let before = Before { matchable: old, awaiting: Vec::new() };
    let ids = match_ids(&before, &found, || edit.new_id());
    let old = before.matchable;
    let refound_ids: BTreeSet<Id<ContourRec>> = ids.iter().copied().collect();
    let written = written_frame(sketch, &Matched { found: &found, ids: &ids, old: &old, refound: &refound_ids })?;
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
    // what the whole pass finds in the sketch as it stands, kept for the finish of the gesture; what was carried is not
    // what it finds to the bit
    if group.is_none() && sketch.texts.is_empty() && !kept.followed.carried() {
        kept.keep_found(found);
    }
    Ok(())
}

/// The first frame of a gesture follows the drawing it began from: the regions the sketch had are remembered with it,
/// and a drawing dragged whole carries them from the first step on.
fn begun_from(edit: &Edit<'_>, sketch: Id<SketchRec>, refound: &Refound<'_>, kept: &mut KeptCurves) {
    if kept.followed.follows() {
        return;
    }
    if let Some(was) = edit.base().view().sketch(sketch) {
        let begun = was.arranged(LaidCurves::Over(refound.relaid), Pieces::Joined);
        kept.followed.follow_from(&begun.curves, &begun.regions, tol::SKETCH_WELD, Pieces::Joined);
    }
}

/// The geometry curves of a sketch before the frame and now: before only where the base holds the sketch with the
/// same texts, taken from the frame before where it laid them.
struct FrameCurves {
    was: Option<Vec<TaggedCurve<Id<EntityRec>>>>,
    now: Vec<TaggedCurve<Id<EntityRec>>>,
}

/// The curves of the frame before and of this frame; only the curves of points that moved are laid again
/// ([`laid_again`]).
fn frame_curves(edit: &Edit<'_>, sketch: &SketchRec, refound: &Refound<'_>, kept: &mut KeptCurves) -> FrameCurves {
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
    FrameCurves { was, now }
}

/// What a frame moved: nothing, a group of the curves to find again, or so much that every contour is found again.
enum Moved {
    Nothing,
    Group(Vec<usize>),
    Whole,
}

/// The group of the curves that moved, by their places among the curves now; every contour is found again where the
/// curves were added or taken away, or the group is empty or most of the sketch.
fn moved_group(curves: &FrameCurves, kept: &mut KeptCurves) -> Moved {
    let FrameCurves { was, now } = curves;
    let Some(was) =
        was.as_ref().filter(|was| was.len() == now.len() && was.iter().zip(now).all(|(a, b)| a.tag == b.tag))
    else {
        return Moved::Whole;
    };
    let moved: Vec<usize> =
        now.iter().zip(was).enumerate().filter(|(_, (a, b))| a.curve != b.curve).map(|(k, _)| k).collect();
    if moved.is_empty() {
        return Moved::Nothing;
    }
    // the group holds what moved: more than half the curves moved are most of the sketch before the group is looked for
    if 2 * moved.len() > now.len() {
        return Moved::Whole;
    }
    // what the moved curves touched before the frame and touch after it: a curve that leaves the curves it crossed
    // leaves a cell of them to be made whole again, found only from the curves it touched before.
    // Reported behaviour: a line dragged off the grid it crossed left one cell of the grid with no loop.
    // The memory of the groups answers it from the groups the moved curves stood in and reach, without a try of every
    // pair: taken first to the curves before the frame (it may stand on an older drawing, whose groups are not those
    // the moved curves left), then to the curves after it. Where it joined every group again the pass over every curve
    // answers.
    let group = if now.len() < GROUPED_FROM {
        Vec::new()
    } else {
        let _before = kept.followed.changed_groups(was, tol::SKETCH_WELD);
        kept.followed.changed_groups(now, tol::SKETCH_WELD).unwrap_or_else(|| {
            let before = tied(was, &moved, tol::SKETCH_WELD);
            tied(now, &before, tol::SKETCH_WELD)
        })
    };
    if !group.is_empty() && 2 * group.len() <= now.len() { Moved::Group(group) } else { Moved::Whole }
}

/// The contours a frame found, the ids matched to them by place, the contours looked at, and the ids found again.
struct Matched<'a> {
    found: &'a [Found],
    ids: &'a [Id<ContourRec>],
    old: &'a [&'a ContourRec],
    refound: &'a BTreeSet<Id<ContourRec>>,
}

/// The sketch with every contour found written under its id. A region alone among its curves lies where the contour
/// it keeps the id of lay, unless that one lay in a region of the group: the regions of other groups are not looked
/// at in a frame.
fn written_frame(sketch: &SketchRec, matched: &Matched<'_>) -> Result<SketchRec, Refusal> {
    let Matched { found, ids, old, refound } = *matched;
    let parents: BTreeMap<Id<ContourRec>, Option<Id<ContourRec>>> = old.iter().map(|c| (c.id, c.parent)).collect();
    let mut written = sketch.clone();
    let mut contours = StoreEdit::over(&mut written.contours);
    for (index, contour) in found.iter().enumerate() {
        let Some(id) = ids.get(index).copied() else {
            continue;
        };
        let parent = match contour.parent.and_then(|p| ids.get(p).copied()) {
            Some(parent) => Some(parent),
            None => parents.get(&id).copied().flatten().filter(|p| !refound.contains(p)),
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
        write_found(&mut contours, &sketch.contours, record)?;
    }
    Ok(written)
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
