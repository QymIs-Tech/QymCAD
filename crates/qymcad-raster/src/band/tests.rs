//! BLENDING IN A BAND OF PIXELS IS EXACT, AND A GHOST SHOWS ONE LAYER: a point between opaque corners stays opaque; a
//! translucent body is seen as its nearest surface over what stands behind it, not as every face of it laid over the
//! others; a ghost behind a solid body is not seen.
//!
//! Reported behaviour: a neighbour's part shown translucent in context, a hexagonal hole through it - the walls of the
//! hole and the faces behind them heaped up darker than the rest, a mess of layers where one pane of glass was
//! expected.
//!
//! The depth is the camera's REVERSED one: nearer is larger.

use super::{Band, Rows};
use crate::ink::Ink;
use crate::marks::{Corner, ScreenTri};
use qymcad_math::Rgb;

/// The band every ghost case is laid in: 4 x 4 pixels.
const SIDE: u32 = 4;
/// A pixel inside both triangles of the square, away from their shared diagonal: row 1, column 2.
const INSIDE: usize = 6;
/// The ground under the ghosts, opaque.
const GROUND: Rgb = Rgb { r: 20, g: 20, b: 20 };
/// The colour of a ghost; it covers half of a pixel.
const GHOST: Rgb = Rgb { r: 120, g: 120, b: 120 };
/// The colour of a solid body.
const SOLID: Rgb = Rgb { r: 200, g: 10, b: 10 };

/// A square over the whole band at the reversed depth `z`, one ink at every corner.
fn square(depth: f32, ink: Ink) -> [ScreenTri; 2] {
    let side = f64::from(SIDE);
    let at = |x: f64, y: f64| Corner { x, y, z: depth, ink };
    let low_left = at(0.0, 0.0);
    let low_right = at(side, 0.0);
    let high_right = at(side, side);
    let high_left = at(0.0, side);
    [ScreenTri { corners: [low_left, low_right, high_right] }, ScreenTri { corners: [low_left, high_right, high_left] }]
}

/// What the pixel inside must come out as.
#[derive(Clone, Copy, Debug)]
enum Expect {
    /// One pane of the ghost over the ground, whatever else of the ghost stands behind it.
    OnePane,
    /// The solid body alone: the ghost behind it leaves the pixel as the solid pass drew it.
    SolidOnly,
}

/// A case: a solid body at a depth or none, the depths of the faces of one ghost, and the answer.
struct GhostCase {
    name: &'static str,
    solid: Option<f32>,
    ghost_faces: &'static [f32],
    expect: Expect,
}

const CASES: &[GhostCase] = &[
    GhostCase { name: "one face of a ghost", solid: None, ghost_faces: &[0.5], expect: Expect::OnePane },
    GhostCase {
        name: "a ghost with a face behind its front one (a wall of a hole)",
        solid: None,
        ghost_faces: &[0.3, 0.5],
        expect: Expect::OnePane,
    },
    GhostCase {
        name: "the same faces in the other order",
        solid: None,
        ghost_faces: &[0.5, 0.3],
        expect: Expect::OnePane,
    },
    GhostCase {
        name: "two faces of a ghost at one depth (a seam)",
        solid: None,
        ghost_faces: &[0.5, 0.5],
        expect: Expect::OnePane,
    },
    GhostCase { name: "a ghost behind a solid body", solid: Some(0.7), ghost_faces: &[0.5], expect: Expect::SolidOnly },
    GhostCase {
        name: "two faces of a ghost behind a solid body",
        solid: Some(0.7),
        ghost_faces: &[0.3, 0.5],
        expect: Expect::SolidOnly,
    },
];

/// The band of one case drawn: the solid pass, then the ghost pass.
fn drawn(case: &GhostCase) -> Band {
    let rows = Rows { width: SIDE, top: 0, count: SIDE };
    let mut band = Band::new(rows, Ink::opaque(GROUND));
    if let Some(z) = case.solid {
        let solid = square(z, Ink::opaque(SOLID));
        band.solid(&solid.iter().collect::<Vec<_>>());
    }
    let faces: Vec<ScreenTri> = case.ghost_faces.iter().flat_map(|z| square(*z, Ink::covering(GHOST, 0.5))).collect();
    band.ghosts(&faces.iter().collect::<Vec<_>>());
    band
}

#[test]
fn a_ghost_is_one_pane_over_what_stands_behind_it_and_a_solid_body_closes_the_pixel() {
    let one_pane = Ink::covering(GHOST, 0.5).over(Ink::opaque(GROUND)).pixel();
    let solid_only = Ink::opaque(SOLID).pixel();
    let mut wrong = Vec::new();
    for case in CASES {
        let band = drawn(case);
        let got = band.colour.get(INSIDE).map(|ink| ink.pixel());
        let want = match case.expect {
            Expect::OnePane => one_pane,
            Expect::SolidOnly => solid_only,
        };
        if got != Some(want) {
            wrong.push(format!("{}: {got:?}, expected {want:?} ({:?})", case.name, case.expect));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A POINT BETWEEN OPAQUE CORNERS IS OPAQUE: the weights of a triangle's corners add up to one only to the float, and
/// cut down instead of rounded they left 254 of coverage, a body seen through. A triangle of three opaque colours on a
/// clear ground: every pixel it covers comes out with the whole coverage.
#[test]
fn a_point_between_opaque_corners_is_opaque() {
    let rows = Rows { width: 100, top: 0, count: 80 };
    let mut band = Band::new(rows, Ink::NONE);
    let corner = |x: f64, y: f64, colour: Rgb| Corner { x, y, z: 0.5, ink: Ink::opaque(colour) };
    let tri = ScreenTri {
        corners: [
            corner(0.0, 0.0, Rgb { r: 255, g: 0, b: 0 }),
            corner(97.0, 13.0, Rgb { r: 0, g: 255, b: 0 }),
            corner(31.0, 71.0, Rgb { r: 0, g: 0, b: 255 }),
        ],
    };
    band.solid(&[&tri]);
    let covered: Vec<usize> =
        band.depth.iter().enumerate().filter(|(_, depth)| **depth > 0.0).map(|(index, _)| index).collect();
    assert!(covered.len() > 1000, "setup: the triangle covers {} pixels", covered.len());
    let short = covered.iter().filter(|index| band.colour.get(**index).is_none_or(|ink| ink.pixel().a != 255)).count();
    assert_eq!(short, 0, "{short} of {} pixels between opaque corners come out see-through", covered.len());
}
