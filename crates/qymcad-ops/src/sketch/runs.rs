//! THE CURVES OF A SKETCH AS THE CAD READS THEM NOW, in runs: a curve picked stands for the run of curves end to end
//! it lies in (a contour of the sketch still a run), a text for every loop of its letters at its evaluated height, a
//! closed contour for its outer loop or for its region, a whole sketch for every run of its curves and every text;
//! every curve as laid (over the curves the rebuild laid again from the body), in the plane of the sketch, with where
//! that plane stands in the world. The one job owned here: picks of a sketch read
//! as runs of exact curves, for a reader that keeps them away from the sketch.

use std::collections::BTreeSet;

use qymcad_curve2::arrange::Pieces;
use qymcad_curve2::{Contour, Curve};
use qymcad_doc::{
    AnyId, ContourAsked, ContourClosure, ContourRec, ContourUse, DocView, EntityRec, EntityUse, Evaluation, GlyphOf,
    Id, LaidCurves, RegionsByCurves, SketchRec, TextRec,
};
use qymcad_math::Frame3;
use qymcad_phrase::{Phrase, Said, Tone, key};

use super::glyphs::{GlyphLoopAt, loops_of, text_place};
use crate::DerivedFacts;

/// What a sketch is read against.
#[derive(Clone, Copy)]
pub struct SketchRead<'a> {
    /// The document.
    pub doc: DocView<'a>,
    /// The facts: where the sketch stands, its curves laid again.
    pub facts: &'a dyn DerivedFacts,
    /// The values: the height of a text.
    pub evaluation: &'a Evaluation,
}

/// What a closed contour picked gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionRuns {
    /// Its outer loop alone: what a cutter runs round.
    Outline,
    /// The loops of its region: the outer one and those directly inside it ([`ContourRec::parent`]). Of regions side by
    /// side or one in another, the loops of what they cover together: a loop between two of them is no edge of it.
    WithInside,
}

/// Picks of a sketch to be read as runs.
#[derive(Clone, Copy, Debug)]
pub struct RunsAsk<'a> {
    /// The picks: curves, texts and contours of one sketch, or the sketch.
    pub picks: &'a [AnyId],
    /// What a closed contour picked gives.
    pub region: RegionRuns,
}

/// What picks of a sketch make.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchRuns {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Where its plane stands in the world ([`DerivedFacts::sketch_plane`]).
    pub plane: Frame3,
    /// The runs, in the order picked, each once.
    pub runs: Vec<SketchRun>,
}

/// One run of curves end to end in the plane of a sketch, open or closed by its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchRun {
    /// The curves, in running order.
    pub curves: Vec<Curve>,
}

/// Why picks of a sketch make no runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunsRefused {
    /// No pick, or a pick of no sketch nor curve, text or contour of one.
    NothingOfSketch,
    /// The picks lie in two sketches.
    TwoSketches,
    /// The rebuild has not placed the sketch.
    Unseated,
    /// A curve or a text picked is a construction aid.
    Construction,
    /// A curve picked lies in no run, a contour does not read, or a text has no height.
    Broken,
    /// A pick for the place of a hole is no point nor whole circle: a curve of another kind, a text or a contour.
    NotASpot,
}

