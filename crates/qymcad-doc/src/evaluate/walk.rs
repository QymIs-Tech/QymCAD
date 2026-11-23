//! The one walk over the values a record holds, and the lookup of one value by its key.
//!
//! Which [`ValueKey`] names which record field is written once, in the `walks!` macro below, and expanded twice: in
//! [`by_ref`] over `&` records (enumeration, lookup, evaluation) and in [`by_mut`] over `&mut` records (the write
//! doors, the rename of every formula). A field added to a record and forgotten here is forgotten in both directions
//! at once, and the table test over every key catches it; there is no second copy of the mapping to fall out of step.
//!
//! A slot that may hold a value and holds none (a free joint slot, an ellipse size or a polygon turn left to the
//! geometry) is not walked; [`slot`] reports it as [`Slot::Empty`], and the write door fills it.

use crate::records::{ConstraintRec, EntityKind, EntityRec, FigureRec, FigureShape, PatternRec, SketchRec, SlotRec};
use crate::{
    CompPatternValue, ConnectorValue, DatumValue, DimensionValue, DocView, FeatureValue, Id, JointValue, KeyedValue,
    PatternField, PatternNumber, SketchItem, SketchItemValue, SlotRole, Value, ValueKey,
};

/// Where a value of a sketch stands: on a dimension, or on another item of the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SketchSlot {
    /// The value of a dimension.
    Dimension(Id<ConstraintRec>),
    /// A number of another item.
    Item(SketchItem),
}

impl SketchSlot {
    /// The key of this value in the sketch `sketch`.
    pub(crate) fn key(self, sketch: Id<SketchRec>) -> ValueKey {
        match self {
            SketchSlot::Dimension(constraint) => ValueKey::Dimension(DimensionValue { sketch, constraint }),
            SketchSlot::Item(item) => ValueKey::SketchItem(SketchItemValue { sketch, item }),
        }
    }
}

/// The number `field` of the sketch pattern `pattern`, as a sketch item.
fn pattern_item(pattern: Id<PatternRec>, field: PatternField) -> SketchItem {
    SketchItem::Pattern(PatternNumber { pattern, field })
}

