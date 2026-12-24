//! Every change of the view goes through one door and keeps its promise: a zoom keeps the point under the pointer, a
//! pan carries the grabbed point to the pointer, a turn about a point keeps it in place, a fit frames the box with its
//! margin, a turn to a standard view arrives in its time the short way round.

use std::time::Duration;

use qymcad_math::{Angle, Box3, Frame3, Point2, Point3};
use qymcad_settings::{ViewportSettings, ZoomAt, ZoomWhileEditing};
use qymcad_view::{
    Applied, Camera, CameraChange, FirstFraming, KeepReason, Orbit, OrbitCentre, Projection, Repaint, SPACE_MARGIN,
    Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, Sheet, SheetTurn, StandardView, TURN_TIME, View, ViewState,
    ZoomHold, ZoomPlaces, ZoomSteps, orbit_of, zoom_anchor,
};

pub(crate) fn projections() -> Vec<Projection> {
    vec![Projection::Ortho, Projection::Perspective { fov: Angle::degrees(35.5) }]
}

pub(crate) fn viewport() -> ScreenRect {
    ScreenRect::at(ScreenPoint { x: 40.0, y: 30.0 }, ScreenVec { x: 900.0, y: 600.0 })
}

pub(crate) fn camera(projection: Projection) -> Camera {
    Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit: orbit_of(StandardView::Home),
        target: Point3 { x: 5.0, y: 8.0, z: -3.0 },
        scale: Scale::px_per_mm(3.0),
        framed_at: Scale::px_per_mm(3.0),
        projection,
        viewport: viewport(),
        scene: SceneExtent::Unmeasured,
    }
}

pub(crate) fn space(projection: Projection) -> ViewState {
    ViewState::new(View::Space(camera(projection)))
}

pub(crate) fn camera_of(state: &ViewState) -> Camera {
    *state.camera().expect("the 3D view is shown")
}

/// Model points off the centre, nearer and farther than it.
pub(crate) fn points() -> Vec<Point3> {
    vec![
        Point3 { x: 30.0, y: -10.0, z: 12.0 },
        Point3 { x: -25.0, y: 40.0, z: -8.0 },
        Point3 { x: 5.0, y: 8.0, z: 30.0 },
    ]
}

#[test]
fn a_zoom_keeps_the_model_point_under_the_pointer() {
    for projection in projections() {
        for point in points() {
            for wheel in [240.0, -360.0, 1200.0] {
                let mut state = space(projection);
                let anchor = camera_of(&state).project(point).screen;
                let applied = state.apply(CameraChange::Zoom {
                    steps: ZoomSteps { wheel },
                    holding: ZoomHold::Point { anchor, point },
                });
                assert_eq!(applied, Applied::Changed);
                let after = camera_of(&state).project(point).screen;
                assert!(after.distance(anchor) < 0.5, "{projection:?} {wheel}: {after:?} vs {anchor:?}");
            }
        }
    }
}

#[test]
fn a_zoom_at_an_anchor_keeps_the_point_of_the_centre_plane_there_and_nears_by_the_wheel() {
    for projection in projections() {
        let mut state = space(projection);
        let anchor = ScreenPoint { x: 700.0, y: 120.0 };
        let held = camera_of(&state).on_ray_at_depth(anchor, qymcad_view::Depth::CENTRE);
        state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: 120.0 }, holding: ZoomHold::Anchor(anchor) });
        let camera = camera_of(&state);
        assert!(camera.project(held).screen.distance(anchor) < 1e-6, "{projection:?}");
        let expected = 3.0 * (120.0_f64 * 0.002).exp();
        assert!((camera.scale.px_per_mm - expected).abs() < 1e-9, "one notch scales 1.27 times");
    }
}

