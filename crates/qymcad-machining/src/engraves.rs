//! An engraving of the Machining's section as a request names it: the curves, texts and regions of one sketch of a
//! part brought in, the depth below them, the cutter's diameter and the step in their fields. The one job owned here:
//! the picks of a sketch read into the curves an engraving keeps ([`qymcad_ops::sketch_runs`], carried from the world
//! into the frame of their part as it stands in the CAD now) and a request read into the engraving it asks - the one
//! reading of the operation of the section and of the preview of the tool.

use qymcad_cam::{
    CamSection, CurveRun, CurvesTaken, EngraveRecord, HeightAt, HeightFrom, OperationId, OperationKind, PartCopyId,
    PartEntry, SetupId, SketchPick, SketchSource,
};
use qymcad_doc::{AnyId, DocView, Id, ItemRef, Refusal, SketchRec};
use qymcad_math::Length;
use qymcad_ops::{SketchRead, sketch_runs};
use qymcad_phrase::{Notice, Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{BenchView, RowCode, SectionRequest, SlotValue, Watched};

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, DEPTH, DIAMETER, OperationAsked, STEP};
use crate::named::{OperationSort, RowSort, SectionRecord, operation_named, picks_in};
use crate::section::{told, typed};

/// The slot the curves of a sketch are put in.
pub(crate) const CURVES: &str = "curves";

/// Why picks of a sketch make no curves of an engraving, beyond what the reading of the sketch says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurvesSaid {
    /// The sketch is of no part brought into the machining.
    NotOfPart,
}

impl Said for CurvesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CurvesSaid::NotOfPart => Phrase::new(key!("cam-sketch-not-of-part")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CurvesSaid::NotOfPart => Tone::Refusal,
        }
    }
}

/// THE PARTS BROUGHT IN THAT `sketch` IS OF: those brought in from the component it is drawn in - the one rule of a
/// sketch of a part brought in, for the sketches shown while "Engrave" is in hand and for the curves it takes.
pub(crate) fn parts_of_sketch<'s>(
    doc: DocView<'_>,
    section: &'s CamSection,
    sketch: Id<SketchRec>,
) -> impl Iterator<Item = PartEntry<'s>> {
    let component = qymcad_doc::item_owner(doc, ItemRef::Record(AnyId::Sketch(sketch))).ok();
    section.parts().filter(move |entry| Some(entry.part.source.component) == component)
}

/// What a sketch is read against for an engraving.
#[derive(Clone, Copy)]
pub(crate) struct CurvesRead<'a> {
    /// The document, the facts and the values.
    pub(crate) sketch: SketchRead<'a>,
    /// The data of the section.
    pub(crate) section: &'a CamSection,
    /// The part an engraving read again lies on, kept while the sketch is of it; none for a fresh taking.
    pub(crate) part: Option<PartCopyId>,
    /// The setup a fresh engraving goes into: its copy of the part is taken before another's.
    pub(crate) setup: Option<SetupId>,
}

/// THE CURVES `picks` MAKE FOR AN ENGRAVING: the runs of their sketch ([`sketch_runs`]) on the part brought in from the
/// component the sketch is drawn in - the part `read` names when it is one, else the one the setup `read` names holds,
/// else the one in the most setups - the plane carried from the world into that part's frame by where its component stands
/// in the CAD now, with their print.
///
/// # Errors
///
/// The refusal of the reading of the sketch; a sketch of no part brought in.
pub(crate) fn curves_of(picks: &[AnyId], read: CurvesRead<'_>) -> Result<CurvesTaken, Refusal> {
    let runs = sketch_runs(read.sketch, picks).map_err(|refused| told(&refused))?;
    let parts = || parts_of_sketch(read.sketch.doc, read.section, runs.sketch);
    let machined = read.setup.and_then(|id| read.section.setup(id));
    let part = parts()
        .find(|entry| read.part == Some(entry.id))
        .or_else(|| parts().find(|entry| machined.is_some_and(|setup| setup.parts.contains(&entry.id))))
        .or_else(|| parts().max_by_key(|entry| read.section.setups_of(entry.id).count()))
        .ok_or_else(|| told(&CurvesSaid::NotOfPart))?;
    let component = AnyId::Component(part.part.source.component);
    let world = qymcad_ops::seen_world(read.sketch.doc, read.sketch.facts, component)?;
    let plane = runs.plane.moved(world.inverse());
    let curves: Vec<CurveRun> = runs.runs.into_iter().map(|run| CurveRun { curves: run.curves }).collect();
    let print = qymcad_cam::runs_print(plane, &curves);
    let picks = picks.iter().filter_map(|id| SketchPick::of(*id)).collect();
    Ok(CurvesTaken { part: part.id, plane, runs: curves, source: SketchSource { sketch: runs.sketch, picks, print } })
}

