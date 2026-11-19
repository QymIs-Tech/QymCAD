//! A REGULAR POLYGON STANDS ON ITS CIRCLE AS IT WAS DRAWN: inscribed, its corners on the circle; circumscribed, its
//! sides touching it, so the radius of the circle is the apothem - laid by the two clicks, after its radius is set,
//! after its number of sides is changed, and laid on the same circle the other way when the other way is asked, with
//! no constraint of it arguing or repeating another.
//!
//! Reported behaviour: the choice "inscribed / circumscribed" did nothing - the polygon was always built inscribed:
//! the circumscribed one laid its circle through the corners, so a radius typed sized it as an inscribed one.

use qymcad_doc::{
    ConstraintKind, DimensionValue, EntityKind, FigureRec, FigureShape, Id, OnCircle, SketchItem, SketchItemValue,
    SketchRec, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    ConstraintStanding, FigureSize, OpRequest, PolygonBy, PolygonFit, SetFigure, SetValue, Shape, SketchOp,
    SketchStandings, Spot, ValueOp, sketch_standings,
};

use crate::bench::Bench;

/// How near a measure must come to what it should be, mm: the solver settles to a misfit of 1e-9.
const NEAR: f64 = 1e-6;

/// The centre the polygons are drawn about.
const CENTRE: Point2 = Point2 { x: 50.0, y: 50.0 };

/// How far the second click stands from the centre, mm.
const REACH: f64 = 15.0;

/// A way of drawing and what of the polygon it puts on the circle.
struct Way {
    /// The way.
    fit: PolygonFit,
    /// What stands on the circle.
    on_circle: OnCircle,
}

/// A polygon as it stands: its circle's centre and radius, its corners in order.
struct Standing {
    /// What stands on the circle, as the record keeps it.
    on_circle: OnCircle,
    /// The centre.
    centre: Point2,
    /// The radius of the circle.
    radius: f64,
    /// The corners, the start of each side in order.
    corners: Vec<Point2>,
}

/// The one polygon of `sketch`, as it stands.
fn standing(bench: &Bench, sketch: Id<SketchRec>) -> Option<Standing> {
    bench.doc(|doc| {
        let sketch = doc.sketch(sketch)?;
        let figure = sketch.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_)))?;
        let FigureShape::Polygon(frame) = &figure.shape else { return None };
        let EntityKind::Circle { centre, radius } = sketch.entities.get(frame.circle)?.kind else { return None };
        let corners = figure
            .curves
            .iter()
            .filter_map(|curve| match &sketch.entities.get(*curve)?.kind {
                EntityKind::Line(line) => sketch.point_at(line.start),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })
            .collect();
        Some(Standing { on_circle: frame.on_circle, centre: sketch.points.get(centre)?.at, radius: radius.mm, corners })
    })
}

/// The one polygon figure of `sketch`.
fn figure_of(bench: &Bench, sketch: Id<SketchRec>) -> Option<Id<FigureRec>> {
    bench.doc(|doc| {
        doc.sketch(sketch)?.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_))).map(|f| f.id)
    })
}

/// The dimension that holds the radius of the polygon's circle.
fn radius_dimension(bench: &Bench, sketch: Id<SketchRec>) -> Option<DimensionValue> {
    bench.doc(|doc| {
        let rec = doc.sketch(sketch)?;
        let figure = rec.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_)))?;
        let FigureShape::Polygon(frame) = &figure.shape else { return None };
        let EntityKind::Circle { centre, .. } = rec.entities.get(frame.circle)?.kind else { return None };
        rec.constraints
            .iter()
            .find(|c| matches!(c.kind, ConstraintKind::Diameter { centre: held, .. } if held == centre))
            .map(|c| DimensionValue { sketch, constraint: c.id })
    })
}

