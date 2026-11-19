//! A fit takes in a model of any size and of any spread: parts standing far apart are framed whole and not as a speck,
//! a vertex that is not a number is passed over, a model or a sketch of 0.1 mm to 100 km is framed at a fair share and
//! the wheel zooms on from there; and the view holds after a far view - the whole document framed by the home view,
//! the wheel down to 100 mm over a part, a turn, a pan, a turn again - in both centres of turning and both
//! projections.

use qymcad_math::{Box3, Point3, Vec3};
use qymcad_settings::{Choice, OrbitAbout};
use qymcad_view::{
    Applied, Camera, CameraChange, OrbitCentre, Projection, Repaint, SHEET_MARGIN, SHEET_OPEN_SCALE, SPACE_MARGIN,
    ScreenPoint, ScreenRect, ScreenVec, StandardView, TURN_TIME, View, ViewState, ZoomHold, ZoomSteps,
};

use crate::kit::{finish_turn, in_front, screen_share};
use crate::moves::{camera_of, projections, sheet, space};

/// The share of the viewport a model framed right spans at least: the fit aims for 0.55 of the shorter side, and the
/// home view foreshortens it to about 0.3; a model framed by a wrong box measured 0.05.
const FILLED: f64 = 0.2;
/// One notch of a wheel, in its units.
const NOTCH: f64 = 120.0;

/// The box of a cylinder of radius 10 and height 20 standing on the XY plane, its axis through `at`.
fn cylinder_at(at: Point3) -> Box3 {
    let half = Vec3 { x: 10.0, y: 10.0, z: 0.0 };
    Box3::of_points([at - half, at + half + Vec3 { x: 0.0, y: 0.0, z: 20.0 }])
}

fn corners(bounds: Box3) -> Vec<Point3> {
    match bounds {
        Box3::Spanned(span) => span.corners().to_vec(),
        Box3::Empty => Vec::new(),
    }
}

/// The 3D view from the home view framed on `bounds`, as a document opens.
fn framed(projection: Projection, bounds: Box3) -> ViewState {
    let mut state = space(projection);
    state.apply(CameraChange::TurnTo { view: StandardView::Home, over: TURN_TIME });
    assert_eq!(finish_turn(&mut state), Repaint::FitWanted, "a turn to the home view asks for a fit");
    assert_eq!(state.apply(CameraChange::Fit { bounds, margin: SPACE_MARGIN, most: None }), Applied::Changed);
    state
}

/// How many corners of `bounds` land inside the viewport.
fn corners_inside(camera: &Camera, bounds: Box3) -> usize {
    corners(bounds).into_iter().filter(|p| camera.viewport.contains(camera.project(*p).screen)).count()
}

