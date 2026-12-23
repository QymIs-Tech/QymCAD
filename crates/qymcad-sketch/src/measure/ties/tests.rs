//! EVERY CONSTRAINT ON EVERY PAIR OF KINDS OF GEOMETRY: a point, a line, a circle, an arc, an ellipse and a spline,
//! two of each in one sketch, and each constraint of the bar picked on every pair of them. A pair the constraint ties
//! makes its constraints at once; a pair it never ties is refused at the second pick, never left waiting with nothing
//! said. A level or an upright ties any of points, lines and ellipses. Equal ties lines by their lengths and circles
//! and arcs by their radii; concentric circles, arcs, ellipses and one point; tangent any two curves but two lines;
//! parallel and square lines and the axes of ellipses; a midpoint a point and a line or an arc; a coincidence a point
//! with a point or a curve; a fix anything; collinear lines. Reported behaviour: the constraints worked on lines only,
//! equal could not be laid on circles.

use qymcad_doc::{
    ArcPoints, ArriveTangent, AutoName, BasePlane, EllipseFrame, EllipseValues, EntityKind, EntityRec, EntityUse,
    FrameShift, Id, IdAlloc, LeaveTangent, LinePoints, Name, NameKind, SketchFrame, SketchPlane, SketchPointRec,
    SketchRec, SplineEnds, SplineNode, Store, StoreEdit, Turning,
};
use qymcad_math::{Length, Point2};

use super::super::shared::{Held, Sheet};
use super::{could_take, ties};
use crate::names::ConstraintChoice;

/// A kind of geometry a pick takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Point,
    Line,
    Circle,
    Arc,
    Ellipse,
    Spline,
    /// The upright line the symmetries stand about.
    Axis,
}

/// Every kind, in the order of the table.
const KINDS: [Kind; 6] = [Kind::Point, Kind::Line, Kind::Circle, Kind::Arc, Kind::Ellipse, Kind::Spline];

/// A curve of the probe's sketch and its kind.
#[derive(Clone, Copy)]
struct Curve {
    kind: Kind,
    id: Id<EntityRec>,
}

/// A curve to lay and its kind.
struct Drawn {
    kind: Kind,
    entity: EntityKind,
}

/// The sketch of the probe: two of each kind, each pair apart from the others, and the ids of what is picked.
struct Laid {
    sketch: SketchRec,
    points: [Id<SketchPointRec>; 2],
    curves: Vec<Curve>,
}

