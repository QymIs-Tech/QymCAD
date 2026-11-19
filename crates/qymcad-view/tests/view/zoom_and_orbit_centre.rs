//! The point a zoom or a turn is made about holds still: the wheel keeps the model point under the cursor, or the one
//! in the middle of the view when the setting says so, in both projections; a turn about the point under the pointer
//! keeps it on its spot through five turns there and back and up to the stop of the pitch, and leaves the view where it
//! was; the factory setting turns about the middle; at a limit of the zoom nothing creeps, in space or on a sheet.

use qymcad_math::Point3;
use qymcad_settings::{OrbitAbout, ViewportSettings, ZoomAt};
use qymcad_view::{
    Applied, CameraChange, Depth, OrbitCentre, ScreenPoint, ScreenVec, View, ViewState, ZoomHold, ZoomPlaces,
    ZoomSteps, zoom_anchor,
};

use crate::moves::{camera_of, points, projections, sheet, space, viewport};

/// One notch of a wheel, in its units.
const NOTCH: f64 = 120.0;
/// The corner of the block the released check put under the cursor.
const CORNER: Point3 = Point3 { x: 40.0, y: 0.0, z: 0.0 };

#[test]
fn the_wheel_holds_the_point_under_the_cursor_or_the_middle_as_the_setting_says() {
    let mut faults = Vec::new();
    for projection in projections() {
        for zoom_at in [ZoomAt::Cursor, ZoomAt::ViewCentre] {
            let mut state = space(projection);
            let camera = camera_of(&state);
            let cursor = camera.project(CORNER).screen;
            let middle = camera.viewport.centre();
            let settings = ViewportSettings { zoom_at, ..ViewportSettings::default() };
            let places = ZoomPlaces { cursor: Some(cursor), part_centre: None };
            let anchor = zoom_anchor(&settings, camera.viewport, places);
            // the model point seen at the anchor, at the depth of the corner: the corner itself under the cursor
            let point = camera.on_ray_at_depth(anchor, camera.project(CORNER).depth);
            let holding = ZoomHold::Point { anchor, point };
            let wheel = CameraChange::Zoom { steps: ZoomSteps { wheel: NOTCH }, holding };
            assert_eq!(state.apply(wheel), Applied::Changed);
            let after = camera_of(&state);
            let held = after.project(point).screen.distance(anchor);
            let corner = after.project(CORNER).screen;
            let before_off = cursor.since(middle);
            let after_off = corner.since(middle);
            let k = after_off.length() / before_off.length();
            let turned = (before_off.x * after_off.y - before_off.y * after_off.x).abs() / before_off.length();
            let right = match zoom_at {
                ZoomAt::Cursor => anchor == cursor && corner.distance(cursor) < 0.5,
                ZoomAt::ViewCentre => anchor == middle && held < 0.5 && k > 1.1 && turned < 0.5,
            };
            if !right {
                faults.push(format!("{projection:?} {zoom_at:?}: held {held}, the corner {corner:?}, scaled {k}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn with_the_middle_of_the_view_chosen_a_zoom_holding_the_middle_moves_the_centre_not_at_all() {
    for projection in projections() {
        let mut state = space(projection);
        let before = camera_of(&state);
        let settings = ViewportSettings { zoom_at: ZoomAt::ViewCentre, ..ViewportSettings::default() };
        let places = ZoomPlaces { cursor: Some(ScreenPoint { x: 700.0, y: 200.0 }), part_centre: None };
        let anchor = zoom_anchor(&settings, before.viewport, places);
        let change = CameraChange::Zoom { steps: ZoomSteps { wheel: 168.0 }, holding: ZoomHold::Anchor(anchor) };
        assert_eq!(state.apply(change), Applied::Changed);
        let after = camera_of(&state);
        assert!(after.target.distance(before.target) < 1e-12, "{projection:?}: the centre travelled");
        let nearer = after.scale.px_per_mm > before.scale.px_per_mm;
        assert!(nearer, "{projection:?}: the wheel did not bring the view nearer");
    }
}

/// The steps of a turn there and back five times: eight steps of (10, 4) points and eight back.
fn there_and_back() -> Vec<ScreenVec> {
    let mut path = Vec::new();
    for _ in 0..5 {
        path.extend(std::iter::repeat_n(ScreenVec { x: 10.0, y: 4.0 }, 8));
        path.extend(std::iter::repeat_n(ScreenVec { x: -10.0, y: -4.0 }, 8));
    }
    path
}

/// Turn `state` about `pivot` along `path`; answers how far, at the worst step, the pivot left its spot.
fn worst_off_along(state: &mut ViewState, pivot: Point3, path: &[ScreenVec]) -> f64 {
    let spot = camera_of(state).project(pivot).screen;
    let mut worst = 0.0_f64;
    for by in path {
        state.apply(CameraChange::Orbit { by: *by, about: OrbitCentre::Point(pivot) });
        worst = worst.max(camera_of(state).project(pivot).screen.distance(spot));
    }
    worst
}

#[test]
fn a_turn_about_the_point_under_the_pointer_holds_it_through_five_turns_there_and_back_and_at_the_stop() {
    let mut faults = Vec::new();
    for projection in projections() {
        for pivot in points() {
            let mut state = space(projection);
            let start = camera_of(&state);
            let worst = worst_off_along(&mut state, pivot, &there_and_back());
            if worst > 0.5 {
                faults.push(format!("{projection:?} {pivot:?}: the point left its spot by {worst} points"));
            }
            let end = camera_of(&state);
            let drift = end.target.distance(start.target);
            let yaw = (end.orbit.yaw.to_radians() - start.orbit.yaw.to_radians()).abs();
            let pitch = (end.orbit.pitch.to_radians() - start.orbit.pitch.to_radians()).abs();
            if drift > 1e-6 || yaw > 1e-9 || pitch > 1e-9 {
                let off = format!("the centre {drift}, yaw {yaw}, pitch {pitch}");
                faults.push(format!("{projection:?} {pivot:?}: there and back moved {off}"));
            }
            // up to the stop of the pitch and on: the pitch stands still there, and the point must not go anywhere
            let up = [ScreenVec { x: 0.0, y: -40.0 }; 10];
            let at_stop = worst_off_along(&mut state, pivot, &up);
            if at_stop > 0.5 {
                faults.push(format!("{projection:?} {pivot:?}: at the stop of the pitch the point left by {at_stop}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn by_the_factory_setting_a_turn_holds_the_point_seen_in_the_middle_and_carries_the_rest_round() {
    assert_eq!(ViewportSettings::default().orbit_about, OrbitAbout::ViewCentre, "the factory turn is about the middle");
    for projection in projections() {
        let mut state = space(projection);
        let camera = camera_of(&state);
        let middle = camera.viewport.centre();
        // the model point seen in the middle of the view, nearer than the centre, as a face in front of it is
        let seen = camera.on_ray_at_depth(middle, Depth { mm: -25.0 });
        let off = camera.on_ray_at_depth(middle.moved(ScreenVec { x: -45.0, y: 6.0 }), Depth { mm: -25.0 });
        let off_spot = camera.project(off).screen;
        let yaw = camera.orbit.yaw.to_radians();
        let worst = worst_off_along(&mut state, seen, &[ScreenVec { x: 10.0, y: 4.0 }; 8]);
        let after = camera_of(&state);
        assert!((after.orbit.yaw.to_radians() - yaw).abs() > 0.1, "{projection:?}: the drag did not turn the view");
        assert!(worst < 0.5, "{projection:?}: turning about the middle moved the point seen there by {worst}");
        let carried = after.project(off).screen.distance(off_spot);
        let why = "a point off the middle stood still in a turn about the middle";
        assert!(carried > 5.0, "{projection:?}: {why} ({carried})");
    }
}

#[test]
fn at_a_limit_of_the_zoom_nothing_creeps_in_space_or_on_a_sheet() {
    let mut faults = Vec::new();
    for projection in projections() {
        for wheel in [100_000.0, -100_000.0] {
            for hold_point in [Hold::Anchor, Hold::Point] {
                let mut state = space(projection);
                let anchor = ScreenPoint { x: 700.0, y: 200.0 };
                let change = zoom(&state, anchor, wheel, hold_point);
                state.apply(change);
                let watched = points();
                let stood: Vec<ScreenPoint> = watched.iter().map(|p| camera_of(&state).project(*p).screen).collect();
                for _ in 0..5 {
                    let notch = zoom(&state, anchor, wheel.signum() * NOTCH, hold_point);
                    state.apply(notch);
                }
                let camera = camera_of(&state);
                let crept = (0..watched.len()).map(|k| camera.project(watched[k]).screen.distance(stood[k]));
                let worst = crept.fold(0.0_f64, f64::max);
                if worst > 1e-6 {
                    faults.push(format!("{projection:?} {wheel} {hold_point:?}: the view crept {worst} points"));
                }
            }
        }
    }
    let mut flat = ViewState::new(View::Flat(sheet()));
    let anchor = ScreenPoint { x: 700.0, y: 200.0 };
    flat.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: 100_000.0 }, holding: ZoomHold::Anchor(anchor) });
    let View::Flat(at_limit) = flat.view else { panic!("the sheet is shown") };
    for _ in 0..5 {
        let notch = CameraChange::Zoom { steps: ZoomSteps { wheel: NOTCH }, holding: ZoomHold::Anchor(anchor) };
        if flat.apply(notch) != Applied::Unchanged {
            faults.push("a notch past the limit of the sheet changed it".to_owned());
        }
    }
    let View::Flat(after) = flat.view else { panic!("the sheet is shown") };
    if (after.centre - at_limit.centre).length() > 0.0 || viewport() != after.viewport {
        faults.push(format!("the sheet crept at its limit from {:?} to {:?}", at_limit.centre, after.centre));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What a zoom of the check holds.
#[derive(Clone, Copy, Debug)]
enum Hold {
    /// The point of the plane of the centre under the anchor.
    Anchor,
    /// The model point seen at the anchor in the plane of the centre: a point off that plane slides the centre to its
    /// depth first, which in perspective changes the scale and with it the room left to the limit.
    Point,
}

fn zoom(state: &ViewState, anchor: ScreenPoint, wheel: f64, hold: Hold) -> CameraChange {
    let holding = match hold {
        Hold::Anchor => ZoomHold::Anchor(anchor),
        Hold::Point => ZoomHold::Point { anchor, point: camera_of(state).on_ray_at_depth(anchor, Depth::CENTRE) },
    };
    CameraChange::Zoom { steps: ZoomSteps { wheel }, holding }
}
