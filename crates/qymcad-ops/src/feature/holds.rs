//! Which numbers a kind of node holds under any of its choices: the schema of a kind, without a node. The one job
//! owned here: tell "the kind lacks the field" from "its choices decide the field's spec", which
//! [`crate::kind_field_spec`] alone answers alike with `None`, so a tool declaring a field the kind never holds is
//! refused when its workbench registers.
//!
//! Each row is the union of the numbers the kind's behaviour file lists (`FeatureBehaviour::numbers`)
//! over every choice: a prism lists its second distance only when it goes two ways, a hole its recess only when it
//! has one, a primitive its second radius only as a cone or a torus.

use qymcad_doc::{ArrayDirection, FeatureCode, FeatureField};

/// Whether a node of the kind `code` holds the number `field` under some choice of its own.
pub(crate) fn kind_holds(code: FeatureCode, field: FeatureField) -> bool {
    use FeatureField as F;
    match code {
        FeatureCode::Prism => matches!(field, F::Distance | F::SecondDistance),
        FeatureCode::Revolve | FeatureCode::Draft => field == F::Angle,
        FeatureCode::Primitive => {
            matches!(field, F::Width | F::Depth | F::Height | F::Radius | F::SecondRadius | F::Sides)
        }
        FeatureCode::Fillet => {
            matches!(
                field,
                F::Radius
                    | F::FilletSecond
                    | F::ChordTilt
                    | F::VertexRadius(_)
                    | F::OwnRadius(_)
                    | F::PointShare(_)
                    | F::PointRadius(_)
                    | F::Distance
                    | F::Rho
                    | F::TangencyWeight
                    | F::PartStart
                    | F::PartEnd
                    | F::OwnPartStart(_)
                    | F::OwnPartEnd(_)
            )
        }
        FeatureCode::Chamfer => matches!(
            field,
            F::ChamferDistance
                | F::ChamferSecond
                | F::Distance
                | F::OwnChamferDistance(_)
                | F::OwnChamferSecond(_)
                | F::PartStart
                | F::PartEnd
                | F::OwnPartStart(_)
                | F::OwnPartEnd(_)
        ),
        FeatureCode::Shell | FeatureCode::Thicken => field == F::Thickness,
        FeatureCode::Hole => {
            matches!(field, F::Diameter | F::HoleDepth | F::ShiftU | F::ShiftV | F::SecondDiameter | F::SecondDepth)
        }
        FeatureCode::Thread => {
            helix_run(field)
                || matches!(
                    field,
                    F::Nominal
                        | F::Pitch
                        | F::Fit
                        | F::CrestRadius
                        | F::RootRadius
                        | F::ProfileAngle
                        | F::ThreadDepth
                        | F::Starts
                )
        }
        FeatureCode::Auger => {
            helix_run(field)
                || matches!(field, F::Pitch | F::OuterDiameter | F::FlightThickness | F::EdgeRadius | F::Starts)
        }
        FeatureCode::PushFace => field == F::Distance,
        FeatureCode::LinearArray => matches!(field, F::Count(_) | F::Step(_) | F::StepAlong(_)),
        FeatureCode::CircularArray => matches!(field, F::Count(ArrayDirection::First) | F::Angle),
        FeatureCode::Move => matches!(field, F::Move(_) | F::Turn(_)),
        FeatureCode::Import | FeatureCode::MeshPiece => field == F::Scale,
        FeatureCode::MeshSolid => field == F::Simplify,
        FeatureCode::MeshRecognised => matches!(field, F::RecogniseTolerance | F::SharpAngle | F::Simplify),
        FeatureCode::OffsetSurface => field == F::OffsetDistance,
        FeatureCode::Stitch => field == F::StitchTolerance,
        FeatureCode::SplitFace | FeatureCode::SplitBody => field == F::SplitOffset,
        FeatureCode::Sketch
        | FeatureCode::Plane
        | FeatureCode::Point
        | FeatureCode::Axis
        | FeatureCode::CompPattern
        | FeatureCode::Sweep
        | FeatureCode::Loft
        | FeatureCode::RemoveFace
        | FeatureCode::FaceCopy
        | FeatureCode::SurfaceReplace
        | FeatureCode::Patch
        | FeatureCode::Trim
        | FeatureCode::Mirror
        | FeatureCode::BodyBoolean
        | FeatureCode::Piece
        | FeatureCode::MirrorPart
        | FeatureCode::Instance => false,
    }
}

/// Whether `field` is a number of the run of a helix: its length and the two ends it eases in and out over.
fn helix_run(field: FeatureField) -> bool {
    matches!(field, FeatureField::Length | FeatureField::LeadIn | FeatureField::LeadOut)
}