/// The sketch holding two of each kind.
fn laid() -> Laid {
    let mut ids = IdAlloc::past(1, None);
    let mut points = Store::default();
    let mut point = |at: Point2| {
        let id = ids.fresh();
        StoreEdit::over(&mut points).insert(SketchPointRec::drawn(id, at)).expect("a point");
        id
    };
    let p = |x: f64, y: f64| Point2 { x, y };
    let frame = SketchFrame {
        anchor: point(p(0.0, 0.0)),
        origin: point(p(0.0, 0.0)),
        x_guide: point(p(1.0, 0.0)),
        y_guide: point(p(0.0, 1.0)),
        shift: FrameShift::Projected,
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let alone = [point(p(-50.0, -50.0)), point(p(-40.0, -55.0))];
    let mut drawn: Vec<Drawn> = Vec::new();
    for k in 0..2 {
        let dx = 100.0 * f64::from(k);
        drawn.push(Drawn {
            kind: Kind::Line,
            entity: EntityKind::Line(LinePoints { start: point(p(dx, 0.0)), end: point(p(dx + 30.0, 7.0)) }),
        });
        drawn.push(Drawn {
            kind: Kind::Circle,
            entity: EntityKind::Circle { centre: point(p(dx, 40.0)), radius: Length::mm(5.0 + 2.0 * f64::from(k)) },
        });
        drawn.push(Drawn {
            kind: Kind::Arc,
            entity: EntityKind::Arc(ArcPoints {
                centre: point(p(dx, 80.0)),
                start: point(p(dx + 10.0, 80.0)),
                end: point(p(dx, 90.0)),
                turning: Turning::CounterClockwise,
            }),
        });
        drawn.push(Drawn {
            kind: Kind::Ellipse,
            entity: EntityKind::Ellipse {
                frame: EllipseFrame {
                    centre: point(p(dx, 120.0)),
                    major: point(p(dx + 20.0, 120.0)),
                    minor: point(p(dx, 130.0)),
                },
                span: None,
                values: Box::new(EllipseValues { width: None, height: None, turn: None }),
            },
        });
        let node = |at: Point2, point: &mut dyn FnMut(Point2) -> Id<SketchPointRec>| SplineNode {
            point: point(at),
            arrive: ArriveTangent::Automatic,
            leave: LeaveTangent::AsArrived,
        };
        let nodes = vec![
            node(p(dx, 160.0), &mut point),
            node(p(dx + 10.0, 170.0), &mut point),
            node(p(dx + 20.0, 160.0), &mut point),
        ];
        drawn.push(Drawn { kind: Kind::Spline, entity: EntityKind::Spline { nodes, ends: SplineEnds::Open } });
    }
    // the axis of the symmetries: an upright line apart from the rest
    let axis = EntityKind::Line(LinePoints { start: point(p(-80.0, -20.0)), end: point(p(-80.0, 200.0)) });
    drawn.push(Drawn { kind: Kind::Axis, entity: axis });
    let mut entities = Store::default();
    let mut curves = Vec::new();
    for curve in drawn {
        let id = ids.fresh();
        StoreEdit::over(&mut entities)
            .insert(EntityRec { id, kind: curve.entity, usage: EntityUse::Geometry })
            .expect("a curve");
        curves.push(Curve { kind: curve.kind, id });
    }
    let sketch = SketchRec {
        id: ids.fresh(),
        name: Name::Auto(AutoName { kind: NameKind::Sketch, ordinal: 1 }),
        plane: SketchPlane::World(BasePlane::Xy),
        frame,
        source: None,
        points,
        entities,
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: qymcad_doc::RememberedRegions::default(),
    };
    Laid { sketch, points: alone, curves }
}

/// The two picks of `kind` the sketch holds, as the tool holds them.
fn picks_of(laid: &Laid, kind: Kind) -> [Held; 2] {
    let sheet = Sheet::of(&laid.sketch);
    if kind == Kind::Point {
        return laid.points.map(Held::Point);
    }
    let of: Vec<Held> = laid.curves.iter().filter(|c| c.kind == kind).filter_map(|c| sheet.curve(c.id)).collect();
    [of[0], of[1]]
}

/// Whether `choice` ties a pick of each kind of `pair`, the way a sketch tool of pro-CAD ties them.
fn ties_pair(choice: ConstraintChoice, pair: [Kind; 2]) -> bool {
    let [first, second] = pair;
    let both = |a: &[Kind], b: &[Kind]| {
        (a.contains(&first) && b.contains(&second)) || (a.contains(&second) && b.contains(&first))
    };
    let curves = [Kind::Line, Kind::Circle, Kind::Arc, Kind::Ellipse, Kind::Spline];
    let rounds = [Kind::Circle, Kind::Arc];
    let centred = [Kind::Circle, Kind::Arc, Kind::Ellipse];
    match choice {
        ConstraintChoice::Coincident => both(&[Kind::Point], &[Kind::Point]) || both(&[Kind::Point], &curves),
        ConstraintChoice::Fix => true,
        // every line picked levelled, else the axis of every ellipse, else the points lined up, as the released tool
        ConstraintChoice::Horizontal | ConstraintChoice::Vertical => {
            let levelled = [Kind::Point, Kind::Line, Kind::Ellipse];
            both(&levelled, &levelled)
        }
        ConstraintChoice::Parallel | ConstraintChoice::Perpendicular => {
            both(&[Kind::Line, Kind::Ellipse], &[Kind::Line, Kind::Ellipse])
        }
        ConstraintChoice::Equal => both(&[Kind::Line], &[Kind::Line]) || both(&rounds, &rounds),
        ConstraintChoice::Collinear => both(&[Kind::Line], &[Kind::Line]),
        ConstraintChoice::Concentric => both(&centred, &centred) || both(&[Kind::Point], &centred),
        ConstraintChoice::Tangent => both(&curves, &curves) && !(first == Kind::Line && second == Kind::Line),
        ConstraintChoice::Midpoint => both(&[Kind::Point], &[Kind::Line, Kind::Arc]),
        ConstraintChoice::Symmetric => false,
    }
}

#[test]
fn every_constraint_ties_the_pairs_of_geometry_it_takes_and_refuses_the_rest_at_once() {
    let laid = laid();
    let sheet = Sheet::of(&laid.sketch);
    let mut faults = Vec::new();
    let pairs = (0..KINDS.len()).flat_map(|at| KINDS[at..].iter().map(move |second| [KINDS[at], *second]));
    for choice in ConstraintChoice::ALL.into_iter().filter(|c| *c != ConstraintChoice::Symmetric) {
        for [first, second] in pairs.clone() {
            let one = picks_of(&laid, first);
            let other = picks_of(&laid, second);
            let picks = if first == second { one.to_vec() } else { vec![one[0], other[0]] };
            // a pick the tool refuses at its click never reaches the constraints (`ConstrainTool::hit`)
            let made = could_take(choice, &picks)
                && ties(sheet, choice, &picks).is_some_and(|tied| !tied.constraints.is_empty());
            let wanted = ties_pair(choice, [first, second]);
            if made != wanted {
                faults.push(format!("{choice:?} on {first:?} and {second:?}: tied {made}, wanted {wanted}"));
            }
            if !wanted && could_take(choice, &picks) {
                faults.push(format!("{choice:?} on {first:?} and {second:?}: left waiting, not refused"));
            }
        }
    }
    assert!(faults.is_empty(), "{} of the pairs:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn two_points_two_lines_or_two_round_curves_are_made_symmetric_about_a_line_picked_last() {
    let laid = laid();
    let sheet = Sheet::of(&laid.sketch);
    let sheet_axis = laid.curves.iter().find(|c| c.kind == Kind::Axis).and_then(|c| sheet.curve(c.id));
    let axis = sheet_axis.expect("the axis line");
    let mut faults = Vec::new();
    for kind in [Kind::Point, Kind::Line, Kind::Circle, Kind::Arc] {
        let two = picks_of(&laid, kind);
        let made = ties(sheet, ConstraintChoice::Symmetric, &[two[0], two[1], axis]);
        if made.is_none_or(|tied| tied.constraints.is_empty()) {
            faults.push(format!("two of {kind:?} about a line laid nothing"));
        }
    }
    let ellipses = picks_of(&laid, Kind::Ellipse);
    if could_take(ConstraintChoice::Symmetric, &[ellipses[0]]) {
        faults.push("an ellipse is taken for a symmetry it never makes".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