#[test]
fn the_zoom_stops_at_its_limits_from_where_the_view_was_framed() {
    let mut state = space(Projection::Ortho);
    let anchor = viewport().centre();
    let out = CameraChange::Zoom { steps: ZoomSteps { wheel: -100_000.0 }, holding: ZoomHold::Anchor(anchor) };
    assert_eq!(state.apply(out), Applied::Changed);
    let least = camera_of(&state).scale.px_per_mm;
    assert!((least - (3.0_f64 / 200.0).min(0.05)).abs() < 1e-12);
    assert_eq!(state.apply(out), Applied::Unchanged, "past the limit nothing moves");
    let inward = CameraChange::Zoom { steps: ZoomSteps { wheel: 100_000.0 }, holding: ZoomHold::Anchor(anchor) };
    state.apply(inward);
    assert!((camera_of(&state).scale.px_per_mm - 600.0).abs() < 1e-9);
}

#[test]
fn a_pan_carries_the_grabbed_point_to_the_pointer() {
    for projection in projections() {
        for point in points() {
            let mut state = space(projection);
            let to = ScreenPoint { x: 220.0, y: 510.0 };
            assert_eq!(state.apply(CameraChange::Pan { grabbed: point, to }), Applied::Changed);
            let camera = camera_of(&state);
            assert!(camera.project(point).screen.distance(to) < 1e-6, "{projection:?}");
            assert_eq!(state.apply(CameraChange::Pan { grabbed: point, to }), Applied::Unchanged);
        }
    }
}

#[test]
fn a_turn_about_a_point_keeps_it_in_place_and_turning_back_returns_the_view() {
    for projection in projections() {
        for point in points() {
            let mut state = space(projection);
            let start = camera_of(&state);
            let spot = start.project(point);
            let about = OrbitCentre::Point(point);
            state.apply(CameraChange::Orbit { by: ScreenVec { x: 37.0, y: -21.0 }, about });
            let turned = camera_of(&state).project(point);
            assert!(turned.screen.distance(spot.screen) < 1e-6, "{projection:?}");
            assert!((turned.depth.mm - spot.depth.mm).abs() < 1e-9);
            state.apply(CameraChange::Orbit { by: ScreenVec { x: -37.0, y: 21.0 }, about });
            let back = camera_of(&state);
            assert!(back.target.distance(start.target) < 1e-9);
            assert!((back.orbit.yaw.to_radians() - start.orbit.yaw.to_radians()).abs() < 1e-12);
        }
    }
}

#[test]
fn the_pitch_of_a_drag_stops_short_of_the_poles() {
    let mut state = space(Projection::Ortho);
    state.apply(CameraChange::Orbit { by: ScreenVec { x: 0.0, y: 10_000.0 }, about: OrbitCentre::ViewCentre });
    assert!((camera_of(&state).orbit.pitch.to_radians() - 1.5).abs() < 1e-12);
}

#[test]
fn a_fit_frames_the_box_with_its_margin() {
    let bounds = Box3::of_points([Point3 { x: -10.0, y: 0.0, z: 2.0 }, Point3 { x: 90.0, y: 40.0, z: 22.0 }]);
    for projection in projections() {
        let mut state = space(projection);
        let fit = CameraChange::Fit { bounds, margin: SPACE_MARGIN, most: None };
        assert_eq!(state.apply(fit), Applied::Changed);
        let camera = camera_of(&state);
        assert!(camera.target.distance(Point3 { x: 40.0, y: 20.0, z: 12.0 }) < 1e-9);
        let expected = 600.0 / 100.0 * 0.55;
        assert!((camera.scale.px_per_mm - expected).abs() < 1e-9);
        assert_eq!(camera.framed_at, camera.scale);
        if projection == Projection::Ortho {
            let Box3::Spanned(span) = bounds else { panic!("a spanned box") };
            for corner in 0..8_u8 {
                let p = Point3 {
                    x: if corner & 1 == 0 { span.min.x } else { span.max.x },
                    y: if corner & 2 == 0 { span.min.y } else { span.max.y },
                    z: if corner & 4 == 0 { span.min.z } else { span.max.z },
                };
                assert!(viewport().contains(camera.project(p).screen), "corner {corner} off the view");
            }
        }
    }
    let mut state = space(Projection::Ortho);
    assert_eq!(
        state.apply(CameraChange::Fit { bounds: Box3::Empty, margin: SPACE_MARGIN, most: None }),
        Applied::Unchanged
    );
}