/// What is wrong with the polygon of `sketch` against the regular one `want` says.
fn faults_of(bench: &Bench, sketch: Id<SketchRec>, want: &Want<'_>) -> Vec<String> {
    let Some(stands) = standing(bench, sketch) else { return vec!["no polygon".to_owned()] };
    let mut faults = Vec::new();
    let n = want.sides;
    let half = core::f64::consts::PI / f64::from(u32::try_from(n).unwrap_or(1));
    if stands.on_circle != want.way.on_circle {
        faults.push(format!("stands {:?} on its circle", stands.on_circle));
    }
    if stands.corners.len() != n {
        faults.push(format!("{} corners", stands.corners.len()));
        return faults;
    }
    if (stands.radius - want.radius).abs() > NEAR {
        faults.push(format!("the circle is {:.6}, wanted {:.6}", stands.radius, want.radius));
    }
    let corner_reach = match want.way.on_circle {
        OnCircle::Corners => want.radius,
        OnCircle::Sides => want.radius / half.cos(),
    };
    let apothem = corner_reach * half.cos();
    for (k, corner) in stands.corners.iter().enumerate() {
        let next = stands.corners[(k + 1) % n];
        let reach = corner.distance(stands.centre);
        if (reach - corner_reach).abs() > NEAR {
            faults.push(format!("corner {k} stands {reach:.6} from the centre, wanted {corner_reach:.6}"));
        }
        let off = qymcad_curve2::Segment2 { from: *corner, to: next }.line_distance(stands.centre);
        if (off - apothem).abs() > NEAR {
            faults.push(format!("side {k} stands {off:.6} from the centre, wanted {apothem:.6}"));
        }
    }
    if let Some(click) = want.click {
        let through = match want.way.on_circle {
            OnCircle::Corners => stands.corners.iter().any(|c| c.distance(click) < NEAR),
            OnCircle::Sides => {
                (0..n).any(|k| stands.corners[k].lerp(stands.corners[(k + 1) % n], 0.5).distance(click) < NEAR)
            }
        };
        if !through {
            faults.push(format!("does not pass through the click {click:?} as {:?}", want.way.on_circle));
        }
    }
    let arguing = bench.doc(|doc| doc.sketch(sketch).cloned()).map_or(0, |rec| {
        let view = bench.session.read();
        let trials = view.trials();
        match sketch_standings(&rec, &view.state().evaluation, &trials) {
            SketchStandings::Judged(standings) => {
                standings.iter().filter(|of| of.standing != ConstraintStanding::Holds).count()
            }
            SketchStandings::Unjudged => usize::MAX,
        }
    });
    if arguing != 0 {
        faults.push(format!("{arguing} constraints argue or repeat"));
    }
    faults
}

/// What a polygon must stand as.
struct Want<'w> {
    /// The way it was drawn.
    way: &'w Way,
    /// Its sides.
    sides: usize,
    /// The radius of its circle.
    radius: f64,
    /// A place it passes through as drawn.
    click: Option<Point2>,
}

#[test]
fn a_polygon_stands_on_its_circle_by_its_corners_or_its_sides_as_drawn_sized_recounted_and_switched() {
    let ways = [
        Way { fit: PolygonFit::Inscribed, on_circle: OnCircle::Corners },
        Way { fit: PolygonFit::Circumscribed, on_circle: OnCircle::Sides },
    ];
    let mut faults = Vec::new();
    for way in &ways {
        for sides in [3_usize, 4, 5, 6, 8] {
            let name = format!("{:?} {sides}", way.fit);
            let mut bench = Bench::new(&format!("polygon-{:?}-{sides}", way.fit));
            let sketch = bench.sketch();
            let click = CENTRE + Vec2 { x: REACH, y: 0.0 };
            let count = f64::from(u32::try_from(sides).unwrap_or(0));
            let shape = Shape::Polygon(PolygonBy {
                first: Spot::At(CENTRE),
                second: click,
                sides: ValueInput::Literal(count),
                fit: way.fit,
            });
            let _made = bench.draw(sketch, shape);
            // the click is a corner of an inscribed polygon and the middle of a side of a circumscribed one: either
            // way it stands on the circle
            let mut want = Want { way, sides, radius: REACH, click: Some(click) };
            faults.extend(faults_of(&bench, sketch, &want).into_iter().map(|f| format!("{name} drawn: {f}")));
            let Some(dimension) = radius_dimension(&bench, sketch) else {
                faults.push(format!("{name}: no dimension holds its radius"));
                continue;
            };
            let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
                key: ValueKey::Dimension(dimension),
                input: ValueInput::Literal(20.0),
            })));
            want.radius = 20.0;
            want.click = None;
            faults.extend(faults_of(&bench, sketch, &want).into_iter().map(|f| format!("{name} radius 20: {f}")));
            let Some(figure) = figure_of(&bench, sketch) else { continue };
            let _recounted = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
                key: ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::PolygonSides(figure) }),
                input: ValueInput::Literal(count + 1.0),
            })));
            want.sides = sides + 1;
            faults.extend(faults_of(&bench, sketch, &want).into_iter().map(|f| format!("{name} recounted: {f}")));
            // the other way asked of the polygon laid: the circle and its radius stay, the polygon stands on it the
            // other way
            let other = ways.iter().find(|o| o.fit != way.fit).unwrap_or(way);
            let size = FigureSize::PolygonWay { on_circle: other.on_circle };
            let _switched = bench.run(&OpRequest::Sketch(SketchOp::SetFigure(SetFigure {
                sketch,
                figure,
                size,
                references: Vec::new(),
            })));
            want.way = other;
            faults.extend(faults_of(&bench, sketch, &want).into_iter().map(|f| format!("{name} switched: {f}")));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