/// The walks over every value of every kind of record, written once for `&` and `&mut` records. The first argument is
/// the lifetime the read walk ties its values to (so a lookup can hand a found value out); the second is `mut` for
/// the write walk. Each walk hands every stored value of its record to `f` with the field that names it.
macro_rules! walks {
    ($($lt:lifetime)? ; $($m:tt)?) => {
        /// Every number of a timeline node, with the field that names it.
        pub(crate) fn feature_values $(<$lt>)? (
            kind: & $($lt)? $($m)? FeatureKind,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            match kind {
                FeatureKind::Sketch(_)
                | FeatureKind::Plane(_)
                | FeatureKind::Point(_)
                | FeatureKind::Axis(_)
                | FeatureKind::Sweep(_)
                | FeatureKind::Loft(_)
                | FeatureKind::RemoveFace(_)
                | FeatureKind::FaceCopy(_)
                | FeatureKind::SurfaceReplace(_)
                | FeatureKind::Patch(_)
                | FeatureKind::Trim(_)
                | FeatureKind::Mirror(_)
                | FeatureKind::BodyBoolean(_)
                | FeatureKind::Piece(_)
                | FeatureKind::MirrorPart(_)
                | FeatureKind::Instance(_)
                | FeatureKind::CompPattern(_) => {}
                FeatureKind::Prism(prism) => extent_values(& $($m)? prism.extent, f),
                FeatureKind::Revolve(revolve) => f(FeatureField::Angle, & $($m)? revolve.turn.angle),
                FeatureKind::Primitive(primitive) => primitive_values(& $($m)? primitive.shape, f),
                FeatureKind::Fillet(fillet) => fillet_values(fillet, f),
                FeatureKind::Chamfer(chamfer) => chamfer_values(chamfer, f),
                FeatureKind::Shell(shell) => f(FeatureField::Thickness, & $($m)? shell.thickness),
                FeatureKind::Draft(draft) => f(FeatureField::Angle, & $($m)? draft.angle),
                FeatureKind::Hole(hole) => hole_values(hole, f),
                FeatureKind::Thread(thread) => thread_values(thread, f),
                FeatureKind::Auger(auger) => auger_values(auger, f),
                FeatureKind::PushFace(push) => f(FeatureField::Distance, & $($m)? push.distance),
                FeatureKind::Thicken(thicken) => f(FeatureField::Thickness, & $($m)? thicken.thickness),
                FeatureKind::OffsetSurface(offset) => f(FeatureField::OffsetDistance, & $($m)? offset.offset),
                FeatureKind::Stitch(stitch) => f(FeatureField::StitchTolerance, & $($m)? stitch.tolerance),
                FeatureKind::SplitFace(split) => f(FeatureField::SplitOffset, & $($m)? split.offset),
                FeatureKind::SplitBody(split) => f(FeatureField::SplitOffset, & $($m)? split.offset),
                FeatureKind::LinearArray(array) => linear_array_values(array, f),
                FeatureKind::CircularArray(array) => {
                    f(FeatureField::Count(ArrayDirection::First), & $($m)? array.count);
                    f(FeatureField::Angle, & $($m)? array.angle);
                }
                FeatureKind::Move(moved) => move_values(& $($m)? moved.by, f),
                FeatureKind::Import(import) => f(FeatureField::Scale, & $($m)? import.scale),
                FeatureKind::MeshPiece(piece) => f(FeatureField::Scale, & $($m)? piece.scale),
                FeatureKind::MeshSolid(solid) => f(FeatureField::Simplify, & $($m)? solid.simplify),
                FeatureKind::MeshRecognised(recognised) => {
                    f(FeatureField::RecogniseTolerance, & $($m)? recognised.tolerance);
                    f(FeatureField::SharpAngle, & $($m)? recognised.sharp);
                    f(FeatureField::Simplify, & $($m)? recognised.simplify);
                }
            }
        }

        fn extent_values $(<$lt>)? (
            extent: & $($lt)? $($m)? Extent,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            match extent {
                Extent::Length { value } | Extent::Symmetric { value } => f(FeatureField::Distance, value),
                Extent::TwoSides { first, second } => {
                    f(FeatureField::Distance, first);
                    f(FeatureField::SecondDistance, second);
                }
                Extent::ThroughAll { .. }
                | Extent::ThroughAllBothSides
                | Extent::ToFace { .. }
                | Extent::ToPlane { .. } => {}
            }
        }

        fn primitive_values $(<$lt>)? (
            shape: & $($lt)? $($m)? PrimitiveShape,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            match shape {
                PrimitiveShape::Box { width, depth, height } => {
                    f(FeatureField::Width, width);
                    f(FeatureField::Depth, depth);
                    f(FeatureField::Height, height);
                }
                PrimitiveShape::Cylinder { radius, height } => {
                    f(FeatureField::Radius, radius);
                    f(FeatureField::Height, height);
                }
                PrimitiveShape::Sphere { radius } => f(FeatureField::Radius, radius),
                PrimitiveShape::Cone { radius, top_radius, height } => {
                    f(FeatureField::Radius, radius);
                    f(FeatureField::SecondRadius, top_radius);
                    f(FeatureField::Height, height);
                }
                PrimitiveShape::Torus { radius, tube_radius } => {
                    f(FeatureField::Radius, radius);
                    f(FeatureField::SecondRadius, tube_radius);
                }
                PrimitiveShape::Prism { radius, sides, height } => {
                    f(FeatureField::Radius, radius);
                    f(FeatureField::Sides, sides);
                    f(FeatureField::Height, height);
                }
            }
        }

        fn fillet_values $(<$lt>)? (
            fillet: & $($lt)? $($m)? FilletFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            f(FeatureField::Radius, & $($m)? fillet.radius);
            for (index, vertex) in (0_u32..).zip(& $($m)? fillet.at_vertices) {
                f(FeatureField::VertexRadius(VertexSlot { index }), & $($m)? vertex.radius);
            }
            if let crate::FilletCorner::Setback { distance } = & $($m)? fillet.corner {
                f(FeatureField::Distance, distance);
            }
            if let crate::FilletSection::Conic { rho } = & $($m)? fillet.section {
                f(FeatureField::Rho, rho);
            }
            for (index, own) in (0_u32..).zip(& $($m)? fillet.edge_radii) {
                f(FeatureField::OwnRadius(EdgeSlot { index }), & $($m)? own.radius);
            }
            for (index, point) in (0_u32..).zip(& $($m)? fillet.along) {
                f(FeatureField::PointShare(PointSlot { index }), & $($m)? point.share);
                f(FeatureField::PointRadius(PointSlot { index }), & $($m)? point.radius);
            }
        }

        fn chamfer_values $(<$lt>)? (
            chamfer: & $($lt)? $($m)? ChamferFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            if let crate::ChamferCorner::Blend { setback } = & $($m)? chamfer.corner {
                f(FeatureField::Distance, setback);
            }
            match & $($m)? chamfer.size {
                ChamferSize::Symmetric { distance } => f(FeatureField::ChamferDistance, distance),
                ChamferSize::TwoDistances { first, second } => {
                    f(FeatureField::ChamferDistance, first);
                    f(FeatureField::ChamferSecond, second);
                }
                ChamferSize::DistanceAngle { distance, angle } => {
                    f(FeatureField::ChamferDistance, distance);
                    f(FeatureField::ChamferSecond, angle);
                }
            }
        }

        fn hole_values $(<$lt>)? (
            hole: & $($lt)? $($m)? HoleFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            f(FeatureField::Diameter, & $($m)? hole.diameter);
            f(FeatureField::HoleDepth, & $($m)? hole.depth);
            if let HolePlace::Face { shift, .. } = & $($m)? hole.place {
                f(FeatureField::ShiftU, & $($m)? shift.u);
                f(FeatureField::ShiftV, & $($m)? shift.v);
            }
            match & $($m)? hole.shape {
                HoleShape::Simple => {}
                HoleShape::Counterbore { diameter, depth } | HoleShape::Countersink { diameter, depth } => {
                    f(FeatureField::SecondDiameter, diameter);
                    f(FeatureField::SecondDepth, depth);
                }
            }
        }

        fn thread_values $(<$lt>)? (
            thread: & $($lt)? $($m)? ThreadFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            let size = & $($m)? thread.size;
            f(FeatureField::Nominal, & $($m)? size.nominal);
            if let ThreadPitch::Given(pitch) = & $($m)? size.pitch {
                f(FeatureField::Pitch, pitch);
            }
            f(FeatureField::Fit, & $($m)? size.fit);
            given_values(& $($m)? size.crest_radius, FeatureField::CrestRadius, f);
            given_values(& $($m)? size.root_radius, FeatureField::RootRadius, f);
            f(FeatureField::ProfileAngle, & $($m)? size.profile_angle);
            given_values(& $($m)? size.depth, FeatureField::ThreadDepth, f);
            f(FeatureField::Starts, & $($m)? size.starts);
            helix_values(& $($m)? thread.run, f);
        }

        fn given_values $(<$lt>)? (
            standard: & $($lt)? $($m)? ByStandard,
            field: FeatureField,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            if let ByStandard::Given(value) = standard {
                f(field, value);
            }
        }

        fn auger_values $(<$lt>)? (
            auger: & $($lt)? $($m)? AugerFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            let size = & $($m)? auger.size;
            f(FeatureField::Pitch, & $($m)? size.pitch);
            f(FeatureField::OuterDiameter, & $($m)? size.outer_diameter);
            f(FeatureField::FlightThickness, & $($m)? size.flight_thickness);
            f(FeatureField::EdgeRadius, & $($m)? size.edge_radius);
            f(FeatureField::Starts, & $($m)? size.starts);
            helix_values(& $($m)? auger.run, f);
        }

        fn helix_values $(<$lt>)? (
            run: & $($lt)? $($m)? HelixRun,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            f(FeatureField::Length, & $($m)? run.length);
            f(FeatureField::LeadIn, & $($m)? run.lead_in);
            f(FeatureField::LeadOut, & $($m)? run.lead_out);
        }

        fn linear_array_values $(<$lt>)? (
            array: & $($lt)? $($m)? LinearArrayFeature,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            array_row_values(ArrayDirection::First, & $($m)? array.first, f);
            array_row_values(ArrayDirection::Second, & $($m)? array.second, f);
            array_row_values(ArrayDirection::Third, & $($m)? array.third, f);
        }

        fn array_row_values $(<$lt>)? (
            direction: ArrayDirection,
            row: & $($lt)? $($m)? ArrayRow,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            f(FeatureField::Count(direction), & $($m)? row.count);
            match & $($m)? row.step {
                RowStep::Vector(step) => xyz_values(step, &mut |axis, value| {
                    f(FeatureField::Step(ArrayStep { direction, axis }), value);
                }),
                RowStep::AlongEdge(along) => f(FeatureField::StepAlong(direction), & $($m)? along.length),
            }
        }

        fn move_values $(<$lt>)? (
            by: & $($lt)? $($m)? MoveBy,
            f: &mut dyn FnMut(FeatureField, & $($lt)? $($m)? Value),
        ) {
            xyz_values(& $($m)? by.shift, &mut |axis, value| f(FeatureField::Move(axis), value));
            xyz_values(& $($m)? by.turn, &mut |axis, value| f(FeatureField::Turn(axis), value));
        }

        fn xyz_values $(<$lt>)? (
            values: & $($lt)? $($m)? XyzValues,
            f: &mut dyn FnMut(Axis3, & $($lt)? $($m)? Value),
        ) {
            f(Axis3::X, & $($m)? values.x);
            f(Axis3::Y, & $($m)? values.y);
            f(Axis3::Z, & $($m)? values.z);
        }

        /// Every number of a datum plane.
        pub(crate) fn plane_values $(<$lt>)? (
            plane: & $($lt)? $($m)? PlaneRec,
            f: &mut dyn FnMut(DatumNumber, & $($lt)? $($m)? Value),
        ) {
            f(DatumNumber::Turn, & $($m)? plane.turn);
            match & $($m)? plane.def {
                PlaneDef::Manual { .. } => {}
                PlaneDef::Offset(offset) => {
                    f(DatumNumber::Offset, & $($m)? offset.offset);
                    f(DatumNumber::TiltX, & $($m)? offset.tilt.about_x);
                    f(DatumNumber::TiltY, & $($m)? offset.tilt.about_y);
                }
            }
        }

        /// Every number of a datum point.
        pub(crate) fn point_values $(<$lt>)? (
            point: & $($lt)? $($m)? PointRec,
            f: &mut dyn FnMut(DatumNumber, & $($lt)? $($m)? Value),
        ) {
            match & $($m)? point.def {
                PointDef::Manual { at } => xyz_values(at, &mut |axis, value| f(DatumNumber::At(axis), value)),
                PointDef::AtVertex { .. } => {}
            }
        }

        /// Every number of a datum axis.
        pub(crate) fn axis_values $(<$lt>)? (
            axis: & $($lt)? $($m)? AxisRec,
            f: &mut dyn FnMut(DatumNumber, & $($lt)? $($m)? Value),
        ) {
            match & $($m)? axis.def {
                AxisDef::Manual { origin, direction } => {
                    xyz_values(origin, &mut |along, value| f(DatumNumber::At(along), value));
                    xyz_values(direction, &mut |along, value| f(DatumNumber::Direction(along), value));
                }
                AxisDef::TwoPoints { .. }
                | AxisDef::FromEdge { .. }
                | AxisDef::FromFace { .. }
                | AxisDef::GoneBody { .. } => {}
            }
        }

        /// Every number of a mate connector.
        pub(crate) fn connector_values $(<$lt>)? (
            connector: & $($lt)? $($m)? ConnectorRec,
            f: &mut dyn FnMut(ConnectorField, & $($lt)? $($m)? Value),
        ) {
            f(ConnectorField::Turn, & $($m)? connector.turn);
            xyz_values(& $($m)? connector.offset, &mut |axis, value| f(ConnectorField::Offset(axis), value));
        }

        /// Every drive and limit a joint holds, with its slot and role.
        pub(crate) fn joint_values $(<$lt>)? (
            joint: & $($lt)? $($m)? JointRec,
            f: &mut dyn FnMut(JointSlot, SlotRole, & $($lt)? $($m)? Value),
        ) {
            slot_values(JointSlot::First, & $($m)? joint.slots.first, f);
            slot_values(JointSlot::Second, & $($m)? joint.slots.second, f);
            slot_values(JointSlot::Third, & $($m)? joint.slots.third, f);
        }

        fn slot_values $(<$lt>)? (
            slot: JointSlot,
            held: & $($lt)? $($m)? SlotRec,
            f: &mut dyn FnMut(JointSlot, SlotRole, & $($lt)? $($m)? Value),
        ) {
            if let Some(value) = & $($m)? held.drive {
                f(slot, SlotRole::Drive, value);
            }
            if let Some(value) = & $($m)? held.limits.min {
                f(slot, SlotRole::LimitMin, value);
            }
            if let Some(value) = & $($m)? held.limits.max {
                f(slot, SlotRole::LimitMax, value);
            }
        }

        /// Every number of a pattern of components.
        pub(crate) fn comp_pattern_values $(<$lt>)? (
            pattern: & $($lt)? $($m)? CompPatternRec,
            f: &mut dyn FnMut(CompPatternField, & $($lt)? $($m)? Value),
        ) {
            match & $($m)? pattern.layout {
                CompPatternLayout::Linear(rows) => {
                    comp_row_values(ArrayDirection::First, & $($m)? rows.first, f);
                    comp_row_values(ArrayDirection::Second, & $($m)? rows.second, f);
                    comp_row_values(ArrayDirection::Third, & $($m)? rows.third, f);
                }
                CompPatternLayout::Circular { angle, count, .. } => {
                    f(CompPatternField::Count(ArrayDirection::First), count);
                    f(CompPatternField::Angle, angle);
                }
            }
        }

        fn comp_row_values $(<$lt>)? (
            direction: ArrayDirection,
            row: & $($lt)? $($m)? CompRow,
            f: &mut dyn FnMut(CompPatternField, & $($lt)? $($m)? Value),
        ) {
            f(CompPatternField::Count(direction), & $($m)? row.count);
            f(CompPatternField::Step(direction), & $($m)? row.step);
        }

        /// Every value of a sketch: its dimensions, then the numbers of its figures, patterns, texts and ellipses.
        pub(crate) fn sketch_values $(<$lt>)? (
            sketch: & $($lt)? $($m)? SketchRec,
            f: &mut dyn FnMut(SketchSlot, & $($lt)? $($m)? Value),
        ) {
            for constraint in each(& $($m)? sketch.constraints) {
                let id = constraint.id;
                if let Some(dimension) = & $($m)? constraint.dimension {
                    f(SketchSlot::Dimension(id), & $($m)? dimension.value);
                }
            }
            for item in each(& $($m)? sketch.figures) {
                figure_values(item, &mut |at, value| f(SketchSlot::Item(at), value));
            }
            for item in each(& $($m)? sketch.patterns) {
                pattern_values(item, &mut |at, value| f(SketchSlot::Item(at), value));
            }
            for item in each(& $($m)? sketch.texts) {
                text_values(item, &mut |at, value| f(SketchSlot::Item(at), value));
            }
            for item in each(& $($m)? sketch.entities) {
                entity_values(item, &mut |at, value| f(SketchSlot::Item(at), value));
            }
        }

        /// The numbers of a figure: the sides and the turn of a polygon.
        pub(crate) fn figure_values $(<$lt>)? (
            figure: & $($lt)? $($m)? FigureRec,
            f: &mut dyn FnMut(SketchItem, & $($lt)? $($m)? Value),
        ) {
            let id = figure.id;
            match & $($m)? figure.shape {
                FigureShape::Polygon(frame) => {
                    f(SketchItem::PolygonSides(id), & $($m)? frame.sides);
                    if let Some(turn) = & $($m)? frame.turn {
                        f(SketchItem::PolygonTurn(id), turn);
                    }
                }
                FigureShape::Rectangle(_) | FigureShape::Slot => {}
            }
        }

        /// The numbers of a sketch pattern: counts, steps and the angle.
        pub(crate) fn pattern_values $(<$lt>)? (
            pattern: & $($lt)? $($m)? PatternRec,
            f: &mut dyn FnMut(SketchItem, & $($lt)? $($m)? Value),
        ) {
            let id = pattern.id;
            match & $($m)? pattern.kind {
                PatternKind::Linear(linear) => {
                    f(pattern_item(id, PatternField::Count), & $($m)? linear.first.count);
                    f(pattern_item(id, PatternField::Step(Axis2::X)), & $($m)? linear.first.step.x);
                    f(pattern_item(id, PatternField::Step(Axis2::Y)), & $($m)? linear.first.step.y);
                    if let Some(second) = & $($m)? linear.second {
                        f(pattern_item(id, PatternField::SecondCount), & $($m)? second.count);
                        f(pattern_item(id, PatternField::SecondStep(Axis2::X)), & $($m)? second.step.x);
                        f(pattern_item(id, PatternField::SecondStep(Axis2::Y)), & $($m)? second.step.y);
                    }
                }
                PatternKind::Circular(circular) => {
                    f(pattern_item(id, PatternField::Count), & $($m)? circular.count);
                    f(pattern_item(id, PatternField::TotalAngle), & $($m)? circular.total_angle);
                }
                PatternKind::Mirror(_) => {}
            }
        }

        /// The height of a text.
        pub(crate) fn text_values $(<$lt>)? (
            text: & $($lt)? $($m)? TextRec,
            f: &mut dyn FnMut(SketchItem, & $($lt)? $($m)? Value),
        ) {
            f(SketchItem::TextHeight(text.id), & $($m)? text.height);
        }

        /// The typed width, height and turn of an ellipse.
        pub(crate) fn entity_values $(<$lt>)? (
            entity: & $($lt)? $($m)? EntityRec,
            f: &mut dyn FnMut(SketchItem, & $($lt)? $($m)? Value),
        ) {
            let id = entity.id;
            match & $($m)? entity.kind {
                EntityKind::Ellipse { values, .. } => {
                    if let Some(width) = & $($m)? values.width {
                        f(SketchItem::EllipseWidth(id), width);
                    }
                    if let Some(height) = & $($m)? values.height {
                        f(SketchItem::EllipseHeight(id), height);
                    }
                    if let Some(turn) = & $($m)? values.turn {
                        f(SketchItem::EllipseTurn(id), turn);
                    }
                }
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {}
            }
        }
    };
}