#[test]
fn a_turn_to_a_standard_view_arrives_in_its_time_and_asks_for_a_fit() {
    let mut state = space(Projection::Ortho);
    state.apply(CameraChange::TurnTo { view: StandardView::Top, over: TURN_TIME });
    let step = Duration::from_millis(22);
    for _ in 0..9 {
        assert_eq!(state.tick(step), Repaint::Needed);
    }
    assert_eq!(state.tick(step), Repaint::FitWanted);
    let orbit = camera_of(&state).orbit;
    let top = orbit_of(StandardView::Top);
    assert!((orbit.pitch.to_radians() - top.pitch.to_radians()).abs() < 1e-12);
    assert!(state.turning.is_none());
    assert_eq!(state.tick(step), Repaint::Idle);
}

#[test]
fn a_turn_goes_the_short_way_round_in_yaw_and_undoes_the_tilt() {
    let mut start = camera(Projection::Ortho);
    start.orbit = Orbit { yaw: Angle::radians(-3.0), pitch: Angle::ZERO, roll: Angle::degrees(30.0) };
    let mut state = ViewState::new(View::Space(start));
    state.apply(CameraChange::TurnTo { view: StandardView::Left, over: TURN_TIME });
    let short_way = std::f64::consts::PI - 3.0;
    for _ in 0..10 {
        state.tick(Duration::from_millis(22));
        let yaw = camera_of(&state).orbit.yaw.to_radians();
        let apart = (yaw + 3.0).rem_euclid(std::f64::consts::TAU);
        let turned = apart.min(std::f64::consts::TAU - apart);
        assert!(turned <= short_way + 1e-9, "the turn went the long way: {turned} rad from the start");
    }
    assert!(camera_of(&state).orbit.roll.to_radians().abs() < 1e-12);
}

#[test]
fn a_look_at_moves_the_centre_and_keeps_the_angles_and_the_scale() {
    let mut state = space(Projection::Perspective { fov: Angle::degrees(35.5) });
    let before = camera_of(&state);
    let point = Point3 { x: 100.0, y: -50.0, z: 20.0 };
    state.apply(CameraChange::LookAt { point, over: TURN_TIME });
    for _ in 0..20 {
        state.tick(Duration::from_millis(22));
    }
    let after = camera_of(&state);
    assert!(after.target.distance(point) < 1e-9);
    assert_eq!(after.orbit, before.orbit);
    assert_eq!(after.scale, before.scale);
}

pub(crate) fn sheet() -> Sheet {
    Sheet {
        centre: Point2 { x: 10.0, y: -4.0 },
        scale: Scale::px_per_mm(5.0),
        framed_at: Scale::px_per_mm(5.0),
        viewport: viewport(),
        frame: Frame3::WORLD,
        turn: SheetTurn::Square,
    }
}

