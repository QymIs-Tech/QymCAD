//! A TRIM MOVES NOTHING AND LEAVES NO TIE TOO MANY, whatever is cut and in whatever order: after every cut each curve
//! left lies on the curves the drawing began with, every point left stands where it stood, and every constraint holds
//! something. Reported behaviour: a closed spline, a circle and a rectangle crossing one another, Trim led among them
//! with the button held - the more was cut, the more yellow ties stood in the drawing, and it slid apart.

use std::f64::consts::PI;

use proptest::prelude::*;
use qymcad_curve2::{Curve, Span};
use qymcad_doc::{EntityRec, Id, SketchPointRec, SketchRec, SplineEnds, UndoOutcome};
use qymcad_math::Point2;
use qymcad_math::work::{WorkKind, counted};
use qymcad_ops::{
    ConstraintStanding, OpRequest, RectBy, Shape, SketchOp, SketchStandings, SplineBy, Spot, TrimPath, sketch_standings,
};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::Bench;
use crate::kit::{Leg, circle, line, trim};

/// How far a curve or a point left may stand from where the drawing had it, mm.
const STILL: f64 = 1e-6;

/// A drawing, the curves it began with and its sketch.
struct Drawing {
    bench: Bench,
    sketch: Id<SketchRec>,
    began: Vec<Curve>,
}

impl Drawing {
    fn of(name: &str, shapes: &[Shape]) -> Drawing {
        let mut bench = Bench::new(name);
        let sketch = bench.sketch();
        for shape in shapes {
            let _made = bench.draw(sketch, shape.clone());
        }
        let held = bench.sketch_held(sketch);
        let began = held.entities.iter().filter_map(|entity| held.curve(entity)).collect();
        Drawing { bench, sketch, began }
    }

    fn held(&self) -> SketchRec {
        self.bench.sketch_held(self.sketch)
    }

    /// The curve of the drawing passing nearest `near`.
    fn nearest(&self, near: Point2) -> Option<Id<EntityRec>> {
        let held = self.held();
        let off = |entity: &EntityRec| held.curve(entity).map(|curve| curve.nearest(near).point.distance(near));
        held.entities
            .iter()
            .filter_map(|entity| Some(Near { entity: entity.id, off: off(entity)? }))
            .min_by(|a, b| a.off.total_cmp(&b.off))
            .map(|near| near.entity)
    }

    /// What is wrong after a cut of the drawing `was`.
    fn faults(&self, was: &SketchRec) -> Vec<String> {
        let held = self.held();
        let mut faults = Vec::new();
        for entity in held.entities.iter() {
            let Some(curve) = held.curve(entity) else {
                faults.push(format!("{:?} has no curve", entity.id));
                continue;
            };
            let range = curve.range();
            let off = (0..=16)
                .map(|k| curve.at(range.from + (range.to - range.from) * f64::from(k) / 16.0))
                .map(|at| self.began.iter().map(|c| c.nearest(at).point.distance(at)).fold(f64::INFINITY, f64::min))
                .fold(0.0, f64::max);
            if off > STILL {
                faults.push(format!("a curve left stands {off:.6} off the drawing"));
            }
        }
        // the drawing has no point of its own but the points of its curves and what is tied to them
        let stands = |point: Id<SketchPointRec>| {
            held.entities.iter().any(|entity| entity.kind.points().contains(&point))
                || held.constraints.iter().any(|tie| tie.kind.ties_point(point))
                || held.frame.holds(point)
        };
        for point in held.points.iter().filter(|point| !stands(point.id)) {
            faults.push(format!("a point alone left at {:?}", point.at));
        }
        for point in was.points.iter() {
            let moved = held.points.get(point.id).map_or(0.0, |now| now.at.distance(point.at));
            if moved > STILL {
                faults.push(format!("the point at {:?} moved {moved:.6}", point.at));
            }
        }
        let read = self.bench.session.read();
        let trials = read.trials();
        match sketch_standings(&held, &read.state().evaluation, &trials) {
            SketchStandings::Judged(standings) => {
                for of in standings.iter().filter(|of| of.standing != ConstraintStanding::Holds) {
                    let kind = held.constraints.get(of.constraint).map(|c| c.kind.clone());
                    faults.push(format!("{:?}: {kind:?}", of.standing));
                }
            }
            SketchStandings::Unjudged => faults.push("the standings were not judged".to_owned()),
        }
        faults
    }

