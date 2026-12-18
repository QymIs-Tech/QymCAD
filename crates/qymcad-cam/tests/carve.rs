//! THE CUTS OF A CONE BY ITS FLANKS, read from their records: a V-carving of a square of 20 on a part goes down to its
//! bottom only where the square is wider than the cone there, rises to the top at its corners and cuts nothing out of
//! the square; a chamfer of the square runs its point at the depth the width and the offset of the point ask, off the
//! edges on the side asked by what the flat of the point and the offset widen it; a cutter that is no cone is refused
//! by both, with the words of the cutter.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, chain, path_by, places, set_up};
use qymcad_cam::{
    CamRefusal, CamTool, ChamferRecord, ContourSide, EngraveRecord, FIRST_CARVE_DEPTH, HeightAt, HeightFrom,
    OperationKind, PathOf, SetupSide,
};
use qymcad_curve2::{Bulge, Closure, Contour};
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_phrase::Said;
use qymcad_toolpath::{InputRefusal, RunKind};

/// The side of the square the chains of [`chain`] draw, mm.
const SIDE: f64 = 20.0;

/// The square of [`chain`] as a contour, to measure the cuts against.
fn square() -> Contour<usize> {
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: SIDE, y: 0.0 },
        Point2 { x: SIDE, y: SIDE },
        Point2 { x: 0.0, y: SIDE },
    ];
    let vertices: Vec<Bulge> = corners.iter().map(|&at| Bulge { at, bulge: 0.0 }).collect();
    Contour::of_bulges(&vertices, Closure::Closed).expect("a square")
}

fn flat(p: Point3) -> Point2 {
    Point2 { x: p.x, y: p.y }
}

/// The path of `kind` cut by `tool` on the one part set up from its top.
fn path_of(kind: &OperationKind, tool: &CamTool) -> Result<PathOf, CamRefusal> {
    let held = set_up(1);
    path_by(&held, Cut { side: SetupSide::Top, kind, tool })
}

/// How much deeper the point of a cone stands for every mm wider, of the whole angle `included` in radians.
fn rise(included: f64) -> f64 {
    1.0 / (included / 2.0).tan()
}

#[test]
fn a_v_carving_of_a_square_goes_down_to_its_bottom_inside_and_up_to_the_top_at_its_corners() {
    let held = set_up(1);
    let tool = CamTool::fresh_v_bit();
    for depth in [0.5, 1.5, FIRST_CARVE_DEPTH] {
        let mut record = EngraveRecord::carving(chain(held.parts[0], 4));
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-depth) };
        record.step_down = Length::mm(depth);
        let path = path_of(&OperationKind::VCarve(record), &tool).expect("a V-carving");
        let cuts = places(&path, RunKind::Cut);
        assert!(!cuts.is_empty(), "{depth}: nothing carved");
        let outline = square();
        let widest = depth / rise(core::f64::consts::FRAC_PI_3);
        for p in &cuts {
            assert!(p.z <= tol::WELD.mm && p.z >= -depth - tol::WELD.mm, "{depth}: a cut at {p:?} out of the depth");
            let wall = outline.distance_to(flat(*p)).expect("a square with sides");
            assert!(outline.contains(flat(*p)) || wall <= tol::WELD.mm, "{depth}: a cut at {p:?} out of the square");
            // the cone at the top reaches no further than the wall
            let reach = -p.z / rise(core::f64::consts::FRAC_PI_3);
            assert!(reach <= wall + 0.02, "{depth}: the cone at {p:?} reaches {reach} past a wall {wall} off");
        }
        let lowest = cuts.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        assert!((lowest + depth).abs() <= tol::WELD.mm, "{depth}: the bottom at {lowest}");
        let middle = Point2 { x: SIDE / 2.0, y: SIDE / 2.0 };
        let reached = cuts.iter().any(|p| flat(*p).distance(middle) <= widest && (p.z + depth).abs() <= tol::WELD.mm);
        assert!(reached, "{depth}: the floor in the middle not cleared");
        let cornered = cuts.iter().any(|p| flat(*p).distance(Point2 { x: 0.0, y: 0.0 }) < 0.02 && p.z > -0.03);
        assert!(cornered, "{depth}: the corner not cut up to its point");
    }
}