/// The walks over `&` records: what enumeration and lookup read.
pub(crate) mod by_ref {
    use super::{SketchSlot, pattern_item};
    use crate::records::{
        ArrayRow, AugerFeature, AxisDef, AxisRec, ByStandard, ChamferFeature, ChamferSize, CompPatternLayout,
        CompPatternRec, CompRow, ConnectorRec, EntityKind, EntityRec, Extent, FeatureKind, FigureRec, FigureShape,
        FilletFeature, HelixRun, HoleFeature, HolePlace, HoleShape, JointRec, LinearArrayFeature, MoveBy, PatternKind,
        PatternRec, PlaneDef, PlaneRec, PointDef, PointRec, PrimitiveShape, RowStep, SketchRec, SlotRec, TextRec,
        ThreadFeature, ThreadPitch, XyzValues,
    };
    use crate::{
        ArrayDirection, ArrayStep, Axis2, Axis3, CompPatternField, ConnectorField, DatumNumber, EdgeSlot, FeatureField,
        JointSlot, PatternField, PointSlot, SketchItem, SlotRole, Store, Value, VertexSlot,
    };

    /// The records of a store, to read.
    fn each<T>(store: &Store<T>) -> impl Iterator<Item = &T> {
        store.iter()
    }

    walks!('r ;);
}

/// The walks over `&mut` records: what the write doors and the rename of every formula change.
pub(crate) mod by_mut {
    use super::{SketchSlot, pattern_item};
    use crate::records::{
        ArrayRow, AugerFeature, AxisDef, AxisRec, ByStandard, ChamferFeature, ChamferSize, CompPatternLayout,
        CompPatternRec, CompRow, ConnectorRec, EntityKind, EntityRec, Extent, FeatureKind, FigureRec, FigureShape,
        FilletFeature, HelixRun, HoleFeature, HolePlace, HoleShape, JointRec, LinearArrayFeature, MoveBy, PatternKind,
        PatternRec, PlaneDef, PlaneRec, PointDef, PointRec, PrimitiveShape, RowStep, SketchRec, SlotRec, TextRec,
        ThreadFeature, ThreadPitch, XyzValues,
    };
    use crate::{
        ArrayDirection, ArrayStep, Axis2, Axis3, CompPatternField, ConnectorField, DatumNumber, EdgeSlot, FeatureField,
        JointSlot, PatternField, PointSlot, SketchItem, SlotRole, Store, Value, VertexSlot,
    };