impl Said for RunsRefused {
    fn phrase(&self) -> Phrase {
        match self {
            RunsRefused::NothingOfSketch => Phrase::new(key!("sketch-runs-nothing")),
            RunsRefused::TwoSketches => Phrase::new(key!("sketch-runs-two-sketches")),
            RunsRefused::Unseated => Phrase::new(key!("sketch-runs-unseated")),
            RunsRefused::Construction => Phrase::new(key!("sketch-runs-construction")),
            RunsRefused::Broken => Phrase::new(key!("sketch-runs-broken")),
            RunsRefused::NotASpot => Phrase::new(key!("sketch-runs-not-a-spot")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RunsRefused::Unseated => Tone::Info,
            RunsRefused::NothingOfSketch
            | RunsRefused::TwoSketches
            | RunsRefused::Construction
            | RunsRefused::Broken
            | RunsRefused::NotASpot => Tone::Refusal,
        }
    }
}

/// THE RUNS THE PICKS OF `ask` MAKE OF ONE SKETCH: a curve its run ([`run_of_curve`]), a contour its outer loop or the
/// loops of its region as asked ([`RegionRuns`]), a text every loop of its letters, the sketch itself every run of its
/// curves drawn and every text of it; each run once, in the order picked - the loops of the regions picked, which are
/// weighed together, where the first of them was - every curve as laid.
///
/// # Errors
///
/// [`RunsRefused`].
pub fn sketch_runs(read: SketchRead<'_>, ask: RunsAsk<'_>) -> Result<SketchRuns, RunsRefused> {
    let RunsAsk { picks, region } = ask;
    let sketch_id = one_sketch(read.doc, picks)?;
    let sketch = read.doc.sketch(sketch_id).ok_or(RunsRefused::NothingOfSketch)?;
    let plane = read.facts.sketch_plane(sketch_id).ok_or(RunsRefused::Unseated)?;
    let relaid = super::relaid::relaid(sketch, read.facts);
    let laid = LaidCurves::Over(&relaid);
    // the regions are looked up by their curves once for every pick; a sketch that closes nowhere has none to find
    let closes = |contour: &ContourRec| contour.glyph.is_none() && contour.closure == ContourClosure::Closed;
    let arranged = sketch.contours.iter().any(closes).then(|| sketch.arranged(laid, Pieces::Joined));
    let list = arranged.as_ref().map_or(&[][..], |arranged| arranged.regions.list.as_slice());
    let regions = RegionsByCurves::of(list);
    let on = PickRead { sketch, laid, regions: &regions, evaluation: read.evaluation };
    let mut taken = Taken { runs: Vec::new(), seen: BTreeSet::new() };
    for pick in picks {
        if region == RegionRuns::WithInside && matches!(pick, AnyId::Contour(_)) {
            for contour in edges_of_regions(on, picks) {
                contour_once(on, contour, &mut taken)?;
            }
        } else {
            runs_of_pick(on, *pick, &mut taken)?;
        }
    }
    Ok(SketchRuns { sketch: sketch_id, plane, runs: taken.runs })
}

/// The contours that bound what the regions picked cover together: of each its own and those directly inside it still
/// usable - the letters of a text among them, not of one that is a construction aid - one met twice, between two
/// regions picked, left out; in the order picked. A letter laid across the edge of a region is no hole of it, as it is
/// none of a profile.
fn edges_of_regions(on: PickRead<'_>, picks: &[AnyId]) -> Vec<Id<ContourRec>> {
    let sketch = on.sketch;
    let mut seen: BTreeSet<Id<ContourRec>> = BTreeSet::new();
    let mut edges: Vec<Id<ContourRec>> = Vec::new();
    for pick in picks {
        let AnyId::Contour(region) = *pick else { continue };
        if !seen.insert(region) {
            continue;
        }
        let inside = sketch.usable_contours(ContourAsked::Region).filter(|inner| inner.parent == Some(region));
        let outer = sketch.contours.get(region).and_then(|record| curve_loop(on, record));
        let held = |inner: &&ContourRec| match (&outer, inner.glyph) {
            (Some(outer), Some(glyph)) => letter_loop(on, glyph).is_some_and(|letter| outer.holds_whole(&letter)),
            (_, _) => true,
        };
        let inside: Vec<Id<ContourRec>> = inside.filter(held).map(|inner| inner.id).collect();
        for loop_of in core::iter::once(region).chain(inside) {
            match edges.iter().position(|held| *held == loop_of) {
                Some(met) => drop(edges.remove(met)),
                None => edges.push(loop_of),
            }
        }
    }
    edges
}

/// THE SKETCH A PICK IS OF: the sketch itself, or the one its curve, text or contour lies in; `None` for anything else.
#[must_use]
pub fn sketch_picked(doc: DocView<'_>, pick: AnyId) -> Option<Id<SketchRec>> {
    if let AnyId::Sketch(sketch) = pick { doc.sketch(sketch).map(|_| sketch) } else { doc.sketch_of(pick) }
}

/// The one sketch every pick lies in.
pub(super) fn one_sketch(doc: DocView<'_>, picks: &[AnyId]) -> Result<Id<SketchRec>, RunsRefused> {
    let mut found: Option<Id<SketchRec>> = None;
    for pick in picks {
        let of = sketch_picked(doc, *pick).ok_or(RunsRefused::NothingOfSketch)?;
        if found.is_some_and(|first| first != of) {
            return Err(RunsRefused::TwoSketches);
        }
        found = Some(of);
    }
    found.ok_or(RunsRefused::NothingOfSketch)
}

/// What one pick of a sketch is read against.
#[derive(Clone, Copy)]
struct PickRead<'a> {
    /// The sketch.
    sketch: &'a SketchRec,
    /// Its curves as laid.
    laid: LaidCurves<'a>,
    /// The regions its curves bound, by their curves.
    regions: &'a RegionsByCurves<'a>,
    /// The values: the height of a text.
    evaluation: &'a Evaluation,
}

/// The runs taken so far and the contours they are, so a contour picked twice runs once.
struct Taken {
    /// The runs, in the order picked.
    runs: Vec<SketchRun>,
    /// The contours run already.
    seen: BTreeSet<Id<ContourRec>>,
}

