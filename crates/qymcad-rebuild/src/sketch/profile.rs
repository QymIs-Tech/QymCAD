//! THE PROFILE OF PICKED CONTOURS, OF ONE SKETCH OR OF SEVERAL LYING IN ONE PLANE: each contour the region its curves
//! enclose (or the loop of a letter), less the letters lying in it, laid on the frame of the first contour's sketch -
//! the regions of another sketch carried onto that frame by the map between the two ([`Map2::between`]), turned over
//! where its normal faces the other way. A sketch off that plane, or of another part, is refused in words. The one job
//! owned here: the wires a profile hands the kernel, with the sources of the side faces they make.

use qymcad_curve2::arrange::{Pieces, Region};
use qymcad_curve2::wire::{EdgeRole, encode};
use qymcad_curve2::{Contour, Frames, Map2, TaggedEdge};
use qymcad_doc::{
    AnyId, ArrangedCurves, ContourAsked, ContourRec, EntityRec, Id, RefusalPlace, SketchRec, node_holding,
};
use qymcad_kernel_port::{EntityKey, ProfileFrom, SideSource};
use qymcad_math::{Frame3, tol};

use super::{
    EdgeFrom, ProfileOf, RegionLoops, SideRanks, as_drawn, contour_place, laid, picked_regions, region_sides,
    sketch_of_contours,
};
use crate::RebuildRefusal;
use crate::ctx::{Ctx, gone};
use crate::letters::{letter_loop, letters_inside};
use crate::pieces::piece_sources;

/// A picked contour of one sketch and its place among all the contours picked.
#[derive(Clone, Copy)]
struct Picked {
    /// Where it stands among the contours of the profile.
    at: usize,
    /// The contour.
    contour: Id<ContourRec>,
}

/// The loops of one picked contour as drawn, laid on the frame of the profile, the sources of the sides they make and
/// what the region is drawn from.
struct LaidRegion {
    loops: RegionLoops,
    sides: Vec<SideSource>,
    from: ProfileFrom,
}

/// What the letters lying directly inside a contour picked do to its region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LettersInside {
    /// They are holes in it.
    Holes,
    /// They leave it whole: the plate a text is cut into.
    Whole,
}

/// THE PROFILE OF `contours`, of one sketch or of several in one plane: each the region whose boundary is cut from the
/// contour's curves, or, for the contour of a letter, the loop of the letter; either less the letters lying directly
/// inside it, or whole under them, as `letters` says; all laid on the frame of the first contour's sketch.
pub(crate) fn profile(
    ctx: &Ctx<'_>,
    contours: &[Id<ContourRec>],
    letters: LettersInside,
) -> Result<ProfileOf, super::Refusal> {
    let first = sketch_of_contours(ctx, contours)?;
    let plane = ctx.sketch_frame(first)?;
    let mut sketches: Vec<Id<SketchRec>> = Vec::new();
    for contour in contours {
        // a contour lost is refused by why, as a path or a section is
        super::usable(ctx, *contour, ContourAsked::Region)?;
        let sketch = ctx.view.sketch_of(AnyId::Contour(*contour)).ok_or_else(|| gone(AnyId::Contour(*contour)))?;
        if !sketches.contains(&sketch) {
            sketches.push(sketch);
        }
    }
    let mut slots: Vec<Option<LaidRegion>> = contours.iter().map(|_| None).collect();
    for sketch in sketches {
        let picked: Vec<Picked> = contours
            .iter()
            .enumerate()
            .filter(|(_, contour)| ctx.view.sketch_of(AnyId::Contour(**contour)) == Some(sketch))
            .map(|(at, contour)| Picked { at, contour: *contour })
            .collect();
        lay_sketch(ctx, Source { sketch, first, plane, letters }, &picked, &mut slots)?;
    }
    let laid: Vec<LaidRegion> = slots.into_iter().flatten().collect();
    let sides: Vec<SideSource> = laid.iter().flat_map(|region| region.sides.iter().copied()).collect();
    let ranked = SideRanks::of(&sides);
    let at = core::cell::Cell::new(0usize);
    let role = |_: &TaggedEdge<EdgeFrom>| {
        let face = ranked.face(at.get());
        at.set(at.get() + 1);
        EdgeRole::Named { face }
    };
    let wires = laid.iter().map(|region| encode(&region.loops.outer, &region.loops.holes, &role)).collect();
    let regions = laid.into_iter().map(|region| region.from).collect();
    Ok(ProfileOf { plane, wires, sides: ranked.sides, regions })
}

/// A sketch whose contours a profile takes, the first sketch of the profile and its frame.
#[derive(Clone, Copy)]
struct Source {
    sketch: Id<SketchRec>,
    first: Id<SketchRec>,
    plane: Frame3,
    letters: LettersInside,
}