/// THE VIEW OF A SHEET TURNED BY QUARTERS, four times round: each turn keeps the sketch's zero where it stood on the
/// screen and lays the sketch's X a quarter further counter-clockwise (right, up, left, down); at every turn a zoom
/// holds its anchor, a pan lands the point grabbed under the pointer and a fit lays the box framed inside the
/// viewport; after four turns the sheet is turned as it began. A sheet turned to the turn it holds is unchanged.
#[test]
fn the_view_of_a_sheet_turns_by_quarters_about_the_zero_and_moves_as_it_did() {
    let mut state = ViewState::new(View::Flat(sheet()));
    let flat = |state: &ViewState| {
        let View::Flat(sheet) = state.view else { panic!("the sheet is shown") };
        sheet
    };
    let mut faults = Vec::new();
    let ways = [
        ScreenVec { x: 0.0, y: -1.0 },
        ScreenVec { x: -1.0, y: 0.0 },
        ScreenVec { x: 0.0, y: 1.0 },
        ScreenVec { x: 1.0, y: 0.0 },
    ];
    for way in ways {
        let before = flat(&state);
        let zero = before.project(Point2::ORIGIN);
        let turn = before.turn.next();
        assert_eq!(state.apply(CameraChange::TurnSheet { turn }), Applied::Changed, "{turn:?}: the view turned");
        let turned = flat(&state);
        let x = turned.project(Point2 { x: 1.0, y: 0.0 }).since(turned.project(Point2::ORIGIN));
        let on = ScreenVec { x: x.x / turned.scale.px_per_mm, y: x.y / turned.scale.px_per_mm };
        if turned.project(Point2::ORIGIN).distance(zero) > 1e-9 || (on.x - way.x).hypot(on.y - way.y) > 1e-9 {
            faults.push(format!(
                "{turn:?}: the zero from {zero:?} to {:?}, X runs {on:?}",
                turned.project(Point2::ORIGIN)
            ));
        }
        let anchor = ScreenPoint { x: 100.0, y: 500.0 };
        let held = turned.unproject(anchor);
        state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: 120.0 }, holding: ZoomHold::Anchor(anchor) });
        let grabbed = Point3 { x: 4.0, y: 6.0, z: 0.0 };
        let to = ScreenPoint { x: 300.0, y: 200.0 };
        if flat(&state).project(held).distance(anchor) > 1e-9 {
            faults.push(format!("{turn:?}: the zoom let its anchor go"));
        }
        state.apply(CameraChange::Pan { grabbed, to });
        if flat(&state).project(Point2 { x: 4.0, y: 6.0 }).distance(to) > 1e-9 {
            faults.push(format!("{turn:?}: the pan left the point grabbed off the pointer"));
        }
        let bounds = Box3::of_points([Point3 { x: -50.0, y: 0.0, z: 0.0 }, Point3 { x: 150.0, y: 20.0, z: 0.0 }]);
        state.apply(CameraChange::Fit { bounds, margin: qymcad_view::SHEET_MARGIN, most: None });
        let framed = flat(&state);
        let room = framed.viewport;
        for corner in [Point2 { x: -50.0, y: 0.0 }, Point2 { x: 150.0, y: 20.0 }] {
            let at = framed.project(corner);
            if at.x < room.min.x || at.x > room.max.x || at.y < room.min.y || at.y > room.max.y {
                faults.push(format!("{turn:?}: the fit laid {corner:?} at {at:?}, off {room:?}"));
            }
        }
    }
    let round = flat(&state);
    assert_eq!(state.apply(CameraChange::TurnSheet { turn: round.turn }), Applied::Unchanged, "the same turn again");
    assert_eq!(round.turn, SheetTurn::Square, "four quarters bring the view round");
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_sheet_maps_points_to_the_screen_and_back_and_zooms_holding_the_anchor() {
    let flat = sheet();
    for p in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: -33.5, y: 71.25 }] {
        let back = flat.unproject(flat.project(p));
        assert!((back - p).length() < 1e-9);
    }
    let mut state = ViewState::new(View::Flat(flat));
    let anchor = ScreenPoint { x: 100.0, y: 500.0 };
    let held = flat.unproject(anchor);
    state.apply(CameraChange::Zoom { steps: ZoomSteps { wheel: 300.0 }, holding: ZoomHold::Anchor(anchor) });
    let View::Flat(zoomed) = state.view else { panic!("the sheet is shown") };
    assert!(zoomed.project(held).distance(anchor) < 1e-9);
    let grabbed = Point3 { x: 4.0, y: 6.0, z: 0.0 };
    let to = ScreenPoint { x: 300.0, y: 200.0 };
    state.apply(CameraChange::Pan { grabbed, to });
    let View::Flat(panned) = state.view else { panic!("the sheet is shown") };
    assert!(panned.project(Point2 { x: 4.0, y: 6.0 }).distance(to) < 1e-9);
    assert_eq!(state.apply(CameraChange::TurnTo { view: StandardView::Top, over: TURN_TIME }), Applied::NotInThisView);
    assert_eq!(
        state.apply(CameraChange::Orbit { by: ScreenVec { x: 5.0, y: 0.0 }, about: OrbitCentre::ViewCentre }),
        Applied::NotInThisView
    );
}

