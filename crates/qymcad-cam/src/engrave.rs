//! The engraving of a setup as the document keeps it: curves of a sketch of the CAD copied when they were taken, laid
//! in the plane of the sketch carried into the frame of their part, with where they came from and a print of them.
//! The one job owned here: the shape of the record and the check of its own values, so a file read and an operation
//! applied hold the same law. The curves are the truth of the path; the source names what to take again, the print
//! tells a sketch changed in the CAD since.

use qymcad_curve2::{Contour, Curve, TaggedEdge};
use qymcad_doc::{AnyId, ContourRec, EntityRec, Id, SketchRec, TextRec};
use qymcad_math::{Bits128, Frame3, Length};
use qymcad_toolpath::{FlatEndMillSize, InputRefusal};
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, Cutter, HeightAt, HeightFrom, JobValues, OpHeights, OpRates, PartCopyId};

/// THE ENGRAVING as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngraveRecord {
    /// The curves it runs along.
    pub curves: CurvesTaken,
    /// The cutter.
    pub cutter: Cutter,
    /// The four heights; the chain is the plane of the curves.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
}

/// CURVES OF A SKETCH AS THEY WERE TAKEN: the plane of the sketch in the frame of the part they lie on, their runs in
/// it, and their source. The path reads the runs and never the sketch, so a sketch changed or gone in the CAD changes
/// no path until the engraving is taken again; a part brought in again carries them with its copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurvesTaken {
    /// The part brought in they lie on: the frame the plane is kept in.
    pub part: PartCopyId,
    /// The plane of the sketch, in the frame of the part: carried onto the copy by where the copy stands.
    pub plane: Frame3,
    /// The runs, in the order they are cut.
    pub runs: Vec<CurveRun>,
    /// Where they came from.
    pub source: SketchSource,
}

/// One run of curves end to end in the plane, open or closed by its ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveRun {
    /// The curves, in running order.
    pub curves: Vec<Curve>,
}

/// The sketch curves were taken from and what of it was picked: what a reopened engraving puts back in its slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchSource {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What was picked of it.
    pub picks: Vec<SketchPick>,
    /// The print of the runs as taken ([`runs_print`]): compared with the sketch as it stands after a rebuild.
    pub print: Bits128,
}

/// A thing of a sketch picked for an engraving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SketchPick {
    /// A curve: the run it lies in.
    Curve(Id<EntityRec>),
    /// A text: every loop of its letters.
    Text(Id<TextRec>),
    /// A closed contour, a region clicked: its outer loop.
    Contour(Id<ContourRec>),
    /// The sketch, selected by its row: every run of its curves and every text of it.
    Sketch(Id<SketchRec>),
}

impl SketchPick {
    /// The pick a record of a sketch is; `None` for a record that is no curve, text or contour.
    #[must_use]
    pub fn of(id: AnyId) -> Option<SketchPick> {
        match id {
            AnyId::Entity(curve) => Some(SketchPick::Curve(curve)),
            AnyId::Text(text) => Some(SketchPick::Text(text)),
            AnyId::Contour(contour) => Some(SketchPick::Contour(contour)),
            AnyId::Sketch(sketch) => Some(SketchPick::Sketch(sketch)),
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
            | AnyId::FreeContour(_) => None,
        }
    }

    /// The record the pick names.
    #[must_use]
    pub fn id(self) -> AnyId {
        match self {
            SketchPick::Curve(curve) => AnyId::Entity(curve),
            SketchPick::Text(text) => AnyId::Text(text),
            SketchPick::Contour(contour) => AnyId::Contour(contour),
            SketchPick::Sketch(sketch) => AnyId::Sketch(sketch),
        }
    }
}

impl CurvesTaken {
    /// The runs as contours tagged by their place: the one reading of the runs, for their check and for their path.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::CurvesBroken`] for no run, a run of no curve, a curve not finite or a gap inside a run.
    pub fn contours(&self) -> Result<Vec<Contour<u32>>, CamRefusal> {
        if self.runs.is_empty() {
            return Err(CamRefusal::CurvesBroken);
        }
        let mut contours = Vec::with_capacity(self.runs.len());
        for (place, run) in self.runs.iter().enumerate() {
            let tag = u32::try_from(place).map_err(|_| CamRefusal::CurvesBroken)?;
            let edges = run.curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag }).collect();
            contours.push(Contour::new(edges).map_err(|_| CamRefusal::CurvesBroken)?);
        }
        Ok(contours)
    }
}

/// What the print of runs is taken over: the plane and the runs, as the section writes them.
#[derive(Serialize)]
struct Printed<'a> {
    plane: Frame3,
    runs: &'a [CurveRun],
}

/// THE PRINT OF RUNS: the digest of the plane and the runs ([`qymcad_doc::record_digest`]) - two takings of the same
/// curves at the same place print alike, a curve moved prints otherwise.
#[must_use]
pub fn runs_print(plane: Frame3, runs: &[CurveRun]) -> Bits128 {
    Bits128::of(qymcad_doc::record_digest(&Printed { plane, runs }))
}

/// The cutter of a fresh engraving: T1, 1 mm, two flutes 3 mm long - an engraver of a router in wood and plastics.
const ENGRAVER: Cutter =
    Cutter { number: 1, size: FlatEndMillSize { diameter: Length::mm(1.0), flutes: 2, flute_length: Length::mm(3.0) } };

/// The depth of a fresh engraving below its curves, mm: a line that reads in wood and plastics.
pub const FIRST_DEPTH: f64 = 0.5;

/// The rates of a fresh engraving: 400 mm/min along, 100 down, 18 000 rpm - an engraver of 1 mm in wood.
const ENGRAVER_RATES: OpRates = OpRates { cut: 400.0, plunge: 100.0, spindle: 18_000.0 };

impl EngraveRecord {
    /// A fresh engraving along `curves`: the engraver, clearance 10 and retract 5 over the stock, from the plane of the
    /// curves down by [`FIRST_DEPTH`] in one pass, 400 mm/min along, 100 down, 18 000 rpm.
    #[must_use]
    pub fn of(curves: CurvesTaken) -> EngraveRecord {
        EngraveRecord {
            curves,
            cutter: ENGRAVER,
            heights: OpHeights {
                top: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
                bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(-FIRST_DEPTH) },
                ..OpHeights::DEFAULT
            },
            step_down: Length::mm(FIRST_DEPTH),
            rates: ENGRAVER_RATES,
        }
    }

    /// The values every cut of the engraving takes ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self) -> Result<JobValues, InputRefusal> {
        JobValues::of(crate::operation::CutAsk { cutter: self.cutter, step_down: self.step_down, rates: self.rates })
    }
}