/// WHAT STANDS OF THE ENGRAVINGS after a rebuild: an engraving whose curves, read again from its picks as the sketch
/// stands now, print otherwise than when they were taken - the sketch changed in the CAD - or no longer read - the
/// sketch or a curve of it gone - with the words that say so on its row. The path keeps the curves as taken until the
/// engraving is taken again.
pub(crate) fn watched(view: &BenchView<'_>, section: &CamSection) -> Vec<Watched> {
    let sketch = SketchRead { doc: view.doc, facts: view.facts, evaluation: view.evaluation };
    section
        .operations()
        .filter_map(|entry| {
            let OperationKind::Engrave(record) = &entry.op.kind else { return None };
            let taken = &record.curves.source;
            let picks: Vec<AnyId> = taken.picks.iter().map(|pick| pick.id()).collect();
            let read = CurvesRead { sketch, section, part: Some(record.curves.part), setup: None };
            let key = match curves_of(&picks, read) {
                Ok(now) if now.source.print == taken.print => return None,
                Ok(_) => key!("cam-engrave-changed-notice"),
                Err(_) => key!("cam-engrave-gone-notice"),
            };
            let about =
                RowCode::numbered(OperationId::row(RowSort::Operation(OperationSort::Engrave)), entry.id.raw())?;
            Some(Watched { about, notice: Some(Notice { tone: Tone::Warning, phrase: Phrase::new(key) }), kept: None })
        })
        .collect()
}

/// The records a slot holds.
fn ids_of(picks: &[SlotValue]) -> Vec<AnyId> {
    picks
        .iter()
        .filter_map(|value| {
            let SlotValue::Item(Picked { item: ItemRef::Record(id), .. }) = value else { return None };
            Some(*id)
        })
        .collect()
}

/// THE ENGRAVING `request` ASKS: the curves its picks make ([`curves_of`]), cut in the setup chosen, the
/// cutter of the diameter typed (1 mm untyped), down from the plane of the curves by the depth typed (0.5 mm untyped),
/// in steps of the step typed (the whole depth untyped).
///
/// # Errors
///
/// The picks make no curves, the part is in no setup, a value is a formula over names.
pub(crate) fn engrave_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<OperationAsked, Refusal> {
    // an engraving changed stays on the part it lies on, though another was brought in from the same component since
    let part = operation_named(request, read.section).and_then(|op| match &op.kind {
        OperationKind::Engrave(record) => Some(record.curves.part),
        OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Drill(_) => None,
    });
    let sketch = SketchRead { doc: read.doc, facts: read.facts, evaluation: read.evaluation };
    let setup = crate::op_setup::asked(request, read.section)?.of_plan(read.section, None);
    let picks = ids_of(&picks_in(request, CURVES));
    let curves = curves_of(&picks, CurvesRead { sketch, section: read.section, part, setup })?;
    let setup = crate::op_setup::of_parts(request, read.section, &[curves.part])?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let mut record = EngraveRecord::of(curves);
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => qymcad_cam::CamTool::fresh_engraver().typed(number(DIAMETER)?.map(Length::mm)),
    };
    let depth = number(DEPTH)?.unwrap_or(qymcad_cam::FIRST_DEPTH);
    record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-depth) };
    record.step_down = number(STEP)?.map_or(Length::mm(depth), Length::mm);
    record.rates = crate::op_rates::cut_rates(request, record.rates)?;
    Ok(OperationAsked { setup, tool, kind: OperationKind::Engrave(record), part_at: None })
}
