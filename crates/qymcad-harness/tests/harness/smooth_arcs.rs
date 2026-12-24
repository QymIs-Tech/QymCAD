//! THE ARCS THE VIEW DRAWS OVER THE MODEL ARE ROUND ON THE SCREEN NEAR AND FAR: those of the paths of the Machining and
//! the one of the range of a joint, each laid by the view at 1 and at 200 points a millimetre.

use std::sync::Arc;

use qymcad::harness::ViewSeen;
use qymcad_curve2::Curve;
use qymcad_harness::Fixture;
use qymcad_math::{Placement, Point2};
use qymcad_phrase::key;
use qymcad_raster::{
    LaidMark, LayAsk, MarksAsked, Overlay, OverlayList, OverlayRole, RisenCurve, SmoothLine, SmoothPiece, Space,
};
use qymcad_tool::{FieldKey, Lit, SwitchIs, SwitchKey, code};
use qymcad_view::{Camera, Projection, Scale, ScreenPoint, StandardView, orbit_of};

use crate::asm_rules::{joint, reopen_joint};
use crate::assembly::{FIRST_TOP, SECOND_TOP};

/// The scales an arc is looked at, points a millimetre.
const ZOOMS: [f64; 2] = [1.0, 200.0];

/// What is wrong with the arcs of `overlay` as the view lays them from above at each of [`ZOOMS`], each arc alone; how
/// many arcs were looked at is counted in `seen_arcs`. The sheets of the overlay lie level.
fn strayed(overlay: &Overlay, seen: &ViewSeen, seen_arcs: &mut usize) -> Vec<String> {
    let Overlay::Curves { space, line, role, stroke } = overlay else { return Vec::new() };
    let mut faults = Vec::new();
    for piece in line.pieces() {
        let SmoothPiece::Along(RisenCurve { sheet, curve: Curve::Round(round), .. }) = piece else { continue };
        *seen_arcs += 1;
        let stands = if let Space::Sheet(under) = space { *under } else { *sheet };
        assert!(stands.normal().get().z.abs() > 0.999, "GUARD: the arc lies level: {stands:?}");
        let on = |at: Point2| stands.lift(at);
        let alone = Overlay::Curves {
            space: *space,
            line: Arc::new(SmoothLine::new(vec![piece.clone()])),
            role: *role,
            stroke: *stroke,
        };
        let overlays = OverlayList::new().with(alone);
        for zoom in ZOOMS {
            let camera = Camera {
                frame: Placement::IDENTITY,
                orbit: orbit_of(StandardView::Top),
                target: on(Curve::Round(*round).at(0.5)),
                scale: Scale::px_per_mm(zoom),
                projection: Projection::Ortho,
                ..seen.camera
            };
            let laid = qymcad_raster::lay_overlays(&LayAsk {
                overlays: &overlays,
                scene: &seen.scene,
                camera: &camera,
                palette: &qymcad_scheme::dark(),
                px_per_point: 1.0,
                marks: MarksAsked::All,
            });
            let middle = camera.project(on(round.centre)).screen;
            let halfway = |mark: &LaidMark| match mark {
                LaidMark::Line(line) => Some(ScreenPoint {
                    x: f64::midpoint(line.from.at.x, line.to.at.x),
                    y: f64::midpoint(line.from.at.y, line.to.at.y),
                }),
                LaidMark::Fill(_) | LaidMark::Disc(_) | LaidMark::Text(_) => None,
            };
            let stray = laid
                .marks
                .iter()
                .filter_map(halfway)
                .map(|at| (at.distance(middle) - round.radius * zoom).abs())
                .fold(0.0, f64::max);
            if laid.marks.is_empty() || stray >= 1.0 {
                let pieces = laid.marks.len();
                faults.push(format!("{role:?} of radius {} at {zoom}: {pieces} pieces, {stray:.2} off", round.radius));
            }
        }
    }
    faults
}

/// Reported behaviour: the arcs of a path were drawn with corners seen near.
#[test]
fn the_arcs_of_the_paths_are_round_near_and_far() {
    let mut driver = crate::machining_tree::two_operations("smooth-arcs-paths");
    let seen = driver.view().expect("the view");
    let runs = crate::machining_tree::runs_of_paths(driver.harness().marks_laid_over());
    driver.quit();
    let mut arcs = 0;
    let faults: Vec<String> = runs.iter().flat_map(|run| strayed(run, &seen, &mut arcs)).collect();
    assert!(arcs > 0, "GUARD: no path shown has an arc");
    assert!(faults.is_empty(), "{arcs} arcs: {faults:#?}");
}

/// Reported behaviour: the arc of the range of a joint was drawn with corners seen near.
#[test]
fn the_arc_of_the_range_of_a_joint_is_round_near_and_far() {
    let mut driver = crate::start("smooth-arcs-joint");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("revolute"), [FIRST_TOP, SECOND_TOP], &[]);
    reopen_joint(&mut driver);
    driver.press(key!("box-limits")).expect("the title of the limits pressed");
    driver.settle().expect("the program comes to rest");
    let upper = SwitchIs { key: SwitchKey::of(code!("max1-on")), is: Lit::On };
    driver.set_switch(&upper).expect("the upper limit switched on");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("max1")), "90").expect("the limit typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("the joint is put down");
    driver.settle().expect("the program comes to rest");
    reopen_joint(&mut driver);
    driver.settle().expect("the program comes to rest");
    let seen = driver.view().expect("the view");
    let marks = crate::held_overlays(&mut driver);
    driver.quit();
    let mut arcs = 0;
    let measured = |mark: &&Overlay| matches!(mark, Overlay::Curves { role: OverlayRole::Measure, .. });
    let faults: Vec<String> = marks.iter().filter(measured).flat_map(|mark| strayed(mark, &seen, &mut arcs)).collect();
    assert_eq!(arcs, 1, "GUARD: the range of the turn is drawn by one arc");
    assert!(faults.is_empty(), "{faults:#?}");
}