/// The regions of the contours `picked` of one sketch, drawn and laid on the profile's frame, into their `slots`.
fn lay_sketch(
    ctx: &Ctx<'_>,
    source: Source,
    picked: &[Picked],
    slots: &mut [Option<LaidRegion>],
) -> Result<(), super::Refusal> {
    let sketch = ctx.sketch(source.sketch)?;
    let map = onto_profile(ctx, source)?;
    let arranged = sketch.arranged(laid(ctx, sketch), Pieces::Joined);
    let ArrangedCurves { curves, regions } = &*arranged;
    let ids: Vec<Id<ContourRec>> = picked.iter().map(|p| p.contour).collect();
    let regions_of = picked_regions(sketch, &ids, &regions.list);
    let edges = regions_of.iter().flatten().flat_map(|r| core::iter::once(&r.outer).chain(&r.holes));
    let pieces = piece_sources(&regions.list, curves, edges.flat_map(Contour::edges));
    for (place, one) in picked.iter().enumerate() {
        let contour_id = one.contour;
        let contour = sketch.contours.get(contour_id).ok_or_else(|| gone(AnyId::Contour(contour_id)))?;
        let region = regions_of.get(place).and_then(Option::as_deref);
        let loops = loops_of(ctx, sketch, LoopsAsk { contour, region, letters: source.letters })?;
        let sides = region_sides(&loops, &pieces);
        let drawn = |c: &Contour<EdgeFrom>| {
            let as_seen = as_drawn(c, curves);
            match map {
                Some(map) => as_seen.transformed(map),
                None => as_seen,
            }
        };
        let laid = RegionLoops { outer: drawn(&loops.outer), holes: loops.holes.iter().map(drawn).collect() };
        let from = ProfileFrom::Sketch(EntityKey::from_bits(contour_id.raw()));
        if let Some(slot) = slots.get_mut(one.at) {
            *slot = Some(LaidRegion { loops: laid, sides, from });
        }
    }
    Ok(())
}

/// What the loops of one contour are read of.
#[derive(Clone, Copy)]
struct LoopsAsk<'a> {
    /// The contour.
    contour: &'a ContourRec,
    /// The region its curves bound; none for the contour of a letter, and for curves that bound none any more.
    region: Option<&'a Region<Id<EntityRec>>>,
    /// What the letters lying in it do.
    letters: LettersInside,
}

/// The loops of one contour: of a letter its own, of curves those of their region; either less the letters lying in it
/// as asked.
fn loops_of(ctx: &Ctx<'_>, sketch: &SketchRec, ask: LoopsAsk<'_>) -> Result<RegionLoops, super::Refusal> {
    let LoopsAsk { contour, region, letters } = ask;
    let not_region = || RebuildRefusal::ContourNotRegion { contour: contour.id }.at(contour_place(contour.id));
    let mut loops = if let Some(glyph) = contour.glyph {
        let letter = letter_loop(ctx, sketch, contour.id, glyph)?;
        RegionLoops {
            outer: letter.renamed(&|edge| Some(EdgeFrom::Letter(edge))).ok_or_else(not_region)?,
            holes: Vec::new(),
        }
    } else {
        let region = region.ok_or_else(not_region)?;
        let holes = region
            .holes
            .iter()
            .map(|hole| hole.renamed(&|curve| Some(EdgeFrom::Curve(curve))))
            .collect::<Option<Vec<_>>>();
        RegionLoops {
            outer: region.outer.renamed(&|curve| Some(EdgeFrom::Curve(curve))).ok_or_else(not_region)?,
            holes: holes.ok_or_else(not_region)?,
        }
    };
    let inside = match letters {
        LettersInside::Holes => letters_inside(sketch, contour.id),
        LettersInside::Whole => Vec::new(),
    };
    for child in inside {
        let inner = letter_loop(ctx, sketch, child.contour, child.glyph)?;
        // a letter loop kept as lying inside this one but crossing it is a stroke over it, not a hole: a document
        // whose text was nested by one point of each loop keeps such a parent. Its own region fills it.
        if loops.outer.holds_whole(&inner) {
            loops.holes.push(inner.renamed(&|edge| Some(EdgeFrom::Letter(edge))).ok_or_else(not_region)?);
        }
    }
    Ok(loops)
}

/// The map that lays the regions of `source`'s sketch on the frame of the profile: `None` for the first sketch, whose
/// frame it is. A sketch of another part than the first's, or off its plane, is refused.
fn onto_profile(ctx: &Ctx<'_>, source: Source) -> Result<Option<Map2>, super::Refusal> {
    if source.sketch == source.first {
        return Ok(None);
    }
    let off = || {
        RebuildRefusal::SketchOffProfile { sketch: source.sketch }
            .at(RefusalPlace::Record(AnyId::Sketch(source.sketch)))
    };
    let part = |sketch| node_holding(ctx.view, AnyId::Sketch(sketch)).map(|node| node.part);
    if part(source.sketch) != part(source.first) {
        return Err(off());
    }
    let own = ctx.sketch_frame(source.sketch)?;
    if !own.plane().holds(source.plane.plane(), tol::SKETCH_WELD) {
        return Err(off());
    }
    Map2::between(Frames { from: own, to: source.plane }).map(Some).ok_or_else(off)
}
