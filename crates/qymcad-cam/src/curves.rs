//! THE CURVES AN OPERATION RUNS ALONG as they were taken, whatever they were picked on: a face or edges of the copy of
//! a part, or curves, texts and contours of a sketch of the CAD - laid in their plane in the frame of their part, with
//! where they came from. The one job owned here: the shape of that record, the one reading of it as contours and as the
//! regions they bound, and the print that tells a sketch changed since. The curves are the truth of the path; the
//! source names what to take again.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, Curve, LoopsRefusal, TaggedEdge, regions_by_depth};
use qymcad_doc::{AnyId, ContourRec, EntityRec, Id, NameId, SketchPointRec, SketchRec, TextRec};
use qymcad_math::{Bits128, Frame3};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::records::ChainAge;
use crate::{CamRefusal, PartCopyId, TakenFrom};

/// CURVES AS THEY WERE TAKEN: their plane in the frame of the part they lie on, their runs in it, and where they came
/// from. The path reads the runs and nothing else, so a change of the CAD changes no path until they are taken again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "CurvesStored", into = "CurvesStored")]
pub struct CurvesTaken {
    /// The part brought in they lie on: the frame the plane is kept in.
    pub part: PartCopyId,
    /// Their plane, in the frame of the part: carried onto the copy by where the copy stands.
    pub plane: Frame3,
    /// The runs, in the order they were taken.
    pub runs: Vec<CurveRun>,
    /// Where they came from.
    pub from: CurvesFrom,
}

/// Where curves were taken.
#[derive(Clone, Debug, PartialEq)]
pub enum CurvesFrom {
    /// A face or edges of the copy of the part: stale once the part is brought in again.
    Copy(CopyTaken),
    /// Curves, texts or contours of a sketch: they follow the part, and are told changed by their print.
    Sketch(SketchSource),
}

/// The copy curves were taken from and what of it was picked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopyTaken {
    /// The count of the part's bringing in the copy was taken from ([`crate::ImportedPart::imports`]).
    pub imports: u32,
    /// What was picked of it: what a reopened operation puts back in its slot.
    pub picked: CopyPick,
}

/// What was picked of a copy, by the names the copy knows it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopyPick {
    /// A flat face: taken again, it gives the loops it has in the copy held then - a boss new on the floor of a pocket
    /// among them.
    Face(NameId),
    /// Edges, in the order of the curves they are.
    Edges(Vec<NameId>),
    /// The outline of the whole part as the spindle sees it, asked by this wall of it: the round side of a cylinder
    /// laid down has no loop of its own.
    Outline(NameId),
}

/// Curves as a file keeps them: with the copy or with the sketch they came from. Written and read by this one shape.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CurvesStored {
    part: PartCopyId,
    plane: Frame3,
    runs: Vec<CurveRun>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    source: Option<SketchSource>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    copy: Option<CopyTaken>,
}

impl TryFrom<CurvesStored> for CurvesTaken {
    type Error = StoredFault;

    fn try_from(stored: CurvesStored) -> Result<CurvesTaken, StoredFault> {
        let CurvesStored { part, plane, runs, source, copy } = stored;
        let from = match source {
            Some(source) if copy.is_none() => CurvesFrom::Sketch(source),
            None => CurvesFrom::Copy(copy.ok_or(StoredFault::NoSource)?),
            Some(_) => return Err(StoredFault::NoSource),
        };
        Ok(CurvesTaken { part, plane, runs, from })
    }
}

impl From<CurvesTaken> for CurvesStored {
    fn from(curves: CurvesTaken) -> CurvesStored {
        let CurvesTaken { part, plane, runs, from } = curves;
        let mut source = None;
        let mut copy = None;
        match from {
            CurvesFrom::Sketch(sketch) => source = Some(sketch),
            CurvesFrom::Copy(taken) => copy = Some(taken),
        }
        CurvesStored { part, plane, runs, source, copy }
    }
}

/// One run of curves end to end in the plane, open or closed by its ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveRun {
    /// The curves, in running order.
    pub curves: Vec<Curve>,
}

/// The sketch curves were taken from and what of it was picked: what a reopened operation puts back in its slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchSource {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What was picked of it.
    pub picks: Vec<SketchPick>,
    /// The print of the runs as taken ([`runs_print`]): compared with the sketch as it stands after a rebuild.
    pub print: Bits128,
}

/// A thing of a sketch picked for an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SketchPick {
    /// A curve: the run it lies in.
    Curve(Id<EntityRec>),
    /// A text: every loop of its letters.
    Text(Id<TextRec>),
    /// A closed contour, a region clicked: its outer loop, and the loops inside it for what goes round them.
    Contour(Id<ContourRec>),
    /// The sketch, selected by its row: every run of its curves and every text of it; for holes, every lone point and
    /// every circle of it.
    Sketch(Id<SketchRec>),
    /// A point: the place of a hole.
    Point(Id<SketchPointRec>),
}