    /// Cuts at `near`, the curve nearest it, and answers what is wrong then; undone and redone, the drawing is the same.
    fn cut(&mut self, near: Point2) -> Vec<String> {
        let Some(entity) = self.nearest(near) else { return Vec::new() };
        let request = trim(self.sketch, entity, near);
        self.step(&request)
    }

    /// Runs `request` and answers what is wrong then.
    fn step(&mut self, request: &OpRequest) -> Vec<String> {
        let was = self.held();
        let outcome = self.bench.outcome(request);
        if !matches!(outcome, OpOutcome::Done { .. }) {
            return vec![format!("not cut: {outcome:?}")];
        }
        let mut faults = self.faults(&was);
        let cut = self.held();
        if !matches!(self.bench.session.undo(), UndoOutcome::Undone { .. }) || self.held() != was {
            faults.push("undone, the drawing is not as it was".to_owned());
        }
        if !matches!(self.bench.session.redo(), UndoOutcome::Redone { .. }) || self.held() != cut {
            faults.push("redone, the drawing is not as it was cut".to_owned());
        }
        faults
    }
}

impl Drawing {
    /// The trail `path` led with the button held, a place a frame, from where it first meets a curve; the steps of the
    /// solver each frame tried. The gesture is left open.
    fn led(&mut self, path: &[Point2]) -> Vec<u64> {
        let began = self.held();
        let mut open = false;
        let mut tried = Vec::new();
        for places in 2..=path.len() {
            let trail = &path[..places];
            if !open && !qymcad_ops::trail_crosses(&began, trail) {
                continue;
            }
            let request = SketchOp::PowerTrim(TrimPath { sketch: self.sketch, path: trail.to_vec() });
            let request = OpRequest::Sketch(request);
            let step = if open { GestureStep::Update(request) } else { GestureStep::Begin(request) };
            open = true;
            let frame = counted(|| self.bench.session.gesture(step));
            assert_eq!(frame.answer, OpOutcome::Pending, "the frame at place {places}");
            tried.push(frame.work.of(WorkKind::StepTried));
        }
        tried
    }

    /// The places of the points and the count of the ties, whatever their ids: what two drawings cut alike share.
    fn shape(&self) -> Cut {
        let held = self.held();
        let mut places: Vec<String> =
            held.points.iter().map(|point| format!("{:.6} {:.6}", point.at.x + 0.0, point.at.y + 0.0)).collect();
        places.sort();
        Cut { places, curves: held.entities.len(), ties: held.constraints.len() }
    }
}

/// What is left of a drawing: the places of its points, its curves and its ties by their number.
#[derive(Debug, PartialEq, Eq)]
struct Cut {
    places: Vec<String>,
    curves: usize,
    ties: usize,
}

/// A TRAIL LED ON CUTS ONLY WHAT IT NEWLY MEETS: led with the button held across twelve uprights held by a level, two
/// places between each pair, the frames that meet no curve try no step of the solver, however many pieces the drag has
/// cut before them; the drag let go is one step, and leaves what the whole trail cut at once leaves. Reported
/// behaviour: the longer Trim was led with the button held, the slower it went.
#[test]
fn a_frame_of_a_trail_that_meets_nothing_new_solves_nothing_and_the_drag_ends_as_the_trail_cut_at_once() {
    let mut shapes = vec![
        line(Leg { from: Point2 { x: -5.0, y: 0.0 }, to: Point2 { x: 125.0, y: 0.0 } }),
        line(Leg { from: Point2 { x: -5.0, y: 20.0 }, to: Point2 { x: 125.0, y: 20.0 } }),
    ];
    shapes.extend((0..12_u32).map(|k| {
        line(Leg { from: Point2 { x: 10.0 * f64::from(k), y: 0.0 }, to: Point2 { x: 10.0 * f64::from(k), y: 30.0 } })
    }));
    // four places between each two uprights: one frame in four crosses the next of them
    let path: Vec<Point2> = (0..50_u32).map(|k| Point2 { x: 2.5f64.mul_add(f64::from(k), -4.0), y: 10.0 }).collect();
    let mut led = Drawing::of("trail-led", &shapes);
    let mut whole = Drawing::of("trail-whole", &shapes);
    let tried = led.led(&path);
    assert!(matches!(led.bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }), "the drag let go");
    let request = SketchOp::PowerTrim(TrimPath { sketch: whole.sketch, path });
    assert!(matches!(whole.bench.outcome(&OpRequest::Sketch(request)), OpOutcome::Done { .. }), "the trail at once");
    let idle = tried.iter().filter(|steps| **steps == 0).count();
    assert!(idle >= 30, "{idle} frames of {} tried no step of the solver: {tried:?}", tried.len());
    assert_eq!(led.shape(), whole.shape());
    assert!(matches!(led.bench.session.undo(), UndoOutcome::Undone { .. }), "the drag undone");
    assert_eq!(led.held().entities.len(), shapes.len(), "one press of undo gives the whole drawing back");
}

