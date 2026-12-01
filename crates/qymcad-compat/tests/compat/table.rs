//! A table over every kind of record schema 2 wrote: one document of schema 2 holding one record of every kind (and
//! the records that stand on something gone), brought up through the one door; every row finds the record it became
//! and checks what it holds. The document brought up is read sound, and what was left out is said, kind by kind.

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, U64Deserializer};

use qymcad_compat::{LeftOut, LeftWhat, SCHEMA, Upgraded, upgrade};
use qymcad_doc::{
    Axis2, AxisDef, BodyRef, BodySlot, Cardinality, CompPatternAxis, CompPatternLayout, ComponentKind, ConnectorAnchor,
    ConnectorFacing, ConnectorLife, ConstraintKind, ConstraintRec, ContourClosure, DatumNumber, DatumValue,
    DimensionValue, DistanceAxis, DocumentFile, EntityKind, EntityUse, Extent, FeatureField, FeatureKind, FeaturePlane,
    FeatureValue, FigureShape, Grounding, HolePlace, HoleShape, Id, JointHold, JointKind, JointSide, JointSlot,
    JointValue, LabelAlong, LabelStand, MateKind, Name, Node, OffsetBase, PlaneDef, PointDef, ProjectionSource,
    RevolveAxis, RollbackBar, RowStep, SketchPlane, SketchRec, SlotRole, ThickenJoin, ThreadPitch, TopoQuery, Turning,
    Value, ValueInput, ValueKey, Visibility, Way, from_file,
};
use qymcad_kernel_port::{EdgeName, EndFaces, EntityKey, FaceName, FacePair, FaceRole, NameId, NameSource, NodeKey};
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};

/// The document of schema 2 holding one record of every kind.
pub(crate) const EVERY_KIND: &str = include_str!("../fixtures/every_kind.ron");

/// The id of kind `T` with the number `raw`, as a file reads it back.
pub(crate) fn id<T>(raw: u64) -> Id<T> {
    let reader: U64Deserializer<ValueError> = raw.into_deserializer();
    Id::<T>::deserialize(reader).expect("an id")
}

/// The body made by node `node` in slot `slot`.
fn body(node: u64, slot: u32) -> BodyRef {
    BodyRef { node: id(node), slot: BodySlot { index: slot } }
}

/// The number a value holds as a plain number.
fn number(value: &Value) -> Option<f64> {
    value.input().plain_number()
}

/// The text of a value held as a formula.
pub(crate) fn formula(value: &Value) -> Option<&str> {
    match value.input() {
        ValueInput::Formula(f) if f.as_literal().is_none() => Some(f.text()),
        ValueInput::Formula(_) | ValueInput::Literal(_) => None,
    }
}

/// Whether `value` is the plain number `n`.
fn is(value: &Value, n: f64) -> bool {
    number(value).is_some_and(|v| (v - n).abs() < 1e-9)
}

/// The kind of the kept node `raw`.
fn node(file: &DocumentFile, raw: u64) -> Option<&FeatureKind> {
    file.timeline.nodes.get(&id::<Node>(raw)).map(|n| &n.kind)
}

/// The sketch of every curve.
fn sketch(file: &DocumentFile) -> &SketchRec {
    file.sketches.get(&id(10)).expect("the sketch")
}

/// The constraint of the sketch whose kind `pick` picks.
fn constraint<'f>(file: &'f DocumentFile, pick: &dyn Fn(&ConstraintKind) -> bool) -> Option<&'f ConstraintRec> {
    sketch(file).constraints.iter().find(|c| pick(&c.kind))
}

/// The name of a whole face of `node` in `role` from `source`, as schema 3 hashes it.
fn face(node: u64, role: FaceRole, source: NameSource) -> NameId {
    NameId::of_face(&FaceName::whole(NodeKey::from_bits(node), role, source))
}

/// The edge descriptor 0 of the fixture: between the wall of curve 40 and the end cap of the extrusion 201.
fn edge_zero() -> NameId {
    let wall = face(201, FaceRole::Wall, NameSource::Entity { entity: EntityKey::from_bits(40) });
    let cap = face(201, FaceRole::CapEnd, NameSource::Entity { entity: EntityKey::from_bits(100) });
    NameId::of_edge(&EdgeName { faces: FacePair::of([wall, cap]), ends: EndFaces::default(), index: 0 })
}

/// One row: an old record kind, and the check of the record it became.
struct Row {
    kind: &'static str,
    check: fn(&DocumentFile) -> bool,
}