impl SketchPick {
    /// The pick a record of a sketch is; `None` for a record that is no sketch, nor curve, text, contour or point of
    /// one.
    #[must_use]
    pub fn of(id: AnyId) -> Option<SketchPick> {
        match id {
            AnyId::Entity(curve) => Some(SketchPick::Curve(curve)),
            AnyId::Text(text) => Some(SketchPick::Text(text)),
            AnyId::Contour(contour) => Some(SketchPick::Contour(contour)),
            AnyId::Sketch(sketch) => Some(SketchPick::Sketch(sketch)),
            AnyId::SketchPoint(point) => Some(SketchPick::Point(point)),
            AnyId::Param(_)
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
            SketchPick::Point(point) => AnyId::SketchPoint(point),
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
        if self.runs.is_empty() { Err(CamRefusal::CurvesBroken) } else { contours_of(&self.runs) }
    }

    /// THE RUNS `runs` OF THESE CURVES SORTED BY HOW A CONTOUR TAKES THEM: beside those of a sketch that do not close,
    /// round the rest. Edges of a copy bound a face, so one of them that does not close is no run to cut beside: it
    /// stays among those cut round, and is refused there.
    pub(crate) fn sorted(&self, runs: Vec<Contour<u32>>) -> RunsSorted {
        let beside = |run: &Contour<u32>| self.sketch().is_some() && run.closure() == Closure::Open;
        let (beside, round) = runs.into_iter().partition(beside);
        RunsSorted { beside, round }
    }

    /// Why a contour does not take them, at `age` ([`OperationKind::shape_refused`](crate::OperationKind)), or `None`:
    /// the runs it is cut round weighed, those it runs beside taken as they are.
    pub(crate) fn round_refused(&self, age: ChainAge) -> Option<CamRefusal> {
        let round = match self.contours() {
            Ok(runs) => self.sorted(runs).round,
            Err(refusal) => return Some(refusal),
        };
        match age {
            ChainAge::Current => regions_bound(&round).err(),
            ChainAge::Kept => {
                round.iter().any(|run| run.closure() == Closure::Open).then_some(CamRefusal::ChainNotClosed)
            }
        }
    }

    /// The runs as contours, every one closed: what a contour and a pocket are kept by.
    ///
    /// # Errors
    ///
    /// The refusal of [`CurvesTaken::contours`]; [`CamRefusal::ChainNotClosed`] for a run that is open.
    pub(crate) fn loops(&self) -> Result<Vec<Contour<u32>>, CamRefusal> {
        let loops = self.contours()?;
        if loops.iter().any(|run| run.closure() == Closure::Open) { Err(CamRefusal::ChainNotClosed) } else { Ok(loops) }
    }

    /// THE REGIONS THE CURVES BOUND, by how deep each of their loops stands in the others ([`regions_by_depth`]): what
    /// a pocket clears and what a contour runs round.
    ///
    /// # Errors
    ///
    /// The refusal of [`CurvesTaken::contours`]; [`CamRefusal::ChainNotClosed`] for a run that is open,
    /// [`CamRefusal::LoopsCross`] for two that cross.
    pub fn regions(&self) -> Result<Vec<Region<u32>>, CamRefusal> {
        regions_bound(&self.contours()?)
    }

    /// The copy they were taken from: their part, and the bringing in of it where they lie on its copy.
    #[must_use]
    pub fn taken(&self) -> TakenFrom {
        let imports = match &self.from {
            CurvesFrom::Copy(copy) => Some(copy.imports),
            CurvesFrom::Sketch(_) => None,
        };
        TakenFrom { part: self.part, imports }
    }

    /// THE SAME CURVES AS OF THE BRINGING IN `imports` of their part: where those of an earlier copy stand, told
    /// against the copy held now. Curves of a sketch lie on no copy and stay as they are.
    #[must_use]
    pub fn as_of(&self, imports: u32) -> CurvesTaken {
        let from = match &self.from {
            CurvesFrom::Copy(copy) => CurvesFrom::Copy(CopyTaken { imports, picked: copy.picked.clone() }),
            CurvesFrom::Sketch(source) => CurvesFrom::Sketch(source.clone()),
        };
        CurvesTaken { from, ..self.clone() }
    }

    /// Whether they are the outline of the whole part ([`CopyPick::Outline`]).
    #[must_use]
    pub fn outlines_part(&self) -> bool {
        matches!(&self.from, CurvesFrom::Copy(CopyTaken { picked: CopyPick::Outline(_), .. }))
    }

    /// The sketch they were taken from; `None` for curves of a copy.
    #[must_use]
    pub fn sketch(&self) -> Option<&SketchSource> {
        match &self.from {
            CurvesFrom::Sketch(source) => Some(source),
            CurvesFrom::Copy(_) => None,
        }
    }
}

/// The runs of a contour by how it takes them.
pub(crate) struct RunsSorted {
    /// Those it runs beside, on their left or their right.
    pub(crate) beside: Vec<Contour<u32>>,
    /// Those it runs round, outside or inside what they bound.
    pub(crate) round: Vec<Contour<u32>>,
}

/// The runs `runs` as contours tagged by their place.
///
/// # Errors
///
/// [`CamRefusal::CurvesBroken`] for a run of no curve, a curve not finite or a gap inside a run.
pub(crate) fn contours_of(runs: &[CurveRun]) -> Result<Vec<Contour<u32>>, CamRefusal> {
    let mut contours = Vec::with_capacity(runs.len());
    for (place, run) in runs.iter().enumerate() {
        let tag = u32::try_from(place).map_err(|_| CamRefusal::CurvesBroken)?;
        let edges = run.curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag }).collect();
        contours.push(Contour::new(edges).map_err(|_| CamRefusal::CurvesBroken)?);
    }
    Ok(contours)
}

/// The regions `loops` bound ([`regions_by_depth`]), refused in the words of the CAM.
pub(crate) fn regions_bound(loops: &[Contour<u32>]) -> Result<Vec<Region<u32>>, CamRefusal> {
    regions_by_depth(loops).map_err(|refused| match refused {
        LoopsRefusal::Open => CamRefusal::ChainNotClosed,
        LoopsRefusal::Crossing => CamRefusal::LoopsCross,
    })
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