/// A curve and how far it stands from a click.
struct Near {
    entity: Id<EntityRec>,
    off: f64,
}

fn ring(nodes: Vec<Point2>) -> Shape {
    Shape::Spline(SplineBy { nodes: nodes.into_iter().map(Spot::At).collect(), ends: SplineEnds::Closed })
}

/// A drawing cut at places one after another, by its name.
struct Case {
    name: &'static str,
    shapes: Vec<Shape>,
    cuts: Vec<Point2>,
}

#[test]
fn a_corner_shared_by_two_curves_trimmed_at_one_crossing_keeps_each_tie_that_holds() {
    let rect = |first: Point2, opposite: Point2| Shape::Rect(RectBy::Corners { first: Spot::At(first), opposite });
    let square_ring = || {
        ring(vec![
            Point2 { x: -20.0, y: -15.0 },
            Point2 { x: 20.0, y: -15.0 },
            Point2 { x: 20.0, y: 15.0 },
            Point2 { x: -20.0, y: 15.0 },
        ])
    };
    let cases = [
        Case {
            name: "a notch of a circle in a line",
            shapes: vec![
                circle(Point2 { x: 3.0, y: 0.0 }, 10.0),
                line(Leg { from: Point2 { x: -30.0, y: 2.0 }, to: Point2 { x: 30.0, y: 2.0 } }),
            ],
            cuts: vec![Point2 { x: 3.0, y: 10.0 }, Point2 { x: 3.0, y: 2.0 }],
        },
        Case {
            name: "a notch, the line first",
            shapes: vec![
                circle(Point2 { x: 3.0, y: 0.0 }, 10.0),
                line(Leg { from: Point2 { x: -30.0, y: 2.0 }, to: Point2 { x: 30.0, y: 2.0 } }),
            ],
            cuts: vec![Point2 { x: 3.0, y: 2.0 }, Point2 { x: 3.0, y: 10.0 }],
        },
        Case {
            name: "the corner of a rectangle in a circle",
            shapes: vec![
                rect(Point2 { x: 2.0, y: 3.0 }, Point2 { x: 42.0, y: 33.0 }),
                circle(Point2 { x: 2.0, y: 3.0 }, 10.0),
            ],
            cuts: vec![Point2 { x: 7.0, y: 3.0 }, Point2 { x: 2.0, y: 8.0 }],
        },
        Case {
            name: "a closed spline cut twice, circles standing on it",
            shapes: vec![
                square_ring(),
                circle(Point2 { x: 21.0, y: 14.0 }, 5.0),
                circle(Point2 { x: -22.0, y: -14.0 }, 5.0),
            ],
            cuts: vec![
                Point2 { x: 20.0, y: 15.0 },
                Point2 { x: -20.0, y: -15.0 },
                Point2 { x: 25.0, y: 17.0 },
                Point2 { x: -26.0, y: -17.0 },
            ],
        },
        Case {
            name: "a side parted in two, its far piece cut back to a point tied to the near one",
            shapes: vec![
                ring((0..5_u32).map(|k| Polar { angle: 0.4 * PI * f64::from(k), far: 12.0 }.place()).collect()),
                circle(Point2 { x: -2.0, y: 2.7 }, 17.6),
                rect(Point2 { x: -25.0, y: -10.0 }, Point2 { x: 11.5, y: 26.0 }),
            ],
            cuts: vec![
                Point2 { x: 0.0, y: 26.0 },
                Point2 { x: 13.5, y: -5.6 },
                Point2 { x: 11.5, y: -2.6 },
                Point2 { x: 11.5, y: 17.4 },
            ],
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut drawing = Drawing::of(&format!("trims-any-{}", case.name), &case.shapes);
        for cut in case.cuts {
            faults.extend(drawing.cut(cut).into_iter().map(|fault| format!("{} at {cut:?}: {fault}", case.name)));
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A place by its angle about the middle of the sheet and how far from it.
struct Polar {
    angle: f64,
    far: f64,
}

impl Polar {
    fn place(&self) -> Point2 {
        Point2 { x: self.far * self.angle.cos(), y: self.far * self.angle.sin() }
    }
}

/// A closed spline round the middle of the sheet, a circle and a rectangle across it.
fn crossing_shapes() -> impl Strategy<Value = Vec<Shape>> {
    let nodes = prop::collection::vec(12.0..26.0_f64, 5..8);
    let round = [-14.0..14.0_f64, -14.0..14.0_f64, 9.0..18.0_f64];
    let corner = [-30.0..-6.0_f64, -30.0..-6.0_f64, 18.0..40.0_f64, 18.0..40.0_f64];
    [nodes.boxed(), round.prop_map(Vec::from).boxed(), corner.prop_map(Vec::from).boxed()].prop_map(|sizes| {
        let [nodes, round, corner] = sizes;
        let share = std::f64::consts::TAU / f64::from(u32::try_from(nodes.len()).unwrap_or(1));
        vec![
            ring((0_u32..).zip(nodes).map(|(k, far)| Polar { angle: share * f64::from(k), far }.place()).collect()),
            circle(Point2 { x: round[0], y: round[1] }, round[2]),
            Shape::Rect(RectBy::Corners {
                first: Spot::At(Point2 { x: corner[0], y: corner[1] }),
                opposite: Point2 { x: corner[0] + corner[2], y: corner[1] + corner[3] },
            }),
        ]
    })
}

/// A place on a curve of the drawing as it stands: the curve, and the share of it.
#[derive(Clone, Debug)]
struct Click {
    curve: prop::sample::Index,
    share: f64,
}

fn click() -> impl Strategy<Value = Click> {
    any::<prop::sample::Index>().prop_flat_map(|curve| (0.02..0.98_f64).prop_map(move |share| Click { curve, share }))
}

/// How many drawings are cut: each takes about a second on a debug build.
const DRAWINGS: u32 = 24;

proptest! {
    #![proptest_config(ProptestConfig { cases: DRAWINGS, max_shrink_iters: 60, ..ProptestConfig::default() })]

    #[test]
    fn a_trim_in_any_order_moves_nothing_and_leaves_no_tie_too_many(
        shapes in crossing_shapes(),
        clicks in prop::collection::vec(click(), 1..9),
    ) {
        let mut drawing = Drawing::of("trims-in-any-order", &shapes);
        for click in clicks {
            let held = drawing.held();
            let left: Vec<&EntityRec> = held.entities.iter().collect();
            if left.is_empty() {
                break;
            }
            let entity = left[click.curve.index(left.len())];
            let Some(curve) = held.curve(entity) else { continue };
            let Span { from, to } = curve.range();
            let near = curve.at(from + (to - from) * click.share);
            let request = trim(drawing.sketch, entity.id, near);
            let faults = drawing.step(&request);
            prop_assert!(faults.is_empty(), "{near:?}: {faults:#?}");
        }
    }

    #[test]
    fn a_trail_led_across_a_drawing_moves_nothing_and_leaves_no_tie_too_many(
        shapes in crossing_shapes(),
        ways in prop::collection::vec([-32.0..32.0_f64, -32.0..32.0_f64], 2..8),
    ) {
        let mut drawing = Drawing::of("trims-along-a-trail", &shapes);
        let path: Vec<Point2> = ways.into_iter().map(|[x, y]| Point2 { x, y }).collect();
        let request = OpRequest::Sketch(SketchOp::PowerTrim(TrimPath { sketch: drawing.sketch, path: path.clone() }));
        if qymcad_ops::trail_crosses(&drawing.held(), &path) {
            let faults = drawing.step(&request);
            prop_assert!(faults.is_empty(), "{path:?}: {faults:#?}");
            let mut led = Drawing::of("trims-along-a-trail-led", &shapes);
            let _tried = led.led(&path);
            let done = matches!(led.bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. });
            prop_assert!(done, "the drag let go");
            prop_assert_eq!(led.shape(), drawing.shape());
        }
    }
}