/// THE TABLE. Every row a kind of record of schema 2.
const ROWS: &[Row] = &[
    Row {
        kind: "sketch with its frame and shift",
        check: |f| {
            let s = sketch(f);
            s.name == Name::Given("Sketch of every curve".to_owned())
                && s.plane == SketchPlane::World(qymcad_doc::BasePlane::Xy)
                && [s.frame.anchor.raw(), s.frame.origin.raw(), s.frame.x_guide.raw(), s.frame.y_guide.raw()]
                    == [11, 12, 13, 14]
                && matches!(s.frame.shift, qymcad_doc::FrameShift::Shifted(p) if (p.x - 2.0).abs() < 1e-9 && (p.y - 3.0).abs() < 1e-9)
        },
    },
    Row {
        kind: "sketch on a face, its frame made",
        check: |f| {
            let s = f.sketches.get(&id(110)).expect("the second sketch");
            let on_face = matches!(&s.plane, SketchPlane::Face { body: b, .. } if *b == body(201, 0));
            on_face && s.frame.points().all(|p| s.points.contains(p)) && s.name == Name::Given("Эскиз 2".to_owned())
        },
    },
    Row {
        kind: "sketch point",
        check: |f| {
            sketch(f).points.get(id(15)).is_some_and(|p| (p.at.x - 10.0).abs() < 1e-9 && (p.at.y - 10.0).abs() < 1e-9)
        },
    },
    Row {
        kind: "line and construction line",
        check: |f| {
            let s = sketch(f);
            matches!(s.entities.get(id(40)), Some(e) if matches!(e.kind, EntityKind::Line(l) if l.start.raw() == 15 && l.end.raw() == 16) && e.usage == EntityUse::Geometry)
                && s.entities.get(id(44)).is_some_and(|e| e.usage == EntityUse::Construction)
        },
    },
    Row {
        kind: "arc",
        check: |f| matches!(sketch(f).entities.get(id(46)).map(|e| &e.kind), Some(EntityKind::Arc(a)) if a.centre.raw() == 20 && a.turning == Turning::CounterClockwise),
    },
    Row {
        kind: "circle",
        check: |f| matches!(sketch(f).entities.get(id(47)).map(|e| &e.kind), Some(EntityKind::Circle { centre, radius }) if centre.raw() == 23 && (radius.mm - 5.0).abs() < 1e-9),
    },
    Row {
        kind: "ellipse with its span and width",
        check: |f| {
            matches!(sketch(f).entities.get(id(48)).map(|e| &e.kind),
        Some(EntityKind::Ellipse { frame, span: Some(span), values }) if frame.major.raw() == 25 && span.turning == Turning::Clockwise && values.width.as_ref().is_some_and(|w| is(w, 12.0)))
        },
    },
    Row {
        kind: "spline with its tangents",
        check: |f| {
            matches!(sketch(f).entities.get(id(49)).map(|e| &e.kind),
        Some(EntityKind::Spline { nodes, ends: qymcad_doc::SplineEnds::Open }) if nodes.len() == 3
            && nodes[1].arrive == qymcad_doc::ArriveTangent::Given(qymcad_math::Vec2 { x: 1.0, y: 0.0 })
            && nodes[1].leave == qymcad_doc::LeaveTangent::Given(qymcad_math::Vec2 { x: 2.0, y: 0.0 }))
        },
    },
    Row {
        kind: "distance with formula, axis and label",
        check: |f| {
            constraint(f, &|k| matches!(k, ConstraintKind::Distance { first, second, axis: DistanceAxis::Horizontal } if first.raw() == 15 && second.raw() == 16))
        .and_then(|c| c.dimension.as_ref())
        .is_some_and(|d| formula(&d.value) == Some("w") && d.label.stand == LabelStand::Off(qymcad_math::Length::mm(3.0)) && matches!(d.label.along, LabelAlong::Share(_)))
        },
    },
    Row {
        kind: "a dimension to an axis put on the anchor",
        check: |f| {
            constraint(f, &|k| matches!(k, ConstraintKind::Distance { first, second, .. } if first.raw() == 11 && second.raw() == 13)).is_some()
        && constraint(f, &|k| matches!(k, ConstraintKind::PointOnLine { line, .. } if line.start.raw() == 11 && line.end.raw() == 13)).is_some()
        },
    },
    Row {
        kind: "every kind of constraint",
        check: |f| {
            let kinds: [&dyn Fn(&ConstraintKind) -> bool; 27] = [
                &|k| matches!(k, ConstraintKind::Fixed { .. }),
                &|k| matches!(k, ConstraintKind::Horizontal { .. }),
                &|k| matches!(k, ConstraintKind::Vertical { .. }),
                &|k| matches!(k, ConstraintKind::Orientation { .. }),
                &|k| matches!(k, ConstraintKind::Coincident { .. }),
                &|k| matches!(k, ConstraintKind::Parallel { .. }),
                &|k| matches!(k, ConstraintKind::Perpendicular { .. }),
                &|k| matches!(k, ConstraintKind::Equal { .. }),
                &|k| matches!(k, ConstraintKind::Angle { vertex, .. } if vertex.raw() == 15),
                &|k| matches!(k, ConstraintKind::Collinear { .. }),
                &|k| matches!(k, ConstraintKind::Midpoint { point, .. } if point.raw() == 19),
                &|k| matches!(k, ConstraintKind::MidpointOnArc { of, .. } if of.centre.raw() == 20),
                &|k| matches!(k, ConstraintKind::Tangent { .. }),
                &|k| matches!(k, ConstraintKind::CircleTangent { touch: qymcad_doc::Touch::External, .. }),
                &|k| matches!(k, ConstraintKind::Symmetric { .. }),
                &|k| matches!(k, ConstraintKind::PointOnLine { .. }),
                &|k| matches!(k, ConstraintKind::EqualRadius { .. }),
                &|k| matches!(k, ConstraintKind::PointOnCircle { .. }),
                &|k| matches!(k, ConstraintKind::PointOnEllipse { .. }),
                &|k| matches!(k, ConstraintKind::PointOnCurve { .. }),
                &|k| matches!(k, ConstraintKind::TangentCurves { near: Some(_), .. }),
                &|k| matches!(k, ConstraintKind::Concentric { .. }),
                &|k| matches!(k, ConstraintKind::AngleLines { .. }),
                &|k| matches!(k, ConstraintKind::Diameter { size: qymcad_doc::RoundSize::Diameter, .. }),
                &|k| matches!(k, ConstraintKind::DistancePL { .. }),
                &|k| matches!(k, ConstraintKind::EdgeDistance { first, second } if first.side == qymcad_doc::EdgeSide::Near && second.side == qymcad_doc::EdgeSide::Far),
                &|k| matches!(k, ConstraintKind::ArcLength { .. }),
            ];
            kinds.iter().all(|pick| constraint(f, pick).is_some())
                && constraint(f, &|k| matches!(k, ConstraintKind::CurveDistance { .. })).is_some()
        },
    },
    Row {
        kind: "an opening past 180 deg taken in its turn, a signed distance as its size, a reference kept with its formula",
        check: |f| {
            let opening = constraint(f, &|k| matches!(k, ConstraintKind::AngleLines { .. }))
                .and_then(|c| c.dimension.as_ref())
                .is_some_and(|d| is(&d.value, 30.0));
            let pl =
                constraint(f, &|k| matches!(k, ConstraintKind::DistancePL { .. })).and_then(|c| c.dimension.as_ref());
            // a reference stands at the number it measured and keeps its expr for when it drives again, as released
            let kept = |d: &qymcad_doc::Dimension| d.kept.as_ref().map(qymcad_value::Formula::text) == Some("w / 4");
            opening && pl.is_some_and(|d| is(&d.value, 5.0) && d.mode == qymcad_doc::DimMode::Driven && kept(d))
        },
    },
    Row {
        kind: "rectangle with its own constraints",
        check: |f| {
            sketch(f).figures.get(id(90)).is_some_and(|fig| {
                matches!(&fig.shape, FigureShape::Rectangle(r) if r.diagonals.is_some() && r.sides.first.raw() == 40)
                    && fig.curves.len() == 6
                    && fig.own.len() == 4
            })
        },
    },
    Row {
        kind: "polygon with its sides, its corners on its circle",
        check: |f| {
            sketch(f).figures.get(id(91)).is_some_and(|fig| {
                matches!(&fig.shape, FigureShape::Polygon(p) if p.circle.raw() == 50 && is(&p.sides, 3.0) && p.on_circle == qymcad_doc::OnCircle::Corners)
                    && fig.own.len() == 2
            })
        },
    },
    Row { kind: "slot", check: |f| sketch(f).figures.get(id(92)).is_some_and(|fig| fig.shape == FigureShape::Slot) },
    Row {
        kind: "linear and circular sketch patterns",
        check: |f| {
            let s = sketch(f);
            let linear = s.patterns.get(id(80)).is_some_and(|p| matches!(&p.kind, qymcad_doc::PatternKind::Linear(l) if is(&l.first.count, 2.0) && is(&l.first.spacing, 5.0) && l.first.direction.from == qymcad_doc::RowFrom::AxisX && l.first.direction.way == qymcad_doc::RowWay::Along && is(&l.first.direction.angle, 0.0) && l.second.is_none()) && p.copies.len() == 1);
            let circular = s
                .patterns
                .get(id(81))
                .is_some_and(|p| matches!(&p.kind, qymcad_doc::PatternKind::Circular(c) if is(&c.total_angle, 360.0)));
            linear && circular
        },
    },
    Row {
        kind: "text with its outline and font",
        check: |f| {
            sketch(f).texts.get(id(71)).is_some_and(|t| {
                formula(&t.height) == Some("h / 2")
                    && (t.turn.to_degrees() - 90.0).abs() < 1e-9
                    && t.outlines.len() == 1
                    && t.outlines[0].curves.len() == 3
                    && t.font.as_ref().is_some_and(|font| font.face == 1)
            })
        },
    },
    Row { kind: "note", check: |f| sketch(f).notes.iter().any(|n| n.text == "a note" && (n.at.x - 1.0).abs() < 1e-9) },
    Row {
        kind: "projection of an edge",
        check: |f| {
            f.sketches.get(&id(110)).and_then(|s| s.projections.get(id(96))).is_some_and(|p| {
                matches!(&p.source, ProjectionSource::Edge { body: b, .. } if *b == body(201, 0))
                    && p.curves.len() == 1
                    && NameId::of_edge(&p.curves[0].edge) == edge_zero()
            }) && sketch(f).projections.get(id(94)).is_none()
        },
    },
    // the sketch the projection stands in is built before the body it reads (the body is made of this very sketch):
    // the projection cannot follow its body, its curve stays as a plain curve of the sketch
    Row {
        kind: "projection of a body built later",
        check: |f| {
            sketch(f).projections.get(id(93)).is_none()
                && sketch(f).entities.get(id(62)).is_some_and(|e| e.usage == EntityUse::Geometry)
        },
    },
    Row {
        kind: "offset with its dimension",
        check: |f| {
            let s = sketch(f);
            s.offsets.get(id(95)).is_some_and(|o| {
                o.dimension
                    .and_then(|d| s.constraints.get(d))
                    .is_some_and(|c| matches!(c.kind, ConstraintKind::CurveDistance { .. }))
                    && o.cuts.len() == 1
            })
        },
    },
    // the released program kept an offset whose dimension the person deleted, its copy held where it stood: the
    // record stays, without a dimension, so the solve still holds the copy
    Row {
        kind: "offset whose dimension is gone",
        check: |f| {
            f.sketches.get(&id(110)).and_then(|s| s.offsets.get(id(2208))).is_some_and(|o| {
                o.dimension.is_none() && o.source == id(2206) && o.copies == vec![id(2207)] && o.cuts.is_empty()
            })
        },
    },
    Row {
        kind: "contours: closed, open chain, circle, letter",
        check: |f| {
            let s = sketch(f);
            let closed =
                s.contours.get(id(100)).is_some_and(|c| c.boundary.len() == 4 && c.closure == ContourClosure::Closed);
            let open = s
                .contours
                .get(id(101))
                .is_some_and(|c| c.boundary == vec![id(49)] && c.closure == ContourClosure::Open);
            let letter =
                s.contours.get(id(103)).is_some_and(|c| c.glyph.is_some_and(|g| g.text.raw() == 71 && g.outline == 0));
            closed && open && letter && s.contours.get(id(102)).is_some()
        },
    },
    Row {
        kind: "sketch node held by a node of its own id",
        check: |f| {
            f.timeline
                .nodes
                .values()
                .any(|n| n.kind == FeatureKind::Sketch(id(10)) && n.id.raw() != 10 && n.id.raw() != 200)
        },
    },
    Row {
        kind: "extrusion",
        check: |f| {
            matches!(node(f, 201), Some(FeatureKind::Prism(p))
        if p.profiles == vec![id(100)] && p.combine == qymcad_doc::Combine::NewBody && matches!(&p.extent, Extent::Length { value } if formula(value) == Some("w")))
        },
    },
    Row {
        kind: "cut by extrusion, its backward side the sign of its length",
        check: |f| {
            matches!(node(f, 202), Some(FeatureKind::Prism(p))
        if p.combine == qymcad_doc::Combine::Cut(qymcad_doc::Target::PartBody) && matches!(&p.extent, Extent::Length { value } if is(value, -5.0)) && p.profiles == vec![id(102)])
        },
    },
    Row {
        kind: "revolve",
        check: |f| {
            matches!(node(f, 203), Some(FeatureKind::Revolve(r))
        if r.axis == RevolveAxis::Sketch(Axis2::Y) && r.turn.way == Way::BothWays && is(&r.turn.angle, 45.0) && r.combine == qymcad_doc::Combine::Add(qymcad_doc::Target::PartBody))
        },
    },
    Row {
        kind: "sweep",
        check: |f| matches!(node(f, 204), Some(FeatureKind::Sweep(s)) if s.path == qymcad_doc::SweepPath::Contour(id(101))),
    },
    Row {
        kind: "loft",
        check: |f| matches!(node(f, 205), Some(FeatureKind::Loft(l)) if l.sections == vec![id(100), id(102)] && l.walls == qymcad_doc::LoftWalls::Ruled),
    },
    Row {
        kind: "primitives",
        check: |f| {
            [206, 207, 208, 209, 210, 211].iter().all(|n| matches!(node(f, *n), Some(FeatureKind::Primitive(_))))
                && matches!(node(f, 211), Some(FeatureKind::Primitive(p)) if matches!(&p.shape, qymcad_doc::PrimitiveShape::Prism { sides, .. } if is(sides, 6.0)))
        },
    },
    Row {
        kind: "fillet with its picks seen and a vertex radius",
        check: |f| {
            matches!(node(f, 212), Some(FeatureKind::Fillet(fl))
        if fl.source == body(203, 0) && fl.at_vertices.len() == 1 && is(&fl.radius, 1.0)
            && matches!(&fl.edges.query, TopoQuery::Picks(p) if p.len() == 2 && p[0].name == edge_zero() && p[0].seen.is_some_and(|s| (s.at.x - 1.0).abs() < 1e-9))
            && fl.edges.expect == Cardinality::AtLeastOne)
        },
    },
    Row {
        kind: "chamfer",
        check: |f| {
            matches!(node(f, 213), Some(FeatureKind::Chamfer(c))
        if matches!(c.size, qymcad_doc::ChamferSize::TwoDistances { .. }) && c.reference.face.is_some() && c.reference.otherwise == qymcad_doc::FaceOfPair::Second
            && matches!(&c.edges.query, TopoQuery::Pick(p) if p.seen.is_some_and(|s| (s.at.x - 5.0).abs() < 1e-9)))
        },
    },
    Row {
        kind: "shell",
        check: |f| {
            matches!(node(f, 214), Some(FeatureKind::Shell(s))
        if s.side == qymcad_doc::ShellSide::Outward && matches!(s.open.query, TopoQuery::OfNode { node, roles: qymcad_doc::RoleFilter::Only(FaceRole::CapEnd) } if node.raw() == 201))
        },
    },
    Row {
        kind: "draft",
        check: |f| {
            matches!(node(f, 215), Some(FeatureKind::Draft(d))
        if d.pull == qymcad_doc::Pull::AgainstNormal && matches!(d.neutral.query, TopoQuery::Extreme { end: qymcad_doc::ExtremeEnd::Least, .. }))
        },
    },
    Row {
        kind: "hole",
        check: |f| {
            matches!(node(f, 216), Some(FeatureKind::Hole(h))
        if matches!(&h.place, HolePlace::Face { shift, face } if is(&shift.u, 1.0) && matches!(&face.query, TopoQuery::Pick(p) if p.seen.is_some_and(|s| (s.at.z - 10.0).abs() < 1e-9)))
            && matches!(h.shape, HoleShape::Counterbore { .. }))
        },
    },
    Row {
        kind: "thread",
        check: |f| {
            matches!(node(f, 217), Some(FeatureKind::Thread(t))
        if t.size.side == qymcad_curve2::thread::ThreadSide::Internal && t.size.pitch == ThreadPitch::Standard
            && matches!(t.size.root_radius, qymcad_doc::ByStandard::Given(_)) && t.size.crest_radius == qymcad_doc::ByStandard::Standard)
        },
    },
    Row {
        kind: "auger",
        check: |f| matches!(node(f, 218), Some(FeatureKind::Auger(a)) if a.size.hand == qymcad_curve2::thread::Hand::Left && is(&a.size.starts, 2.0)),
    },
    Row {
        kind: "push and remove faces",
        check: |f| {
            matches!(node(f, 219), Some(FeatureKind::PushFace(_)))
                && matches!(node(f, 220), Some(FeatureKind::RemoveFace(r)) if r.faces.query == TopoQuery::Largest)
        },
    },
    Row {
        kind: "thicken, its side by its sign",
        check: |f| {
            matches!(node(f, 221), Some(FeatureKind::Thicken(t))
        if is(&t.thickness, -2.0) && t.join == ThickenJoin::Alone)
        },
    },
    Row {
        kind: "surfaces: copy, offset, replace, patch, stitch, trim",
        check: |f| {
            matches!(node(f, 222), Some(FeatureKind::FaceCopy(_)))
                && matches!(node(f, 223), Some(FeatureKind::OffsetSurface(o)) if matches!(o.faces.query, TopoQuery::Union { .. }))
                && matches!(node(f, 224), Some(FeatureKind::SurfaceReplace(r)) if r.surface == body(222, 0) && matches!(r.faces.query, TopoQuery::Minus { .. }))
                && matches!(node(f, 225), Some(FeatureKind::Patch(p)) if p.meeting == qymcad_doc::PatchMeeting::Tangent && matches!(p.edges.query, TopoQuery::TangentChain { .. }))
                && matches!(node(f, 226), Some(FeatureKind::Stitch(s)) if s.sheets == vec![body(223, 0), body(225, 0)])
                && matches!(node(f, 227), Some(FeatureKind::Trim(t)) if t.tool == body(206, 0) && (t.keep.z - 3.0).abs() < 1e-9)
        },
    },
    Row {
        kind: "splits and mirror",
        check: |f| {
            matches!(node(f, 228), Some(FeatureKind::SplitFace(s)) if s.plane == FeaturePlane::World(qymcad_doc::BasePlane::Xz))
                && matches!(node(f, 229), Some(FeatureKind::SplitBody(s)) if s.plane == FeaturePlane::Datum(id(300)) && s.pieces.pieces == 2)
                && matches!(node(f, 230), Some(FeatureKind::Mirror(m)) if matches!(m.plane, FeaturePlane::Face(_)) && m.keeps == qymcad_doc::MirrorKeeps::Both)
        },
    },
    Row {
        kind: "arrays",
        check: |f| {
            matches!(node(f, 231), Some(FeatureKind::LinearArray(a))
        if is(&a.first.count, 3.0) && is(&a.second.count, 2.0) && is(&a.third.count, 1.0) && matches!(&a.second.step, RowStep::Vector(v) if is(&v.y, 5.0)))
                && matches!(node(f, 232), Some(FeatureKind::CircularArray(c)) if c.axis == qymcad_doc::ArrayAxis::Datum(id(302)) && is(&c.count, 4.0))
        },
    },
    Row {
        kind: "boolean and move",
        check: |f| {
            matches!(node(f, 233), Some(FeatureKind::BodyBoolean(b)) if b.op == qymcad_doc::BodyOp::Cut && b.tool == body(208, 0))
                && matches!(node(f, 234), Some(FeatureKind::Move(m)) if formula(&m.by.shift.x) == Some("w / 4") && is(&m.by.shift.y, 6.0) && number(&m.by.turn.z).is_some_and(|z| (z - 90.0).abs() < 1e-9))
        },
    },
    Row {
        kind: "imports and meshes",
        check: |f| {
            matches!(node(f, 235), Some(FeatureKind::MeshPiece(_)))
                && matches!(node(f, 236), Some(FeatureKind::MeshSolid(m)) if is(&m.simplify, 0.1))
                && matches!(node(f, 237), Some(FeatureKind::Import(i)) if is(&i.scale, 2.0) && i.source == id(501))
                && matches!(node(f, 239), Some(FeatureKind::MeshRecognised(_)))
        },
    },
    Row {
        kind: "mirrored part, piece made a part, instance",
        check: |f| {
            matches!(node(f, 240), Some(FeatureKind::MirrorPart(m)) if m.source == id(2))
                && matches!(node(f, 241), Some(FeatureKind::Piece(p)) if p.source == body(229, 1))
                && matches!(node(f, 242), Some(FeatureKind::Instance(i)) if i.source == id(2))
        },
    },
    Row {
        kind: "pattern of components, its copies clones",
        check: |f| {
            f.comp_patterns.values().any(|p| {
        p.source == id(2) && p.parent == id(1) && p.copies == vec![id(5), id(6)] && p.made == qymcad_doc::CopiesMade::Clones
            && matches!(&p.layout, CompPatternLayout::Circular { axis: CompPatternAxis::Fixed { .. }, count, .. } if is(count, 3.0))
    }) && matches!(node(f, 243), Some(FeatureKind::CompPattern(_)))
        },
    },
    Row {
        kind: "nodes standing on something gone, and the nodes after them",
        check: |f| node(f, 244).is_none() && node(f, 245).is_none(),
    },
    Row {
        kind: "rollback bar below the node it stood below",
        check: |f| f.timeline.bar == RollbackBar::After(id(218)),
    },
    Row {
        kind: "plane offset from XZ on the side the file holds it",
        check: |f| {
            f.planes.get(&id(300)).is_some_and(|p| {
        matches!(&p.def, PlaneDef::Offset(o) if o.from == OffsetBase::World(qymcad_doc::BasePlane::Xz) && formula(&o.offset) == Some("-(2 + 3)"))
    })
        },
    },
    Row {
        kind: "planes on a face, on a plane, by hand",
        check: |f| {
            matches!(f.planes.get(&id(301)).map(|p| &p.def), Some(PlaneDef::Offset(o)) if matches!(o.from, OffsetBase::Face(_)) && is(&o.tilt.about_x, 2.0))
                && matches!(f.planes.get(&id(303)).map(|p| &p.def), Some(PlaneDef::Offset(o)) if o.from == OffsetBase::Plane(id(300)))
                && matches!(f.planes.get(&id(304)).map(|p| &p.def), Some(PlaneDef::Manual { origin, .. }) if (origin.z - 3.0).abs() < 1e-9)
                && f.planes.get(&id(301)).is_some_and(|p| is(&p.turn, 15.0))
        },
    },
    Row {
        kind: "datum points, one at a vertex kept where it stood",
        check: |f| {
            matches!(f.points.get(&id(306)).map(|p| &p.def), Some(PointDef::Manual { at }) if is(&at.z, 6.0))
                && f.points.contains_key(&id(305))
        },
    },
    Row {
        kind: "datum axes of every definition",
        check: |f| {
            matches!(f.axes.get(&id(302)).map(|a| &a.def), Some(AxisDef::Manual { .. }))
                && matches!(f.axes.get(&id(307)).map(|a| &a.def), Some(AxisDef::TwoPoints { from, to }) if from.raw() == 305 && to.raw() == 306)
                && matches!(f.axes.get(&id(308)).map(|a| &a.def), Some(AxisDef::FromEdge { .. }))
                && matches!(f.axes.get(&id(309)).map(|a| &a.def), Some(AxisDef::FromFace { .. }))
        },
    },
    Row {
        kind: "a plane and an axis on a face of a deleted body stay on the body that is gone",
        check: |f| {
            matches!(f.planes.get(&id(310)).map(|p| &p.def), Some(PlaneDef::Offset(o)) if o.from == OffsetBase::GoneBody(body(777, 0)))
                && matches!(f.axes.get(&id(311)).map(|a| &a.def), Some(AxisDef::GoneBody { body: b }) if *b == body(777, 0))
        },
    },
    Row {
        kind: "components with their placement, visibility and grounding",
        check: |f| {
            let c = &f.components.items;
            f.components.root == id(1)
                && c.get(&id(1)).is_some_and(|r| r.kind == ComponentKind::Assembly && r.parent.is_none())
                && c.get(&id(2)).is_some_and(|p| {
                    p.grounding == Grounding::Grounded
                        && (p.placement.shift.y - 20.0).abs() < 1e-9
                        && p.name == Name::Given("Body part".to_owned())
                })
                && c.get(&id(3)).is_some_and(|p| p.visibility == Visibility::Hidden && matches!(p.name, Name::Auto(_)))
        },
    },
    Row {
        kind: "connectors on every anchor",
        check: |f| {
            let c = &f.connectors;
            c.get(&id(400)).is_some_and(|k| k.life == ConnectorLife::Standalone && k.anchor == ConnectorAnchor::Origin)
                && c.get(&id(401)).is_some_and(|k| k.anchor == ConnectorAnchor::BasePlane(qymcad_doc::BasePlane::Xz))
                && c.get(&id(402)).is_some_and(|k| matches!(k.anchor, ConnectorAnchor::FaceCentre { .. }))
                && c.get(&id(403)).is_some_and(|k| matches!(k.anchor, ConnectorAnchor::EdgeMiddle { .. }))
                && c.get(&id(404)).is_some_and(|k| {
                    matches!(k.anchor, ConnectorAnchor::Vertex { end: qymcad_doc::AnchorEnd::Finish, .. })
                })
                && c.get(&id(405)).is_some_and(|k| {
                    k.facing == ConnectorFacing::Reversed
                        && formula(&k.offset.x) == Some("h")
                        && is(&k.turn, 30.0)
                        && matches!(k.secondary, qymcad_doc::SecondaryAxis::Along(_))
                })
                && !c.contains_key(&id(406))
        },
    },
    Row {
        kind: "joints with drives, limits, side and arrangement",
        check: |f| {
            let j = &f.joints;
            j.get(&id(410)).is_some_and(|k| {
                k.kind == JointKind::Revolute
                    && k.slots.first.drive.as_ref().is_some_and(|d| formula(d) == Some("h"))
                    && k.slots.first.limits.min.as_ref().is_some_and(|m| is(m, -5.0))
                    && matches!(k.side, JointSide::Decided(_))
                    && k.scope == qymcad_doc::JointScope::Global
            }) && j
                .get(&id(411))
                .is_some_and(|k| k.kind == JointKind::Cylindrical && matches!(k.hold, JointHold::AsBuilt { .. }))
                && j.get(&id(412)).is_some_and(|k| k.kind == JointKind::Slider)
                && !j.contains_key(&id(413))
        },
    },
    Row {
        kind: "mates: group, width, tangency",
        check: |f| {
            let m = &f.mates;
            matches!(m.get(&id(420)).map(|k| &k.kind), Some(MateKind::Group { members }) if members.len() == 2)
                && matches!(m.get(&id(421)).map(|k| &k.kind), Some(MateKind::Width(_)))
                && matches!(m.get(&id(422)).map(|k| &k.kind), Some(MateKind::Tangent(_)))
        },
    },
    Row {
        kind: "relations of every kind",
        check: |f| {
            let r = &f.relations;
            r.get(&id(430)).is_some_and(|k| {
                k.kind == qymcad_doc::RelationKind::Gear
                    && is(&k.ratio, 2.0)
                    && k.sense == qymcad_doc::RelationSense::Reversed
                    && (k.phase - 0.1).abs() < 1e-9
            }) && r
                .get(&id(431))
                .is_some_and(|k| k.kind == qymcad_doc::RelationKind::Screw && k.first.joint == k.second.joint)
                && r.contains_key(&id(432))
                && r.contains_key(&id(433))
        },
    },
    Row {
        kind: "external reference",
        check: |f| {
            f.external_refs.get(&id(440)).is_some_and(|r| {
                r.consumer == id(3)
                    && matches!(&r.source, qymcad_doc::ExternalSource::Face { body: b, .. } if *b == body(201, 0))
            })
        },
    },
    Row {
        kind: "parameters",
        check: |f| {
            let by = |name: &str| f.params.values().find(|p| p.name.as_str() == name);
            // a name a formula cannot read is renamed to the nearest one it can, as the released program kept such a
            // parameter: the constant's name `pi` as `pi_v`, `bad name` as `bad_name`
            by("w").is_some_and(|p| is(&p.value, 20.0))
                && by("h").is_some_and(|p| formula(&p.value) == Some("w / 2"))
                && by("pi_v").is_some_and(|p| is(&p.value, 3.0))
                && by("bad_name").is_some_and(|p| is(&p.value, 1.0))
                && f.params.len() == 4
        },
    },
    Row {
        kind: "names given to values",
        check: |f| {
            let key =
                |name: &str| f.names.iter().find(|given| given.name.as_str() == name).map(|given| given.key.clone());
            // in the order schema 2 listed them, the order they were named in, as the released table of parameters did
            let order = f.names.iter().map(|given| given.name.as_str()).eq([
                "len",
                "depth",
                "turn1",
                "offset_plane",
                "copies",
                "w_2",
            ]);
            let len =
                matches!(key("len"), Some(ValueKey::Dimension(DimensionValue { sketch, .. })) if sketch == id(10));
            let depth =
                key("depth") == Some(ValueKey::Feature(FeatureValue { node: id(201), field: FeatureField::Distance }));
            let turn = key("turn1")
                == Some(ValueKey::Joint(JointValue { joint: id(410), slot: JointSlot::First, role: SlotRole::Drive }));
            let plane = key("offset_plane")
                == Some(ValueKey::Datum(DatumValue::Plane { datum: id(300), field: DatumNumber::Offset }));
            let copies = matches!(key("copies"), Some(ValueKey::CompPattern(_)));
            // the name `w` a parameter holds is told apart as `w_2` on the sides of the prism 211
            let sides =
                key("w_2") == Some(ValueKey::Feature(FeatureValue { node: id(211), field: FeatureField::Sides }));
            len && depth && turn && plane && copies && sides && order && key("gone").is_none() && f.names.len() == 6
        },
    },
    Row {
        kind: "colours of part, face and triangles",
        check: |f| {
            let wall = face(201, FaceRole::Wall, NameSource::Entity { entity: EntityKey::from_bits(40) });
            f.colours.parts.get(&id(2)).is_some_and(|c| c.r == 255)
                && f.colours
                    .faces
                    .get(&id(2))
                    .is_some_and(|faces| faces.iter().any(|fc| fc.face == wall && fc.colour.g == 255))
                && f.colours.triangles.get(&id(2)).is_some_and(|t| t.places().len() == 2)
        },
    },
    Row {
        kind: "embedded originals",
        check: |f| {
            f.sources.get(&id(500)).is_some_and(|s| s.extension == "stl")
                && f.sources.get(&id(501)).is_some_and(|s| s.file_name == "part.step")
        },
    },
    Row {
        kind: "names of bodies",
        check: |f| {
            let names: Vec<&Name> = f.body_marks.names().collect();
            names.contains(&&Name::Given(String::from("Housing")))
                && names.contains(&&Name::Auto(qymcad_doc::AutoName { kind: qymcad_doc::NameKind::Body, ordinal: 2 }))
        },
    },
    Row {
        kind: "a body its own tick hid",
        check: |f| {
            let marks = &f.body_marks;
            let housing = Name::Given(String::from("Housing"));
            marks.bodies().any(|b| marks.name(b) == Some(&housing) && marks.visibility(b) == Visibility::Hidden)
        },
    },
    Row {
        kind: "properties and settings",
        check: |f| {
            f.meta.title == "Every kind"
                && f.meta.created.is_some_and(|c| c.unix_seconds == 1_792_488_678)
                && f.saved_by.build == "QymCAD 0.1.0 (check)"
        },
    },
];