    /// The records of a store, to change. Only the stores of a record being changed are copied out of the revision
    /// they are shared with.
    fn each<T: Clone>(store: &mut Store<T>) -> impl Iterator<Item = &mut T> {
        store.map_mut().values_mut()
    }

    walks!(; mut);
}

/// What the document holds under a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slot<'v> {
    /// A stored value.
    Held(&'v Value),
    /// A place that may hold a value and holds none: a free joint slot, an ellipse size or a polygon turn left to the
    /// geometry. A write fills it.
    Empty,
    /// Nothing: the record is gone, or the field does not exist in its present kind.
    Absent,
}

/// Every place of `sketch` that reads the geometry where it stands empty, held or not: the turn of each polygon, the
/// width, the height and the turn of each ellipse ([`crate::reads_geometry`]).
pub(crate) fn geometry_places(sketch: &SketchRec) -> Vec<SketchItem> {
    let mut places = Vec::new();
    for figure in sketch.figures.iter() {
        if let FigureShape::Polygon(_) = figure.shape {
            places.push(SketchItem::PolygonTurn(figure.id));
        }
    }
    for entity in sketch.entities.iter() {
        if let EntityKind::Ellipse { .. } = entity.kind {
            places.extend([
                SketchItem::EllipseWidth(entity.id),
                SketchItem::EllipseHeight(entity.id),
                SketchItem::EllipseTurn(entity.id),
            ]);
        }
    }
    places
}

/// Every value stored in the document, with its key.
pub(crate) fn every<'v>(view: &'v DocView<'_>) -> Vec<KeyedValue<'v>> {
    let mut out = Vec::new();
    for param in view.params().iter() {
        out.push(KeyedValue { key: ValueKey::Param(param.id), value: &param.value });
    }
    for sketch in view.sketches().iter() {
        let id = sketch.id;
        by_ref::sketch_values(sketch, &mut |slot, value| out.push(KeyedValue { key: slot.key(id), value }));
    }
    for node in view.timeline().nodes().iter() {
        let id = node.id;
        by_ref::feature_values(&node.kind, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::Feature(FeatureValue { node: id, field }), value });
        });
    }
    for plane in view.planes().iter() {
        let datum = plane.id;
        by_ref::plane_values(plane, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Plane(datum).key(field), value });
        });
    }
    for point in view.points().iter() {
        let datum = point.id;
        by_ref::point_values(point, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Point(datum).key(field), value });
        });
    }
    for axis in view.axes().iter() {
        let datum = axis.id;
        by_ref::axis_values(axis, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Axis(datum).key(field), value });
        });
    }
    for joint in view.joints().iter() {
        let id = joint.id;
        by_ref::joint_values(joint, &mut |slot, role, value| {
            out.push(KeyedValue { key: ValueKey::Joint(JointValue { joint: id, slot, role }), value });
        });
    }
    for connector in view.connectors().iter() {
        let id = connector.id;
        by_ref::connector_values(connector, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::Connector(ConnectorValue { connector: id, field }), value });
        });
    }
    for relation in view.relations().iter() {
        out.push(KeyedValue { key: ValueKey::Relation(relation.id), value: &relation.ratio });
    }
    for pattern in view.comp_patterns().iter() {
        let id = pattern.id;
        by_ref::comp_pattern_values(pattern, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::CompPattern(CompPatternValue { pattern: id, field }), value });
        });
    }
    out
}

