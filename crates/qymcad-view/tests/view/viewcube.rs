//! The view cube is one closed surface of 26 zones, each wound about its own direction, picked where it is drawn from
//! every angle and turning the view to its own standard view over a time; its corners give a true isometric view and
//! its poles a sound camera; the caption of a face lies on the face, upright and squeezed with it; its three sizes are
//! readable and stay a pointer, not a centrepiece.

use std::collections::HashSet;

use qymcad_math::{Angle, Point3, Unit3, Vec3};
use qymcad_phrase::Key;
use qymcad_settings::ViewcubeSize;
use qymcad_view::{
    Applied, Basis, CameraChange, CubeLayout, Orbit, ScreenPoint, ScreenRect, ScreenVec, StandardView, TURN_TIME,
    ViewCubeZone, ZoneKind, orbit_of, viewcube_zone_at, viewcube_zones,
};

use crate::kit::finish_turn;
use crate::moves::{camera_of, space};
use crate::standard_views::{tiny, viewport};

/// Two cube points closer than this are one vertex.
const SAME_VERTEX: f64 = 1e-9;

/// An edge of a zone's polygon.
#[derive(Clone, Copy, Debug)]
struct Edge {
    from: Point3,
    to: Point3,
}

impl Edge {
    /// Whether the two edges join the same two vertices, either way round.
    fn same(self, other: Edge) -> bool {
        let near = |a: Point3, b: Point3| a.distance(b) < SAME_VERTEX;
        let along = near(self.from, other.from) && near(self.to, other.to);
        let back = near(self.from, other.to) && near(self.to, other.from);
        along || back
    }
}

fn edges_of(zone: &ViewCubeZone) -> Vec<Edge> {
    let count = zone.polygon.len();
    (0..count).map(|k| Edge { from: zone.polygon[k], to: zone.polygon[(k + 1) % count] }).collect()
}

#[test]
fn the_cube_is_a_closed_surface_every_edge_shared_by_exactly_two_zones() {
    let all: Vec<Edge> = viewcube_zones().iter().flat_map(edges_of).collect();
    let met = |edge: &Edge| all.iter().filter(|other| edge.same(**other)).count();
    let open: Vec<Edge> = all.iter().copied().filter(|edge| met(edge) != 2).collect();
    let count = open.len();
    assert!(open.is_empty(), "the surface of the cube has holes: {count} edges met other than twice: {open:?}");
}

#[test]
fn every_zone_is_convex_and_wound_about_its_own_direction() {
    let mut faults = Vec::new();
    for zone in viewcube_zones() {
        let count = zone.polygon.len();
        for k in 0..count {
            let a = zone.polygon[k];
            let b = zone.polygon[(k + 1) % count];
            let c = zone.polygon[(k + 2) % count];
            let turn = (b - a).cross(c - b).dot(zone.dir.get());
            if turn <= 0.0 {
                faults.push(format!("{:?}: at corner {k} the polygon turns {turn}", zone.view));
            }
        }
    }
    assert!(faults.is_empty(), "a zone would be drawn as a star or picked wrong:\n{}", faults.join("\n"));
}

/// Whether the three directions of `basis` are of length one and square to each other.
fn orthonormal(basis: Basis) -> bool {
    let axes = [basis.right.get(), basis.up.get(), basis.forward.get()];
    let unit = axes.iter().all(|axis| (axis.length() - 1.0).abs() < 1e-9);
    let dots = [axes[0].dot(axes[1]), axes[0].dot(axes[2]), axes[1].dot(axes[2])];
    let square = dots.iter().all(|dot| dot.abs() < 1e-9);
    unit && square
}