#[test]
fn entering_a_sketch_keeps_the_3d_view_and_leaving_returns_it() {
    let mut state = space(Projection::Ortho);
    assert_eq!(state.framing, FirstFraming::Waiting, "GUARD: a new view waits for its first framing");
    let before = camera_of(&state);
    state.enter(KeepReason::Sketch, View::Flat(sheet()));
    assert!(state.camera().is_none());
    // Reported behaviour: the first geometry drawn in an empty sketch made the view jump and zoom in on it.
    assert_eq!(
        state.framing,
        FirstFraming::Done,
        "a sketch entered ends the first framing: what it draws moves no view"
    );
    assert_eq!(state.leave(KeepReason::StepInto), Applied::Unchanged);
    assert_eq!(state.leave(KeepReason::Sketch), Applied::Changed);
    assert_eq!(camera_of(&state), before);
    assert!(state.kept.is_empty(), "leaving the sketch leaves no view kept");
    assert_eq!(state.framing, FirstFraming::Done, "the 3D view returned is not framed again on what the sketch drew");
}

/// THE WHOLE ASKED FOR is answered by a fit alone or let go by a move, in the 3D view and on a sheet; an empty box
/// answers it and moves nothing; a resize leaves it asked.
#[test]
fn the_whole_asked_for_waits_for_a_fit_or_a_move() {
    let empty = CameraChange::Fit { bounds: Box3::Empty, margin: SPACE_MARGIN, most: None };
    let anchor = ScreenPoint { x: 1.0, y: 1.0 };
    let zoom = CameraChange::Zoom { steps: ZoomSteps { wheel: 120.0 }, holding: ZoomHold::Anchor(anchor) };
    for view in [space(Projection::Ortho).view, View::Flat(sheet())] {
        for change in [empty, zoom] {
            let mut state = ViewState { framing: FirstFraming::Done, ..ViewState::new(view) };
            state.ask_whole();
            assert_eq!(state.framing, FirstFraming::Asked);
            let _applied = state.apply(change);
            assert_eq!(state.framing, FirstFraming::Done, "{change:?}");
            assert_eq!(state.view == view, change == empty, "{change:?}: what moved");
        }
    }
}

/// THE WHOLE ASKED FOR BEFORE ANY MODEL IS SHOWN leaves the first framing waiting for it, and what was asked of a view
/// put aside is not asked of the sheet shown in its place.
#[test]
fn the_whole_asked_for_keeps_the_first_framing_and_stays_with_its_view() {
    let mut state = space(Projection::Ortho);
    state.ask_whole();
    assert_eq!(state.framing, FirstFraming::Waiting, "the model that lands later is framed");
    state.framing = FirstFraming::Done;
    state.ask_whole();
    state.enter(KeepReason::FlatTool, View::Flat(sheet()));
    assert_eq!(state.framing, FirstFraming::Done, "the sheet of a tool is not framed for the 3D view");
}

#[test]
fn a_zoom_holds_the_part_while_a_command_is_open_else_the_cursor_or_the_centre() {
    let rect = viewport();
    let cursor = ScreenPoint { x: 111.0, y: 222.0 };
    let part = ScreenPoint { x: 333.0, y: 444.0 };
    let both = ZoomPlaces { cursor: Some(cursor), part_centre: Some(part) };
    let rule = |zoom_editing: ZoomWhileEditing, zoom_at: ZoomAt| ViewportSettings {
        zoom_editing,
        zoom_at,
        ..ViewportSettings::default()
    };
    assert_eq!(zoom_anchor(&rule(ZoomWhileEditing::PartCentre, ZoomAt::Cursor), rect, both), part);
    assert_eq!(zoom_anchor(&rule(ZoomWhileEditing::AsUsual, ZoomAt::Cursor), rect, both), cursor);
    assert_eq!(zoom_anchor(&rule(ZoomWhileEditing::AsUsual, ZoomAt::ViewCentre), rect, both), rect.centre());
    let nowhere = ZoomPlaces { cursor: None, part_centre: None };
    assert_eq!(zoom_anchor(&rule(ZoomWhileEditing::PartCentre, ZoomAt::Cursor), rect, nowhere), rect.centre());
}