/// What the document holds under `key`.
pub(crate) fn slot<'v>(view: &'v DocView<'_>, key: &ValueKey) -> Slot<'v> {
    match key {
        ValueKey::Param(id) => held(view.params().get(*id).map(|param| &param.value)),
        ValueKey::Dimension(at) => held(
            view.sketches()
                .get(at.sketch)
                .and_then(|sketch| sketch.constraints.get(at.constraint))
                .and_then(|constraint| constraint.dimension.as_ref())
                .map(|dimension| &dimension.value),
        ),
        ValueKey::Feature(at) => {
            view.node(at.node).map_or(Slot::Absent, |node| pick(at.field, |f| by_ref::feature_values(&node.kind, f)))
        }
        ValueKey::Datum(DatumValue::Plane { datum, field }) => {
            view.planes().get(*datum).map_or(Slot::Absent, |plane| pick(*field, |f| by_ref::plane_values(plane, f)))
        }
        ValueKey::Datum(DatumValue::Point { datum, field }) => {
            view.points().get(*datum).map_or(Slot::Absent, |point| pick(*field, |f| by_ref::point_values(point, f)))
        }
        ValueKey::Datum(DatumValue::Axis { datum, field }) => {
            view.axes().get(*datum).map_or(Slot::Absent, |axis| pick(*field, |f| by_ref::axis_values(axis, f)))
        }
        ValueKey::Joint(at) => view
            .joints()
            .get(at.joint)
            .map_or(Slot::Absent, |joint| optional(role_ref(joint.slots.get(at.slot), at.role))),
        ValueKey::Connector(at) => view
            .connectors()
            .get(at.connector)
            .map_or(Slot::Absent, |connector| pick(at.field, |f| by_ref::connector_values(connector, f))),
        ValueKey::Relation(id) => held(view.relations().get(*id).map(|relation| &relation.ratio)),
        ValueKey::SketchItem(at) => {
            view.sketches().get(at.sketch).map_or(Slot::Absent, |sketch| sketch_item(sketch, at.item))
        }
        ValueKey::CompPattern(at) => view
            .comp_patterns()
            .get(at.pattern)
            .map_or(Slot::Absent, |pattern| pick(at.field, |f| by_ref::comp_pattern_values(pattern, f))),
    }
}