#[test]
fn a_chamfer_runs_its_point_at_its_depth_off_the_edges_on_the_side_asked() {
    let held = set_up(1);
    let tool = CamTool::fresh_chamfer();
    for side in [ContourSide::Outside, ContourSide::Inside] {
        for width in [0.5, 1.0, 2.0] {
            for tip_offset in [0.0, 0.5] {
                let record = ChamferRecord {
                    side,
                    width: Length::mm(width),
                    tip_offset: Length::mm(tip_offset),
                    ..ChamferRecord::of(vec![chain(held.parts[0], 4)])
                };
                let what = format!("{side:?}, {width} wide, the point {tip_offset} under");
                let path = match path_of(&OperationKind::Chamfer(record), &tool) {
                    Ok(path) => path,
                    Err(refusal) => panic!("{what}: refused {refusal:?}"),
                };
                // the fresh chamfer mill is of 90 deg and a sharp point: one mm deeper for every mm wider
                let depth = width + tip_offset;
                let off = tip_offset;
                let cuts = places(&path, RunKind::Cut);
                assert!(!cuts.is_empty(), "{what}: nothing cut");
                for p in cuts {
                    assert!((p.z + depth).abs() <= tol::WELD.mm, "{what}: a cut at {} not at {}", p.z, -depth);
                    let gap = square().distance_to(flat(p)).expect("a square with sides");
                    assert!((gap - off).abs() <= 0.01, "{what}: a cut {gap} off the edge, not {off}");
                    if off > tol::WELD.mm {
                        let inside = square().contains(flat(p));
                        assert_eq!(inside, side == ContourSide::Inside, "{what}: a cut at {p:?} on the other side");
                    }
                }
            }
        }
    }
}

#[test]
fn a_cutter_that_is_no_cone_is_refused_by_a_v_carving_and_by_a_chamfer() {
    let held = set_up(1);
    let mill = CamTool::fresh_end_mill();
    let kinds = [
        OperationKind::VCarve(EngraveRecord::carving(chain(held.parts[0], 4))),
        OperationKind::Chamfer(ChamferRecord::of(vec![chain(held.parts[0], 4)])),
    ];
    for kind in kinds {
        match path_of(&kind, &mill) {
            Ok(_) => panic!("{kind:?}: cut by an end mill"),
            Err(refusal) => {
                assert!(
                    matches!(refusal, CamRefusal::Value { value: InputRefusal::NotCone }),
                    "{kind:?}: refused as {refusal:?}"
                );
                assert_eq!(refusal.phrase().key.text(), "toolpath-not-cone", "{kind:?}: said by another key");
            }
        }
    }
}

/// A square of `side` from the origin, drawn as the run of the chain of the part of `held`.
fn small_square(held: &common::SetUp, side: f64) -> qymcad_cam::CurvesTaken {
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: side, y: 0.0 },
        Point2 { x: side, y: side },
        Point2 { x: 0.0, y: side },
    ];
    let curves = (0..4)
        .map(|k| qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from: c[k], to: c[(k + 1) % 4] }))
        .collect();
    qymcad_cam::CurvesTaken { runs: vec![qymcad_cam::CurveRun { curves }], ..chain(held.parts[0], 4) }
}

#[test]
fn a_chamfer_inside_an_outline_narrower_than_its_cutter_is_cut_and_one_its_point_does_not_fit_is_refused_in_words() {
    let held = set_up(1);
    let tool = CamTool::fresh_chamfer();
    let inside = |side: f64| {
        let record = ChamferRecord {
            side: ContourSide::Inside,
            width: Length::mm(0.5),
            tip_offset: Length::mm(0.5),
            ..ChamferRecord::of(vec![small_square(&held, side)])
        };
        path_of(&OperationKind::Chamfer(record), &tool)
    };
    // the fresh chamfer mill is 6 mm across; its point stands 0.5 mm off the edges
    let cut = inside(4.0).expect("a square of 4 inside");
    assert!(!places(&cut, RunKind::Cut).is_empty(), "a square of 4: nothing cut");
    match inside(0.8) {
        Ok(_) => panic!("a square of 0.8 cut with the point 0.5 off its edges"),
        Err(refusal) => {
            assert!(matches!(refusal, CamRefusal::ChamferPastOutline { .. }), "refused as {refusal:?}");
            assert_eq!(refusal.phrase().key.text(), "cam-chamfer-past-outline");
        }
    }
}