/// What the fixture leaves out, kind by kind.
fn left_out_expected() -> Vec<LeftOut> {
    let left = |what, count| LeftOut { what, count };
    vec![
        left(LeftWhat::BodyWithoutStep, 1),
        left(LeftWhat::StepWithoutBody, 2),
        left(LeftWhat::Dimension, 1),
        left(LeftWhat::Formula, 1),
        left(LeftWhat::FormulaWithoutPlace, 1),
        left(LeftWhat::ValueName, 1),
        left(LeftWhat::PointAtVertex, 1),
        left(LeftWhat::ProjectionWithoutBody, 1),
        left(LeftWhat::ProjectionOfLaterBody, 1),
        left(LeftWhat::PlacedMark, 1),
        left(LeftWhat::AssemblyRecord, 2),
    ]
}

/// The fixture brought up.
pub(crate) fn every_kind() -> Upgraded {
    upgrade(EVERY_KIND.as_bytes(), 2).expect("the fixture brought up")
}

#[test]
fn every_old_record_kind_becomes_its_record_of_the_current_schema() {
    let upgraded = every_kind();
    let failed: Vec<&str> = ROWS.iter().filter(|row| !(row.check)(&upgraded.file)).map(|row| row.kind).collect();
    assert!(failed.is_empty(), "rows that do not hold:\n{}", failed.join("\n"));
    let note = upgraded.note.as_ref().expect("a note of schema 2");
    assert_eq!((note.from, note.to), (2, SCHEMA));
    assert_eq!(note.left_out, left_out_expected(), "what was left out, kind by kind");
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    if let Err(error) = from_file(upgraded.file, &OpsSettle::new(pool.budget())) {
        panic!("the document brought up is not sound: {error:?}");
    }
}

#[test]
fn every_kind_left_out_has_a_key_of_its_own() {
    let keys: std::collections::BTreeSet<_> = LeftWhat::ALL.iter().map(|w| w.key()).collect();
    assert_eq!(keys.len(), LeftWhat::ALL.len());
}

/// THE FROZEN PLANE OF THE CASE KEEPS ITS MADE WORDS: the released program named a plane frozen where a face stood
/// "name-plane-from-face-frozen" and showed "Plane from a face (frozen)"; brought up, the plane is a made name of that
/// kind, not of a plain plane, whose words are "Plane".
#[test]
fn a_frozen_plane_keeps_the_kind_of_its_made_name() {
    let path = crate::old_bundle::fixtures().into_iter().find(|p| crate::old_bundle::name(p) == "QymBoxPc-Case.qcad");
    let old = crate::old_bundle::open(&path.expect("the case among the fixtures"));
    let file = upgrade(&old.document, old.schema).expect("brought up").file;
    let plane = file.planes.values().find(|p| p.id.raw() == 11_888).expect("the frozen plane");
    assert!(
        matches!(plane.name, Name::Auto(made) if made.kind == qymcad_doc::NameKind::FrozenFacePlane),
        "{:?}",
        plane.name
    );
}