/// What a sketch holds under one of its item keys.
fn sketch_item(sketch: &SketchRec, item: SketchItem) -> Slot<'_> {
    match item {
        SketchItem::Pattern(number) => sketch
            .patterns
            .get(number.pattern)
            .map_or(Slot::Absent, |pattern| pick(item, |f| by_ref::pattern_values(pattern, f))),
        SketchItem::TextHeight(text) => held(sketch.texts.get(text).map(|rec| &rec.height)),
        SketchItem::PolygonSides(figure) => {
            sketch.figures.get(figure).map_or(Slot::Absent, |rec| pick(item, |f| by_ref::figure_values(rec, f)))
        }
        SketchItem::PolygonTurn(figure) => sketch.figures.get(figure).map_or(Slot::Absent, polygon_turn),
        SketchItem::EllipseWidth(entity) | SketchItem::EllipseHeight(entity) | SketchItem::EllipseTurn(entity) => {
            sketch.entities.get(entity).map_or(Slot::Absent, |rec| ellipse_slot(rec, item))
        }
    }
}

/// The turn of a polygon: held, left to the geometry, or absent when the figure is not a polygon.
fn polygon_turn(figure: &FigureRec) -> Slot<'_> {
    match &figure.shape {
        FigureShape::Polygon(frame) => optional(frame.turn.as_ref()),
        FigureShape::Rectangle(_) | FigureShape::Slot => Slot::Absent,
    }
}