/// The runs of one pick added to `taken`.
fn runs_of_pick(on: PickRead<'_>, pick: AnyId, taken: &mut Taken) -> Result<(), RunsRefused> {
    match pick {
        AnyId::Entity(curve) => {
            if !on.sketch.draws(curve) {
                return Err(RunsRefused::Construction);
            }
            let contour = run_of_curve(on.sketch, curve).ok_or(RunsRefused::Broken)?;
            contour_once(on, contour, taken)
        }
        AnyId::Contour(contour) => contour_once(on, contour, taken),
        AnyId::Text(text) => {
            let record = on.sketch.texts.get(text).ok_or(RunsRefused::NothingOfSketch)?;
            if record.usage != EntityUse::Geometry {
                return Err(RunsRefused::Construction);
            }
            letters_of(on, record, taken)
        }
        AnyId::Sketch(_) => whole_sketch(on, taken),
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => Err(RunsRefused::NothingOfSketch),
    }
}

/// Every loop of the letters of `text` added to `taken`, but one run already by its contour.
fn letters_of(on: PickRead<'_>, text: &TextRec, taken: &mut Taken) -> Result<(), RunsRefused> {
    for letter in written(on, text)? {
        let contour = on.sketch.contours.iter().find(|contour| contour.glyph == Some(letter.of));
        if contour.is_none_or(|contour| taken.seen.insert(contour.id)) {
            taken.runs.push(run_of(&letter.contour));
        }
    }
    Ok(())
}

/// Every run of the curves the sketch draws - a curve in no run passed over - and every text of it not a construction
/// aid, added to `taken`: a sketch picked whole by its row.
fn whole_sketch(on: PickRead<'_>, taken: &mut Taken) -> Result<(), RunsRefused> {
    let drawn = on.sketch.entities.iter().filter(|curve| on.sketch.draws(curve.id));
    for contour in drawn.filter_map(|curve| run_of_curve(on.sketch, curve.id)).collect::<Vec<_>>() {
        contour_once(on, contour, taken)?;
    }
    for text in on.sketch.texts.iter().filter(|text| text.usage == EntityUse::Geometry) {
        letters_of(on, text, taken)?;
    }
    Ok(())
}

/// The outline of `contour` added to `taken`, unless it runs already.
fn contour_once(on: PickRead<'_>, contour: Id<ContourRec>, taken: &mut Taken) -> Result<(), RunsRefused> {
    if taken.seen.insert(contour) {
        taken.runs.push(outline_of(on, contour)?);
    }
    Ok(())
}

/// THE RUN A CURVE OF A SKETCH LIES IN: the contour of the sketch whose boundary holds it and that is still a run
/// ([`SketchRec::contour_use`] as [`ContourAsked::Run`]) - the one rule of a curve clicked standing for its run, for a
/// path of a sweep and the curves of an engraving alike.
#[must_use]
pub fn run_of_curve(sketch: &SketchRec, curve: Id<EntityRec>) -> Option<Id<ContourRec>> {
    sketch
        .contours
        .iter()
        .filter(|contour| contour.boundary.contains(&curve))
        .find(|contour| sketch.contour_use(contour.id, ContourAsked::Run) == ContourUse::Usable)
        .map(|contour| contour.id)
}

/// The outline of a contour: of curves as laid, of a letter the loop of its text where the text is written.
fn outline_of(on: PickRead<'_>, contour: Id<ContourRec>) -> Result<SketchRun, RunsRefused> {
    let record = on.sketch.contours.get(contour).ok_or(RunsRefused::Broken)?;
    let run = match record.glyph {
        None => curve_loop(on, record).map(|outline| run_of(&outline)),
        Some(glyph) => letter_loop(on, glyph).map(|letter| run_of(&letter)),
    };
    run.ok_or(RunsRefused::Broken)
}

/// The outline of a contour of curves, as laid ([`SketchRec::contour_outline`]), a closed one found among the regions
/// [`PickRead`] holds; `None` for the contour of a letter and for curves that make it no longer.
fn curve_loop(on: PickRead<'_>, record: &ContourRec) -> Option<Contour<Id<EntityRec>>> {
    match record.closure {
        ContourClosure::Closed => on.regions.of_contour(record).map(|region| region.outer.clone()),
        ContourClosure::Open => on.sketch.contour_outline(record, on.laid),
    }
}

/// The loop of a letter where its text is written.
fn letter_loop(on: PickRead<'_>, glyph: GlyphOf) -> Option<Contour<GlyphOf>> {
    let text = on.sketch.texts.get(glyph.text)?;
    let letters = written(on, text).ok()?;
    letters.into_iter().find(|letter| letter.of == glyph).map(|letter| letter.contour)
}

/// The loops of the letters of `text` where it is written.
fn written(on: PickRead<'_>, text: &TextRec) -> Result<Vec<GlyphLoopAt>, RunsRefused> {
    let place = text_place(on.sketch, text, on.evaluation).ok_or(RunsRefused::Broken)?;
    Ok(loops_of(text, place))
}

/// The curves of a contour, in running order.
fn run_of<T: Copy>(contour: &Contour<T>) -> SketchRun {
    SketchRun { curves: contour.edges().iter().map(|edge| edge.curve.clone()).collect() }
}
