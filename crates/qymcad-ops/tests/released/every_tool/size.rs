//! The size of a sketch a tool is held to beside the settle measured.

use qymcad_doc::{LaidCurves, SketchRec};
use qymcad_math::{tol, work::WorkDone, work::WorkKind};

/// THE SIZE OF A SKETCH, what one settle of the whole of it does from nothing: the work of finding the regions of all
/// its curves ([`qymcad_curve2::arrange::regions`], the curves cut and their boxes tried), and its points posed to the
/// solve. A settle the sketch remembers does less (the regions of its groups kept, the answers of its parts), so a tool
/// laying a few curves of its own, or laying the groups afresh once, is held to the sketch as well as to the settle
/// measured beside it.
pub(super) struct Size {
    regions: WorkDone,
    points: u64,
}

impl Size {
    pub(super) fn of_sketch(sketch: &SketchRec) -> Size {
        let curves = sketch.geometry_curves(LaidCurves::Nothing);
        let regions = qymcad_math::work::counted(|| qymcad_curve2::arrange::regions(&curves, tol::SKETCH_WELD)).work;
        Size { regions, points: u64::try_from(sketch.points.len()).unwrap_or(u64::MAX) }
    }

    /// What one settle of the whole sketch does of `work` at the least.
    pub(super) fn of(&self, work: WorkKind) -> u64 {
        match work {
            WorkKind::CurveArranged | WorkKind::PairTried => self.regions.of(work),
            WorkKind::PointPosed => self.points,
            WorkKind::PartWorked
            | WorkKind::RecordWalked
            | WorkKind::RunMade
            | WorkKind::StepTried
            | WorkKind::EntryLaid
            | WorkKind::EntryEliminated
            | WorkKind::DenseEntry
            | WorkKind::LaneSpread
            | WorkKind::BlendBuilt
            | WorkKind::BodyCopied
            | WorkKind::ShapeSaved
            | WorkKind::ShapeDrawn
            | WorkKind::Derived
            | WorkKind::LegsWeighed
            | WorkKind::CellSwept
            | WorkKind::CellRead
            | WorkKind::BoxAsked
            | WorkKind::EdgeMeasured
            | WorkKind::EdgeCrossed
            | WorkKind::TriangleTouched
            | WorkKind::SquareOpened
            | WorkKind::CornerTried
            | WorkKind::LengthMeasured
            | WorkKind::AreaMeasured
            | WorkKind::PlaceTried
            | WorkKind::CurveTold
            | WorkKind::CurveRead
            | WorkKind::CurveDrawn
            | WorkKind::PointProjected
            | WorkKind::CurveBounded
            | WorkKind::CurveLaid
            | WorkKind::StartSettled
            | WorkKind::SectionRead
            | WorkKind::LibraryRead
            | WorkKind::KitRead
            | WorkKind::BlendPairMet
            | WorkKind::BlendCurveWalked
            | WorkKind::BlendFaceRead
            | WorkKind::FaceColoursLaid
            | WorkKind::PoseComposed
            | WorkKind::RowRead
            | WorkKind::VertexPlaced
            | WorkKind::MarkLaid
            | WorkKind::ByteDigested
            | WorkKind::BodySought
            | WorkKind::RegionSought
            | WorkKind::RequestChecked
            | WorkKind::TrianglePrepared
            | WorkKind::TrianglePlaced
            | WorkKind::VertexWritten
            | WorkKind::RecordAudited
            | WorkKind::FaceMeshed
            | WorkKind::TriangleSought
            | WorkKind::TextTraced
            | WorkKind::EdgeBanded
            | WorkKind::PathComputed
            | WorkKind::StretchWalked
            | WorkKind::TriangleBoxed
            | WorkKind::PointCarried
            | WorkKind::PathKeyed
            | WorkKind::PlanRowWalked
            | WorkKind::SheetMeasured
            | WorkKind::EdgeSought
            | WorkKind::CurveSearched
            | WorkKind::NodeSetOut
            | WorkKind::FaceIntegrated => 0,
        }
    }
}

/// The kinds of work that go over the whole sketch: a tool settling it for every element it lays does them as many
/// times; the steps of a solve go over the parts it solves, and a tool solving its own is no fault.
pub(super) const WHOLE: [WorkKind; 4] =
    [WorkKind::PointPosed, WorkKind::CurveArranged, WorkKind::PairTried, WorkKind::RecordWalked];

/// How many settles of the whole sketch a tool may do.
pub(super) const SETTLES: u64 = 5;
