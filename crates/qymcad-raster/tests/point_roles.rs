//! The points of a sketch are painted by roles of their own, apart from the state colours of the window: a change of
//! "free" in the window's captions leaves the free points as they are, and a change of the free point's role repaints
//! them. A table over the three points of a sketch by state.

use qymcad_math::Rgb;
use qymcad_raster::{OverlayRole, role_colour};
use qymcad_scheme::{Palette, Role, dark};

/// A point of a sketch by its state, the role of the scheme that paints it, and the state colour of the window it
/// must not follow.
struct PointRow {
    shown: OverlayRole,
    own: Role,
    window: Role,
}

const POINTS: &[PointRow] = &[
    PointRow { shown: OverlayRole::SketchPointFree, own: Role::SketchPointFree, window: Role::Underdefined },
    PointRow { shown: OverlayRole::SketchPointHeld, own: Role::SketchPointDefined, window: Role::Ok },
    PointRow { shown: OverlayRole::SketchPointArguing, own: Role::SketchPointConflict, window: Role::ErrorMild },
];

const PROBE: Rgb = Rgb { r: 1, g: 2, b: 3 };

fn own_scheme() -> Palette {
    dark().copy(&[], "probe").expect("a copy of the dark scheme")
}

#[test]
fn every_point_of_a_sketch_follows_its_own_role_and_not_the_state_colour_of_the_window() {
    let mut wrong = Vec::new();
    for point in POINTS {
        let mut scheme = own_scheme();
        let before = role_colour(point.shown, &scheme);
        scheme.set_colour(point.window, PROBE).expect("an own scheme takes a colour");
        if role_colour(point.shown, &scheme) != before {
            wrong.push(format!("{:?} follows the window's {:?}", point.shown, point.window));
        }
        scheme.set_colour(point.own, PROBE).expect("an own scheme takes a colour");
        if role_colour(point.shown, &scheme) != PROBE {
            wrong.push(format!("{:?} does not follow {:?}", point.shown, point.own));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
