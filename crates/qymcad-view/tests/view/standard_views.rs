//! The named table of standard views and the zones of the view cube: every zone turns to its own table entry, the home
//! view is one entry, and the zone under the pointer is the one drawn there.

use std::collections::HashSet;

use qymcad_math::{Angle, Point3, Unit3, Vec3};
use qymcad_settings::ViewcubeSize;
use qymcad_view::{
    CubeEdge, CubeLayout, Octant, Orbit, ScreenPoint, ScreenRect, ScreenVec, StandardView, ZoneKind, orbit_of,
    viewcube_zone_at, viewcube_zones,
};

/// Every standard view but home.
fn every_view() -> Vec<StandardView> {
    let mut out: Vec<StandardView> = StandardView::FACES.to_vec();
    out.extend(CubeEdge::ALL.into_iter().map(StandardView::Edge));
    out.extend(Octant::ALL.into_iter().map(StandardView::Corner));
    out
}

/// Whether a difference of two directions is nothing.
pub(crate) fn tiny(difference: Vec3) -> bool {
    difference.length() < 1e-9
}

pub(crate) fn viewport() -> ScreenRect {
    ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, ScreenVec { x: 1000.0, y: 700.0 })
}

#[test]
fn the_cube_has_one_zone_for_each_of_the_26_standard_views() {
    let zones = viewcube_zones();
    assert_eq!(zones.len(), 26);
    let views: HashSet<StandardView> = zones.iter().map(|zone| zone.view).collect();
    assert_eq!(views, every_view().into_iter().collect::<HashSet<_>>());
    for zone in zones {
        assert!(tiny(zone.view.direction().get() - zone.dir.get()), "{:?}", zone.view);
        let expected_kind = match zone.view {
            StandardView::Edge(_) => ZoneKind::Edge,
            StandardView::Corner(_) => ZoneKind::Corner,
            StandardView::Front
            | StandardView::Back
            | StandardView::Top
            | StandardView::Bottom
            | StandardView::Left
            | StandardView::Right
            | StandardView::Home => ZoneKind::Face,
        };
        assert_eq!(zone.kind, expected_kind);
        let corners = match zone.kind {
            ZoneKind::Face => 8,
            ZoneKind::Edge => 4,
            ZoneKind::Corner => 6,
        };
        assert_eq!(zone.polygon.len(), corners, "{:?}", zone.view);
        assert_eq!(zone.caption.is_some(), zone.kind == ZoneKind::Face, "{:?}", zone.view);
        for p in &zone.polygon {
            assert!(p.to_vec().dot(zone.dir.get()) > 0.0, "a corner of {:?} lies behind its own zone", zone.view);
        }
    }
}

#[test]
fn every_standard_view_puts_the_eye_on_its_direction_with_no_tilt() {
    for view in every_view() {
        let orbit = orbit_of(view);
        let basis = orbit.basis();
        assert!(tiny(basis.forward.get() + view.direction().get()), "{view:?}");
        assert!(orbit.roll.to_radians().abs() < 1e-12);
    }
}

#[test]
fn home_is_the_front_right_top_corner_of_the_table() {
    assert_eq!(StandardView::HOME_IS, StandardView::Corner(Octant::FrontRightTop));
    assert_eq!(orbit_of(StandardView::Home), orbit_of(StandardView::HOME_IS));
    let home = orbit_of(StandardView::Home);
    assert!((home.yaw.to_radians() - Angle::degrees(-45.0).to_radians()).abs() < 1e-12);
    assert!((home.pitch.to_radians() - (1.0_f64 / 3.0_f64.sqrt()).asin()).abs() < 1e-12);
}

#[test]
fn the_top_view_keeps_x_right_and_y_up_and_the_front_view_keeps_z_up() {
    let top = orbit_of(StandardView::Top).basis();
    assert!(tiny(top.right.get() - Unit3::X.get()));
    assert!(tiny(top.up.get() - Unit3::Y.get()));
    let front = orbit_of(StandardView::Front).basis();
    assert!(tiny(front.right.get() - Unit3::X.get()));
    assert!(tiny(front.up.get() - Unit3::Z.get()));
}

#[test]
fn a_click_on_the_middle_of_each_zone_seen_square_on_takes_that_zone() {
    for zone in viewcube_zones() {
        let cube = CubeLayout::of(viewport(), orbit_of(zone.view).basis(), ViewcubeSize::Medium);
        let hit = viewcube_zone_at(&cube, cube.centre).map(|zone| zone.view);
        assert_eq!(hit, Some(zone.view), "the middle of the cube seen from {:?}", zone.view);
    }
}

#[test]
fn the_far_side_of_the_cube_is_never_taken() {
    let cube = CubeLayout::of(viewport(), orbit_of(StandardView::Home).basis(), ViewcubeSize::Large);
    for column in -20..=20 {
        for row in -20..=20 {
            let s = ScreenPoint {
                x: cube.centre.x + f64::from(column) * cube.size / 15.0,
                y: cube.centre.y + f64::from(row) * cube.size / 15.0,
            };
            if let Some(zone) = viewcube_zone_at(&cube, s) {
                assert!(zone.faces_eye(&cube), "{:?} is on the far side", zone.view);
            }
        }
    }
    let far = ScreenPoint { x: cube.centre.x + cube.size * 3.0, y: cube.centre.y };
    assert!(viewcube_zone_at(&cube, far).is_none(), "a point off the cube took a zone");
}

#[test]
fn the_cube_stands_in_the_top_right_corner_with_the_home_button_below_it() {
    let rect = viewport();
    for size in [ViewcubeSize::Small, ViewcubeSize::Medium, ViewcubeSize::Large] {
        let cube = CubeLayout::of(rect, Orbit::default().basis(), size);
        assert!(cube.centre.x > rect.centre().x && cube.centre.y < rect.centre().y, "{size:?}");
        assert!(rect.contains(ScreenPoint { x: cube.centre.x + cube.size, y: cube.centre.y - cube.size }));
        let home = cube.home_button();
        assert!(home.min.y > cube.centre.y + cube.size, "{size:?}");
        assert!((home.centre().x - cube.centre.x).abs() < 1e-9);
    }
    let small = CubeLayout::of(rect, Orbit::default().basis(), ViewcubeSize::Small).size;
    let large = CubeLayout::of(rect, Orbit::default().basis(), ViewcubeSize::Large).size;
    assert!(small < large);
}

#[test]
fn a_cube_point_lands_where_its_zone_is_drawn() {
    let cube = CubeLayout::of(viewport(), orbit_of(StandardView::Front).basis(), ViewcubeSize::Medium);
    let front_middle = cube.project(Point3 { x: 0.0, y: -1.0, z: 0.0 });
    assert!(front_middle.screen.distance(cube.centre) < 1e-9);
    let top_edge = cube.project(Point3 { x: 0.0, y: -1.0, z: 1.0 });
    assert!((top_edge.screen.y - (cube.centre.y - cube.size)).abs() < 1e-9, "up on the cube is up on screen");
}
