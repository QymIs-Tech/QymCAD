//! The rows of the sketch records and the constraint kinds.

use super::*;

#[expect(clippy::too_many_lines, reason = "one row per shape of a sketch record: a table, read row by row")]
pub(super) fn sketch_cases() -> Vec<Case> {
    let frame = |m: &mut Make| SketchFrame {
        anchor: m.r(),
        origin: m.r(),
        x_guide: m.r(),
        y_guide: m.r(),
        shift: FrameShift::Projected,
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let sketch = |m: &mut Make, plane: SketchPlane| SketchRec {
        id: m.own(),
        name: named(),
        plane,
        frame: frame(m),
        source: Some(m.r()),
        points: Store::default(),
        entities: Store::default(),
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: RememberedRegions::default(),
    };
    let entity = |m: &mut Make, kind: EntityKind| EntityRec { id: m.own(), kind, usage: EntityUse::Geometry };
    let no_values = || EllipseValues { width: None, height: None, turn: None };
    vec![
        case("sketch on a world plane", |m| sketch(m, SketchPlane::World(BasePlane::Xy))),
        case("sketch on a datum", |m| {
            let plane = SketchPlane::Datum(m.r());
            sketch(m, plane)
        }),
        case("sketch on a face", |m| {
            let plane = SketchPlane::Face { body: m.body(), face: m.face() };
            sketch(m, plane)
        }),
        case("sketch point", |m| SketchPointRec::drawn(m.own(), Point2::default())),
        case("line", |m| {
            let kind = EntityKind::Line(m.line());
            entity(m, kind)
        }),
        case("arc", |m| {
            let kind = EntityKind::Arc(m.arc());
            entity(m, kind)
        }),
        case("circle", |m| {
            let kind = EntityKind::Circle { centre: m.r(), radius: Length::mm(1.0) };
            entity(m, kind)
        }),
        case("arc of an ellipse", |m| {
            let kind = EntityKind::Ellipse { frame: m.ellipse(), span: Some(m.span()), values: Box::new(no_values()) };
            entity(m, kind)
        }),
        case("spline", |m| {
            let node = |m: &mut Make| SplineNode {
                point: m.r(),
                arrive: ArriveTangent::Automatic,
                leave: LeaveTangent::AsArrived,
            };
            let kind = EntityKind::Spline { nodes: vec![node(m), node(m)], ends: SplineEnds::Open };
            entity(m, kind)
        }),
        case("rectangle", |m| FigureRec {
            id: m.own(),
            shape: FigureShape::Rectangle(RectFrame {
                corners: RectCorners { first: m.r(), second: m.r(), third: m.r(), fourth: m.r() },
                sides: RectSides { first: m.r(), second: m.r(), third: m.r(), fourth: m.r() },
                centre: m.r(),
                diagonals: Some(RectDiagonals { first_third: m.r(), second_fourth: m.r() }),
                anchor: RectAnchor::Corner(m.r()),
            }),
            curves: vec![m.r()],
            own: vec![m.r()],
        }),
        case("polygon", |m| FigureRec {
            id: m.own(),
            shape: FigureShape::Polygon(PolygonFrame {
                circle: m.r(),
                on_circle: OnCircle::Sides,
                sides: v(),
                turn: None,
            }),
            curves: vec![m.r()],
            own: vec![m.r()],
        }),
        case("slot", |m| FigureRec { id: m.own(), shape: FigureShape::Slot, curves: vec![m.r()], own: vec![m.r()] }),
        case("pattern", |m| PatternRec {
            id: m.own(),
            source: vec![m.r()],
            kind: PatternKind::Circular(CircularPattern { centre: Point2::default(), count: v(), total_angle: v() }),
            copies: vec![m.r()],
            points: vec![m.r()],
            point_copies: vec![m.r()],
            ties: vec![m.r()],
            images: vec![PointImage { source: m.r(), image: m.r(), instance: 1 }],
        }),
        case("mirror", |m| PatternRec {
            id: m.own(),
            source: vec![m.r()],
            kind: PatternKind::Mirror(MirrorAbout::Line(m.r())),
            copies: vec![m.r()],
            points: vec![m.r()],
            point_copies: vec![m.r()],
            ties: vec![m.r()],
            images: vec![PointImage { source: m.r(), image: m.r(), instance: 1 }],
        }),
        case("text", |m| TextRec {
            id: m.own(),
            at: Point2::default(),
            height: v(),
            turn: Angle::ZERO,
            text: "A".to_owned(),
            usage: EntityUse::Geometry,
            outlines: Vec::new(),
            font: None,
        }),
        case("note", |m| NoteRec { id: m.own(), at: Point2::default(), text: "note".to_owned() }),
        case("projection of an edge", |m| {
            let id = m.own();
            let source = ProjectionSource::Edge { body: m.body(), edge: m.face() };
            let faces = FacePair::of([m.name(), m.name()]);
            let edge = EdgeName { faces, ends: EndFaces::of([Some(m.name()), None]), index: 0 };
            ProjectionRec {
                id,
                source,
                follow: ProjectionFollow::Associative,
                points: vec![m.r()],
                curves: vec![ProjectedCurve { entity: m.r(), edge }],
                usage: EntityUse::Construction,
            }
        }),
        case("projection of a face", |m| ProjectionRec {
            id: m.own(),
            source: ProjectionSource::Face { body: m.body(), face: m.face() },
            follow: ProjectionFollow::Fixed,
            points: vec![m.r()],
            curves: Vec::new(),
            usage: EntityUse::Geometry,
        }),
        case("offset", |m| OffsetRec {
            id: m.own(),
            source: m.r(),
            dimension: Some(m.r()),
            side: CurveSide::Left,
            copies: vec![m.r()],
            cuts: vec![OffsetCut { end: CopyEnd::Start, line: m.r(), point: m.r() }],
        }),
        case("contour", |m| ContourRec {
            place: None,
            id: m.own(),
            boundary: vec![m.r(), m.r()],
            parent: Some(m.r()),
            closure: ContourClosure::Closed,
            glyph: Some(GlyphOf { text: m.r(), outline: 1 }),
            mark: Some(RegionMark { offset: Vec2 { x: 1.5, y: -2.0 }, area: 12.5 }),
        }),
    ]
}

/// A shape of curve a constraint refers to, for the rows of a point on a curve.
struct CurveCase {
    what: &'static str,
    curve: fn(&mut Make) -> CurveRef,
}

#[expect(clippy::too_many_lines, reason = "one row per constraint kind: a table, read row by row")]
pub(super) fn constraint_cases() -> Vec<Case> {
    let con = |m: &mut Make, kind: ConstraintKind| ConstraintRec { id: m.own(), kind, dimension: None };
    let mut out = vec![
        case("fixed", |m| {
            let k = ConstraintKind::Fixed { point: m.r() };
            con(m, k)
        }),
        case("horizontal", |m| {
            let k = ConstraintKind::Horizontal { first: m.r(), second: m.r() };
            con(m, k)
        }),
        case("vertical", |m| {
            let k = ConstraintKind::Vertical { first: m.r(), second: m.r() };
            con(m, k)
        }),
        case("orientation", |m| {
            let k = ConstraintKind::Orientation { side: m.line(), turn: Angle::ZERO };
            con(m, k)
        }),
        case("coincident", |m| {
            let k = ConstraintKind::Coincident { first: m.r(), second: m.r() };
            con(m, k)
        }),
        case("distance", |m| {
            let k = ConstraintKind::Distance { first: m.r(), second: m.r(), axis: DistanceAxis::Aligned };
            con(m, k)
        }),
        case("parallel", |m| {
            let k = ConstraintKind::Parallel { first: m.line(), second: m.line() };
            con(m, k)
        }),
        case("perpendicular", |m| {
            let k = ConstraintKind::Perpendicular { first: m.line(), second: m.line() };
            con(m, k)
        }),
        case("equal", |m| {
            let k = ConstraintKind::Equal { first: m.line(), second: m.line() };
            con(m, k)
        }),
        case("angle", |m| {
            let k = ConstraintKind::Angle { from: m.r(), vertex: m.r(), to: m.r() };
            con(m, k)
        }),
        case("collinear", |m| {
            let k = ConstraintKind::Collinear { first: m.line(), second: m.line() };
            con(m, k)
        }),
        case("midpoint", |m| {
            let k = ConstraintKind::Midpoint { point: m.r(), of: m.line() };
            con(m, k)
        }),
        case("tangent", |m| {
            let k = ConstraintKind::Tangent { line: m.line(), centre: m.r(), fallback_radius: Length::mm(1.0) };
            con(m, k)
        }),
        case("circle tangent", |m| {
            let k = ConstraintKind::CircleTangent { first_centre: m.r(), second_centre: m.r(), touch: Touch::External };
            con(m, k)
        }),
        case("symmetric", |m| {
            let k = ConstraintKind::Symmetric { first: m.r(), second: m.r(), axis: m.line() };
            con(m, k)
        }),
        case("point on line", |m| {
            let k = ConstraintKind::PointOnLine { point: m.r(), line: m.line() };
            con(m, k)
        }),
        case("equal radius", |m| {
            let k = ConstraintKind::EqualRadius { first_centre: m.r(), second_centre: m.r() };
            con(m, k)
        }),
        case("point on circle", |m| {
            let k = ConstraintKind::PointOnCircle { point: m.r(), centre: m.r() };
            con(m, k)
        }),
        case("point on ellipse", |m| {
            let k = ConstraintKind::PointOnEllipse { point: m.r(), ellipse: m.ellipse() };
            con(m, k)
        }),
        case("tangent curves", |m| {
            let k = ConstraintKind::TangentCurves {
                first: CurveRef::Arc(m.arc()),
                second: CurveRef::Spline { curve: m.r() },
                near: None,
                at_end: Some(m.r()),
            };
            con(m, k)
        }),
        case("concentric", |m| {
            let k = ConstraintKind::Concentric { first_centre: m.r(), second_centre: m.r() };
            con(m, k)
        }),
        case("angle of lines", |m| {
            let k = ConstraintKind::AngleLines { first: m.line(), second: m.line() };
            con(m, k)
        }),
        case("diameter", |m| {
            let k = ConstraintKind::Diameter { centre: m.r(), size: RoundSize::Radius };
            con(m, k)
        }),
        case("distance to a line", |m| {
            let k = ConstraintKind::DistancePL { point: m.r(), line: m.line(), side: CurveSide::Right };
            con(m, k)
        }),
        case("edge distance", |m| {
            let k = ConstraintKind::EdgeDistance {
                first: EdgeEnd { centre: m.r(), side: EdgeSide::Near },
                second: EdgeEnd { centre: m.r(), side: EdgeSide::Far },
            };
            con(m, k)
        }),
        case("curve distance", |m| {
            let from = CurveRef::Point { point: m.r() };
            let k = ConstraintKind::CurveDistance { from, to: CurveRef::Line(m.line()) };
            con(m, k)
        }),
        case("arc length", |m| {
            let k = ConstraintKind::ArcLength { arc: m.arc() };
            con(m, k)
        }),
    ];
    let curves = [
        CurveCase { what: "point on a point", curve: |m| CurveRef::Point { point: m.r() } },
        CurveCase { what: "point on a line", curve: |m| CurveRef::Line(m.line()) },
        CurveCase { what: "point on a round", curve: |m| CurveRef::Round { centre: m.r() } },
        CurveCase { what: "point on an arc", curve: |m| CurveRef::Arc(m.arc()) },
        CurveCase {
            what: "point on an oval",
            curve: |m| CurveRef::Oval { ellipse: m.ellipse(), span: Some(m.span()) },
        },
        CurveCase { what: "point on a spline", curve: |m| CurveRef::Spline { curve: m.r() } },
    ];
    for row in curves {
        out.push(case(row.what, |m| {
            let k = ConstraintKind::PointOnCurve { point: m.r(), curve: (row.curve)(m) };
            con(m, k)
        }));
    }
    out
}