/// A typed size or turn of an ellipse: held, left to the geometry, or absent when the entity is not an ellipse.
fn ellipse_slot(entity: &EntityRec, item: SketchItem) -> Slot<'_> {
    match &entity.kind {
        EntityKind::Ellipse { values, .. } => match item {
            SketchItem::EllipseWidth(_) => optional(values.width.as_ref()),
            SketchItem::EllipseHeight(_) => optional(values.height.as_ref()),
            SketchItem::EllipseTurn(_) => optional(values.turn.as_ref()),
            SketchItem::Pattern(_)
            | SketchItem::TextHeight(_)
            | SketchItem::PolygonSides(_)
            | SketchItem::PolygonTurn(_) => Slot::Absent,
        },
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
            Slot::Absent
        }
    }
}

/// The drive or a limit of a joint slot, to read.
fn role_ref(slot: &SlotRec, role: SlotRole) -> Option<&Value> {
    match role {
        SlotRole::Drive => slot.drive.as_ref(),
        SlotRole::LimitMin => slot.limits.min.as_ref(),
        SlotRole::LimitMax => slot.limits.max.as_ref(),
    }
}

/// The drive or a limit of a joint slot, to fill or change.
pub(crate) fn role_mut(slot: &mut SlotRec, role: SlotRole) -> &mut Option<Value> {
    match role {
        SlotRole::Drive => &mut slot.drive,
        SlotRole::LimitMin => &mut slot.limits.min,
        SlotRole::LimitMax => &mut slot.limits.max,
    }
}