#[test]
fn parts_standing_far_apart_are_framed_whole_and_not_as_a_speck() {
    let mut faults = Vec::new();
    for away in [200.0, 2000.0] {
        let first = cylinder_at(Point3::ORIGIN);
        let second = cylinder_at(Point3 { x: away, y: 0.0, z: 0.0 });
        let state = framed(Projection::Ortho, first.union(second));
        let camera = camera_of(&state);
        for part in [first, second] {
            let inside = corners_inside(&camera, part);
            if inside < 8 {
                faults.push(format!("{away} mm apart: a part shows {inside} of its 8 corners"));
            }
        }
        let all: Vec<Point3> = corners(first).into_iter().chain(corners(second)).collect();
        let share = screen_share(&camera, &all);
        if share <= FILLED {
            faults.push(format!("{away} mm apart: the model spans {share} of the viewport"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_sketch_framed_with_the_part_that_owns_it_leaves_the_part_large() {
    // the part stands 200 mm along X, its sketch of 30 x 20 on its own XY plane travels with it
    let at = Point3 { x: 200.0, y: 0.0, z: 0.0 };
    let part = cylinder_at(at);
    let sketch = Box3::of_points([at, at + Vec3 { x: 30.0, y: 20.0, z: 0.0 }]);
    let state = framed(Projection::Ortho, part.union(sketch));
    let camera = camera_of(&state);
    assert_eq!(corners_inside(&camera, part), 8, "the part is not on screen whole");
    let share = screen_share(&camera, &corners(part));
    assert!(share > FILLED, "the part spans {share} of the viewport");
}

#[test]
fn a_vertex_that_is_not_a_number_is_passed_over_by_the_fit() {
    let body = cylinder_at(Point3::ORIGIN);
    let mut vertices = corners(body);
    vertices.push(Point3 { x: f64::NAN, y: 0.0, z: 0.0 });
    let measured = Box3::of_points(vertices);
    assert_eq!(measured, body, "a vertex that is not a number widened the box");
    let state = framed(Projection::Ortho, measured);
    let camera = camera_of(&state);
    assert!(camera.scale.px_per_mm.is_finite() && camera.target.is_finite(), "the fit took the bad vertex");
    let share = screen_share(&camera, &corners(body));
    assert!(share > FILLED, "the body is on screen but a speck: {share}");
}

/// The sides of the models of the check: 0.1 mm, 1 mm, 50 mm, the 38.9 m hammer, 40 m, 100 km.
const SIDES: [f64; 6] = [0.1, 1.0, 50.0, 38_900.0, 40_000.0, 1e8];

/// Whether a model drawn `across` points wide in `viewport` is drawn at a fair size: more than 0.3 of the shorter side
/// and less than the longer.
fn fair(across: f64, viewport: ScreenRect) -> bool {
    let short = viewport.width().min(viewport.height());
    let long = viewport.width().max(viewport.height());
    across > 0.3 * short && across < long
}

/// The scales one notch in after the fit and four notches out after that, over the scale of the fit.
struct Zoomed {
    one_in: f64,
    then_four_out: f64,
}

fn notches(state: &mut ViewState, anchor: ScreenPoint, scale_of: fn(&ViewState) -> f64) -> Zoomed {
    let fit = scale_of(state);
    state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: NOTCH }, holding: ZoomHold::Anchor(anchor) });
    let one_in = scale_of(state) / fit;
    for _ in 0..4 {
        state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: -NOTCH }, holding: ZoomHold::Anchor(anchor) });
    }
    Zoomed { one_in, then_four_out: scale_of(state) / fit }
}

fn space_scale(state: &ViewState) -> f64 {
    camera_of(state).scale.px_per_mm
}

fn sheet_scale(state: &ViewState) -> f64 {
    match state.view {
        View::Flat(sheet) => sheet.scale.px_per_mm,
        View::Space(camera) => camera.scale.px_per_mm,
    }
}