#[test]
fn a_corner_gives_a_true_isometric_view_and_the_poles_a_sound_camera() {
    let mut faults = Vec::new();
    for zone in viewcube_zones().iter().filter(|zone| zone.kind == ZoneKind::Corner) {
        let basis = orbit_of(zone.view).basis();
        if !orthonormal(basis) {
            faults.push(format!("{:?}: the camera of a corner is degenerate", zone.view));
        }
        for axis in [Unit3::X, Unit3::Y, Unit3::Z] {
            let along = axis.get().dot(basis.forward.get()).abs();
            if along >= 0.95 {
                faults.push(format!("{:?}: {axis:?} runs along the view ({along})", zone.view));
            }
        }
    }
    for pole in [StandardView::Top, StandardView::Bottom] {
        let basis = orbit_of(pole).basis();
        if !orthonormal(basis) || basis.forward.get().z.abs() <= 0.999 {
            faults.push(format!("{pole:?}: the camera at the pole is degenerate: {basis:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The view a person has before a click on the cube: isometric, so that many zones face the eye.
fn isometric() -> Orbit {
    Orbit { yaw: Angle::radians(-0.7), pitch: Angle::radians(0.6), roll: Angle::ZERO }
}

/// The middle of a zone's corners as drawn: inside its polygon on screen, since the polygon is convex.
fn drawn_middle(cube: &CubeLayout, zone: &ViewCubeZone) -> ScreenPoint {
    let count = qymcad_value::real(zone.polygon.len().max(1));
    let sum = zone.polygon.iter().fold(ScreenVec::ZERO, |sum, p| {
        let s = cube.project(*p).screen;
        ScreenVec { x: sum.x + s.x, y: sum.y + s.y }
    });
    ScreenPoint { x: sum.x / count, y: sum.y / count }
}

#[test]
fn a_click_on_a_zone_takes_that_zone_and_turns_the_view_to_it_over_a_time() {
    let cube = CubeLayout::of(viewport(), isometric().basis(), ViewcubeSize::Medium);
    let mut faults = Vec::new();
    let mut clicked = 0;
    for zone in viewcube_zones() {
        // a zone seen nearly edge on is a sliver; one turned well to the eye is what a hand aims at
        if zone.dir.get().dot(cube.basis.forward.get()) > -0.2 {
            continue;
        }
        clicked += 1;
        let at = drawn_middle(&cube, zone);
        let Some(hit) = viewcube_zone_at(&cube, at) else {
            faults.push(format!("{:?}: a click on its middle took nothing", zone.view));
            continue;
        };
        if hit.view != zone.view {
            faults.push(format!("{:?}: a click on its middle took {:?}", zone.view, hit.view));
        }
        let mut state = space(qymcad_view::Projection::Ortho);
        let before = camera_of(&state).orbit;
        assert_eq!(state.apply(CameraChange::TurnTo { view: hit.view, over: TURN_TIME }), Applied::Changed);
        if camera_of(&state).orbit != before {
            faults.push(format!("{:?}: the view jumped instead of turning", zone.view));
        }
        finish_turn(&mut state);
        let arrived = camera_of(&state).orbit.basis().forward.get();
        if !tiny(arrived + zone.dir.get()) {
            faults.push(format!("{:?}: the view arrived looking along {arrived:?}", zone.view));
        }
    }
    assert!(clicked >= 7, "setup: only {clicked} zones face the eye well");
    let away = ScreenPoint { x: 20.0, y: 650.0 };
    if let Some(zone) = viewcube_zone_at(&cube, away) {
        faults.push(format!("a click in another corner of the screen took {:?}", zone.view));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A direction of the cube as it runs on screen, y down.
fn on_screen(cube: &CubeLayout, direction: Vec3) -> ScreenVec {
    ScreenVec { x: direction.dot(cube.basis.right.get()), y: -direction.dot(cube.basis.up.get()) }
}

#[test]
fn the_caption_of_every_face_lies_on_it_upright_and_reads_from_left_to_right() {
    let mut faults = Vec::new();
    let mut keys: HashSet<Key> = HashSet::new();
    for zone in viewcube_zones().iter().filter(|zone| zone.kind == ZoneKind::Face) {
        let Some(caption) = zone.caption else {
            faults.push(format!("{:?}: a face with no caption", zone.view));
            continue;
        };
        if caption.key != zone.view.key() {
            faults.push(format!("{:?}: the caption is not the name of its view", zone.view));
        }
        keys.insert(caption.key);
        let normal = zone.dir.get();
        if caption.right.get().dot(normal).abs() > 1e-9 || caption.up.get().dot(normal).abs() > 1e-9 {
            faults.push(format!("{:?}: the caption does not lie in the plane of its face", zone.view));
        }
        let cube = CubeLayout::of(viewport(), orbit_of(zone.view).basis(), ViewcubeSize::Medium);
        let right = on_screen(&cube, caption.right.get());
        let up = on_screen(&cube, caption.up.get());
        if !(right.x > 0.0 && right.x.abs() > 3.0 * right.y.abs()) {
            faults.push(format!("{:?}: the right of the text runs {right:?} on screen", zone.view));
        }
        if !(up.y < 0.0 && up.y.abs() > 3.0 * up.x.abs()) {
            faults.push(format!("{:?}: the up of the text runs {up:?} on screen", zone.view));
        }
    }
    if keys.len() != 6 {
        faults.push(format!("six faces carry {} different captions", keys.len()));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How wide a face of the cube and its caption are drawn under `orbit`.
struct Widths {
    face: f64,
    caption: f64,
}

fn widths(zone: &ViewCubeZone, orbit: Orbit) -> Widths {
    let cube = CubeLayout::of(viewport(), orbit.basis(), ViewcubeSize::Medium);
    let xs: Vec<f64> = zone.polygon.iter().map(|p| cube.project(*p).screen.x).collect();
    let face = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min);
    let right = zone.caption.map_or(Vec3::ZERO, |caption| caption.right.get());
    Widths { face, caption: on_screen(&cube, right).length() * cube.size }
}

#[test]
fn the_caption_is_squeezed_with_its_face_seen_at_a_grazing_angle() {
    let zone = viewcube_zones().iter().find(|zone| zone.view == StandardView::Right).expect("the face of +X");
    let head_on = widths(zone, Orbit::default());
    let grazing = widths(zone, Orbit { yaw: Angle::radians(1.2), ..Orbit::default() });
    let caption = grazing.caption / head_on.caption;
    let face = grazing.face / head_on.face;
    assert!(caption < 0.8, "the caption was not squeezed: {caption}");
    assert!((caption - face).abs() < 0.12, "the caption is squeezed {caption}, its face {face}");
}

#[test]
fn the_three_sizes_of_the_cube_are_readable_and_stay_a_pointer() {
    let size = |step: ViewcubeSize| CubeLayout::of(viewport(), Orbit::default().basis(), step).size;
    let small = size(ViewcubeSize::Small);
    let medium = size(ViewcubeSize::Medium);
    let large = size(ViewcubeSize::Large);
    assert!(medium > 36.0, "the middle cube is {medium} points, no more readable than the former 36");
    assert!(small < medium && medium < large, "the sizes do not differ: {small} / {medium} / {large}");
    assert!(large < medium * 1.6, "the spread of the sizes is twofold: {medium} -> {large}");
    assert!(medium < large * 0.8, "the middle one is not noticeably smaller than the large one");
    // a viewport of 700 points high: the large cube across takes noticeably less than a fifth of it
    assert!(large * 2.0 < 700.0 * 0.22, "the large cube is {} points across", large * 2.0);
}

#[test]
fn the_cube_is_picked_soundly_from_every_angle_the_poles_and_grazing_views_among_them() {
    let half = std::f64::consts::FRAC_PI_2;
    let views = [
        Orbit::default(),
        Orbit { pitch: Angle::radians(half), ..Orbit::default() },
        Orbit { pitch: Angle::radians(-half), ..Orbit::default() },
        Orbit { yaw: Angle::radians(2.4), pitch: Angle::radians(0.9), roll: Angle::ZERO },
        Orbit { yaw: Angle::radians(-1.9), pitch: Angle::radians(-0.7), roll: Angle::ZERO },
        Orbit { yaw: Angle::radians(3.1), ..Orbit::default() },
    ];
    let mut faults = Vec::new();
    for view in views {
        let cube = CubeLayout::of(viewport(), view.basis(), ViewcubeSize::Large);
        for zone in viewcube_zones() {
            let lands = |p: &Point3| {
                let projected = cube.project(*p);
                projected.screen.x.is_finite() && projected.screen.y.is_finite() && projected.depth.mm.is_finite()
            };
            if !zone.polygon.iter().all(lands) {
                faults.push(format!("{view:?}: {:?} lands nowhere", zone.view));
            }
        }
        let middle = viewcube_zone_at(&cube, cube.centre);
        if !middle.is_some_and(|zone| zone.faces_eye(&cube)) {
            faults.push(format!("{view:?}: the middle of the cube took {:?}", middle.map(|zone| zone.view)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The part of the view of 1000 x 700 a bar leaves clear.
struct Clear {
    name: &'static str,
    rect: ScreenRect,
}

/// THE CUBE STANDS CLEAR OF A BAR OVER THE VIEW: with a bar 60 high across the top, 220 wide down the right, or both,
/// the corners of the cube of every size seen at home and its home button stand inside the part of the view the bar
/// leaves clear.
#[test]
fn the_cube_of_every_size_stands_inside_the_part_of_the_view_a_bar_leaves_clear() {
    let rows = [
        Clear {
            name: "a bar across the top",
            rect: ScreenRect::at(ScreenPoint { x: 0.0, y: 60.0 }, ScreenVec { x: 1000.0, y: 640.0 }),
        },
        Clear {
            name: "a bar down the right",
            rect: ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, ScreenVec { x: 780.0, y: 700.0 }),
        },
        Clear { name: "both", rect: ScreenRect::at(ScreenPoint { x: 0.0, y: 60.0 }, ScreenVec { x: 780.0, y: 640.0 }) },
    ];
    let mut faults = Vec::new();
    for row in rows {
        for size in [ViewcubeSize::Small, ViewcubeSize::Medium, ViewcubeSize::Large] {
            let cube = CubeLayout::of(row.rect, Orbit::default().basis(), size);
            let clear = row.rect;
            let inside =
                |p: ScreenPoint| p.x >= clear.min.x && p.y >= clear.min.y && p.x <= clear.max.x && p.y <= clear.max.y;
            let sign = |bit: u32| if bit == 0 { -1.0 } else { 1.0 };
            let corners: Vec<ScreenPoint> = (0..8_u32)
                .map(|k| Point3 { x: sign(k & 1), y: sign((k >> 1) & 1), z: sign((k >> 2) & 1) })
                .map(|corner| cube.project(corner).screen)
                .collect();
            let home = cube.home_button();
            let out: Vec<ScreenPoint> =
                corners.into_iter().chain([home.min, home.max]).filter(|p| !inside(*p)).collect();
            if !out.is_empty() {
                faults.push(format!("{}, {size:?}: the cube stands out of {clear:?} at {out:?}", row.name));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