/// The turn of a polygon, to fill or change; none when the figure is not a polygon.
pub(crate) fn polygon_turn_mut(figure: &mut FigureRec) -> Option<&mut Option<Value>> {
    match &mut figure.shape {
        FigureShape::Polygon(frame) => Some(&mut frame.turn),
        FigureShape::Rectangle(_) | FigureShape::Slot => None,
    }
}

/// A typed size or turn of an ellipse, to fill or change; none when the entity is not an ellipse or the item is not
/// an ellipse number.
pub(crate) fn ellipse_mut(entity: &mut EntityRec, item: SketchItem) -> Option<&mut Option<Value>> {
    match &mut entity.kind {
        EntityKind::Ellipse { values, .. } => match item {
            SketchItem::EllipseWidth(_) => Some(&mut values.width),
            SketchItem::EllipseHeight(_) => Some(&mut values.height),
            SketchItem::EllipseTurn(_) => Some(&mut values.turn),
            SketchItem::Pattern(_)
            | SketchItem::TextHeight(_)
            | SketchItem::PolygonSides(_)
            | SketchItem::PolygonTurn(_) => None,
        },
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => None,
    }
}

/// A value that must be there.
fn held(value: Option<&Value>) -> Slot<'_> {
    value.map_or(Slot::Absent, Slot::Held)
}

/// A value of a place that exists and may be left empty.
fn optional(value: Option<&Value>) -> Slot<'_> {
    value.map_or(Slot::Empty, Slot::Held)
}

/// The value a walk hands out under `wanted`, if it hands one out.
fn pick<'v, F: PartialEq + Copy>(wanted: F, walk: impl FnOnce(&mut dyn FnMut(F, &'v Value))) -> Slot<'v> {
    let mut found = Slot::Absent;
    walk(&mut |field, value| {
        if field == wanted {
            found = Slot::Held(value);
        }
    });
    found
}