#[test]
fn a_model_and_a_sketch_of_any_size_are_framed_fairly_and_the_wheel_zooms_on_from_there() {
    let mut faults = Vec::new();
    for side in SIDES {
        let cube = Box3::of_points([Point3::ORIGIN, Point3 { x: side, y: side, z: side }]);
        let mut state = space(Projection::Ortho);
        state.apply(CameraChange::Fit { bounds: cube, margin: SPACE_MARGIN, most: None });
        let camera = camera_of(&state);
        if !fair(side * camera.scale.px_per_mm, camera.viewport) {
            faults.push(format!("3D, {side} mm: framed at {} px/mm", camera.scale.px_per_mm));
        }
        let zoomed = notches(&mut state, camera.viewport.centre(), space_scale);
        if zoomed.one_in <= 1.0 || zoomed.one_in >= 2.0 || zoomed.then_four_out >= 0.6 {
            faults.push(format!("3D, {side} mm: one notch in {}, four out {}", zoomed.one_in, zoomed.then_four_out));
        }
        let square = Box3::of_points([Point3::ORIGIN, Point3 { x: side, y: side, z: 0.0 }]);
        let mut flat = ViewState::new(View::Flat(sheet()));
        flat.apply(CameraChange::Fit { bounds: square, margin: SHEET_MARGIN, most: None });
        let View::Flat(fitted) = flat.view else { panic!("the sheet is shown") };
        if !fair(side * fitted.scale.px_per_mm, fitted.viewport) {
            faults.push(format!("sketch, {side} mm: framed at {} px/mm", fitted.scale.px_per_mm));
        }
        let zoomed = notches(&mut flat, fitted.viewport.centre(), sheet_scale);
        if zoomed.one_in <= 1.0 || zoomed.one_in >= 2.0 || zoomed.then_four_out >= 0.6 {
            let four = zoomed.then_four_out;
            faults.push(format!("sketch, {side} mm: one notch in {}, four out {four}", zoomed.one_in));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SHEET FRAMED UNDER A CAP IS NO LARGER THAN IT, AND A BIG ONE STILL SPANS ITS SHARE: a square of 10 mm framed with
/// the cap of a sketch opened ([`SHEET_OPEN_SCALE`]) stands at that scale, not at the larger scale it fills the
/// viewport at uncapped; a square of 1000 mm framed under the same cap fills the viewport as it does uncapped.
#[test]
fn a_sheet_framed_under_a_cap_is_no_larger_than_it_and_a_big_one_still_spans_its_share() {
    let framed = |side: f64, most| {
        let square = Box3::of_points([Point3::ORIGIN, Point3 { x: side, y: side, z: 0.0 }]);
        let mut flat = ViewState::new(View::Flat(sheet()));
        flat.apply(CameraChange::Fit { bounds: square, margin: SHEET_MARGIN, most });
        let View::Flat(fitted) = flat.view else { panic!("the sheet is shown") };
        fitted.scale.px_per_mm
    };
    let cap = Some(SHEET_OPEN_SCALE);
    let mut faults = Vec::new();
    if framed(10.0, None) <= SHEET_OPEN_SCALE.px_per_mm {
        faults.push(format!("GUARD: 10 mm uncapped is framed at {} px/mm", framed(10.0, None)));
    }
    if (framed(10.0, cap) - SHEET_OPEN_SCALE.px_per_mm).abs() > 1e-9 {
        faults.push(format!("10 mm under the cap is framed at {} px/mm", framed(10.0, cap)));
    }
    if (framed(1000.0, cap) - framed(1000.0, None)).abs() > 1e-9 {
        faults.push(format!("1000 mm under the cap is framed at {} px/mm", framed(1000.0, cap)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A document of the far-view chain: the places of its parts, each a block of 50 mm at its own origin; the chain
/// looks at the first.
struct Doc {
    name: &'static str,
    parts: &'static [Point3],
}

const DOCS: [Doc; 2] = [
    Doc { name: "two parts 5 m apart", parts: &[Point3::ORIGIN, Point3 { x: 5000.0, y: 0.0, z: 0.0 }] },
    Doc { name: "one part of 50 mm", parts: &[Point3::ORIGIN] },
];

fn block_at(at: Point3) -> Box3 {
    Box3::of_points([at, at + Vec3 { x: 50.0, y: 50.0, z: 50.0 }])
}

/// One run of the chain.
struct Run {
    doc: &'static Doc,
    about: OrbitAbout,
    projection: Projection,
}

/// A drag of 200 points to the right turns the view by this many radians, framed or not.
struct Turning {
    framed: f64,
}

/// How far the pointer goes before a drag begins: a press is a click until the pointer has moved this far.
const DRAG_STARTS_AFTER: f64 = 8.0;
/// How far from its spot a point held by a step may land, points.
const HELD: f64 = 3.0;

fn part_box(run: &Run) -> Box3 {
    block_at(run.doc.parts[0])
}

fn part_middle(run: &Run) -> Point3 {
    part_box(run).centre().unwrap_or(Point3::ORIGIN)
}

/// Whether some of the part is in the frame: its box, wholly in front of the eye, overlaps the view.
fn part_in_frame(camera: &Camera, run: &Run) -> bool {
    let box_corners = corners(part_box(run));
    if !box_corners.iter().all(|p| in_front(camera, *p)) {
        return false;
    }
    let seen: Vec<ScreenPoint> = box_corners.iter().map(|p| camera.project(*p).screen).collect();
    let least = |f: fn(&ScreenPoint) -> f64| seen.iter().map(f).fold(f64::INFINITY, f64::min);
    let most = |f: fn(&ScreenPoint) -> f64| seen.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    let drawn = ScreenRect {
        min: ScreenPoint { x: least(|s| s.x), y: least(|s| s.y) },
        max: ScreenPoint { x: most(|s| s.x), y: most(|s| s.y) },
    };
    drawn.overlaps(camera.viewport)
}

/// The turn of a step: 200 points to the right from the part, about the point the setting names; the pivot keeps its
/// spot, the part stays in the frame, the view turns by the angle the same drag turned it framed.
fn turn(state: &mut ViewState, run: &Run, step: &str, turning: &Turning, faults: &mut Vec<String>) {
    let camera = camera_of(state);
    let from = camera.project(part_middle(run)).screen;
    let pivot = match run.about {
        OrbitAbout::Pointer => part_middle(run),
        OrbitAbout::ViewCentre => camera.target,
    };
    let before = camera.project(pivot).screen;
    let yaw = camera.orbit.yaw.to_radians();
    state.apply(CameraChange::Orbit { by: ScreenVec { x: 200.0, y: 0.0 }, about: OrbitCentre::Point(pivot) });
    let after = camera_of(state);
    let turned = yaw - after.orbit.yaw.to_radians();
    if (turned - turning.framed).abs() > 0.01 * turning.framed.abs() {
        faults.push(format!("{step}: 200 px turned the view by {turned} rad, and framed by {}", turning.framed));
    }
    let off = after.project(pivot).screen.distance(before);
    if off > HELD {
        faults.push(format!("{step}: the point turned about moved {off} points (the drag began at {from:?})"));
    }
    if !part_in_frame(&after, run) {
        faults.push(format!("{step}: the part left the frame"));
    }
}

/// The view framed again on the whole document by the home view.
fn home(state: &mut ViewState, run: &Run) {
    let all = run.doc.parts.iter().fold(Box3::Empty, |bounds, at| bounds.union(block_at(*at)));
    state.apply(CameraChange::TurnTo { view: StandardView::Home, over: TURN_TIME });
    finish_turn(state);
    state.apply(CameraChange::Fit { bounds: all, margin: SPACE_MARGIN, most: None });
}

fn chain(run: &Run) -> Vec<String> {
    let mut faults = Vec::new();
    let mut state = space(run.projection);
    home(&mut state, run);
    let yaw = camera_of(&state).orbit.yaw.to_radians();
    let middle = camera_of(&state).viewport.centre();
    let at_middle = camera_of(&state).target;
    state.apply(CameraChange::Orbit { by: ScreenVec { x: 200.0, y: 0.0 }, about: OrbitCentre::Point(at_middle) });
    let turning = Turning { framed: yaw - camera_of(&state).orbit.yaw.to_radians() };
    home(&mut state, run);

    // THE WHEEL DOWN TO 100 MM over the part: the point under the pointer stays under it, notch by notch
    let over = camera_of(&state).project(part_middle(run)).screen;
    if !camera_of(&state).viewport.contains(over) {
        faults.push(format!("framed: the part is not on screen ({over:?}, the middle at {middle:?})"));
        return faults;
    }
    let held = part_middle(run);
    let mut notch = 0;
    while across_mm(&camera_of(&state)) > 100.0 && notch < 60 {
        let holding = ZoomHold::Point { anchor: over, point: held };
        state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: NOTCH }, holding });
        notch += 1;
        let landed = camera_of(&state).project(held).screen;
        if landed.distance(over) > HELD {
            faults.push(format!("wheel, notch {notch}: the point under the pointer went from {over:?} to {landed:?}"));
            break;
        }
    }
    turn(&mut state, run, "the first turn", &turning, &mut faults);

    // A PAN a quarter of the way to the middle of the view: the point grabbed goes with the pointer
    let camera = camera_of(&state);
    let from = camera.project(part_middle(run)).screen;
    let to = from.moved(ScreenVec { x: (middle.x - from.x) * 0.25, y: (middle.y - from.y) * 0.25 });
    state.apply(CameraChange::Pan { grabbed: part_middle(run), to });
    let landed = camera_of(&state).project(part_middle(run)).screen;
    if landed.distance(to) > DRAG_STARTS_AFTER {
        faults.push(format!("pan: the point grabbed went to {landed:?}, the pointer to {to:?}"));
    }
    turn(&mut state, run, "the second turn", &turning, &mut faults);
    faults
}

/// The width of the viewport in millimetres of the plane of the centre.
fn across_mm(camera: &Camera) -> f64 {
    camera.viewport.width() / camera.scale.px_per_mm
}

#[test]
fn the_view_holds_after_a_far_view_in_both_centres_and_both_projections() {
    let mut faults = Vec::new();
    for doc in &DOCS {
        for about in OrbitAbout::ALL {
            for projection in projections() {
                let run = Run { doc, about: *about, projection };
                for fault in chain(&run) {
                    faults.push(format!("{} / {about:?} / {projection:?}: {fault}", doc.name));
                }
            }
        }
    }
    let count = faults.len();
    assert!(faults.is_empty(), "the view does not hold after a far view ({count}):\n{}", faults.join("\n"));
}
