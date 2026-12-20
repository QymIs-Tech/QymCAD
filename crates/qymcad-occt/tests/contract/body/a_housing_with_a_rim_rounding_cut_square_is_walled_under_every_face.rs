//! A HOUSING WITH A RIM ROUNDING CUT SQUARE IS WALLED UNDER EVERY FACE: a block 60 x 40 x 30, its back right upright
//! edge rounded - R3 (B), by a chord of 5 (D), the same with the front left upright R3 (F), the front right one conic
//! R3 in D and F - and its top back edge rounded R2 with the edge picked only, so the rounding is cut square where it
//! meets the upright one. Opened at the top with its tangent chain, walled 0.5, 1 and 2 inward. Where the offset of the
//! body changes which faces meet - the upright rounding moved inward stands between the back face and the end of the
//! rounding cut square - the thick solid hands back nothing, and a copy cut out of the body by hand misses a whole
//! wall (3429 mm^3 of about 4050 at 0.5). Each housing is walled sound; its walls stand within a share of the
//! walls of the plain block (the roundings take 1.2 to 2.7 % of them, a lost wall 17 %); and a recess 10 x 10 x 5 cut
//! into its bottom adds the walls round the recess exactly, met sharp at its edges and corners as every wall meets:
//! (d - t) (2 t (a + b) + 4 t^2) + (a + 2 t) (b + 2 t) t - a b t.

use qymcad_kernel_port::{
    ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletPartial, FilletRadius, FilletSection, Intent,
    ShellAsk, ShellSide, Work,
};
use qymcad_math::{Length, Point3, Relative, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The walls.
const WALLS: u64 = 100;
/// The size of the block, mm.
const SIZE: Vec3 = Vec3 { x: 60.0, y: 40.0, z: 30.0 };
/// The recess in the bottom: its sides a and b and its depth d, mm, and its corner.
const RECESS: Vec3 = Vec3 { x: 10.0, y: 10.0, z: 5.0 };
const RECESS_AT: Point3 = Point3 { x: 25.0, y: 15.0, z: 0.0 };
/// The walls asked, mm.
const THICKNESSES: [f64; 3] = [0.5, 1.0, 2.0];
/// How far the walls of a housing may stand from the walls of the plain block, as a share of them.
const NEAR_THE_BLOCK: f64 = 0.05;
/// How near the walls round the recess stand to the drawing, mm^3: the wall by its slabs measured 5e-4 off it.
const WITHIN: f64 = 1e-3;

/// The middles of the edges rounded.
const BACK_TOP: Point3 = Point3 { x: 30.0, y: 40.0, z: 30.0 };
const BACK_RIGHT: Point3 = Point3 { x: 60.0, y: 40.0, z: 15.0 };
const FRONT_LEFT: Point3 = Point3 { x: 0.0, y: 0.0, z: 15.0 };
const FRONT_RIGHT: Point3 = Point3 { x: 60.0, y: 0.0, z: 15.0 };

/// A rounding of one edge of a housing.
struct Rounding {
    at: Point3,
    radius: FilletRadius,
    section: FilletSection,
}

/// A housing: its name and its roundings in the order they are laid.
struct Housing {
    name: &'static str,
    roundings: Vec<Rounding>,
}

/// Whether the housing has the recess in its bottom.
#[derive(Clone, Copy, Debug)]
enum Bottom {
    Plain,
    Recessed,
}

/// A circular rounding of `radius` at `at`.
fn circular(at: Point3, radius: f64) -> Rounding {
    Rounding { at, radius: FilletRadius::Constant { radius: Length::mm(radius) }, section: FilletSection::Circular }
}

/// A conic rounding R3 of rho 0.5 at `at`.
fn conic(at: Point3) -> Rounding {
    Rounding {
        at,
        radius: FilletRadius::Constant { radius: Length::mm(3.0) },
        section: FilletSection::Conic { rho: Relative { share: 0.5 } },
    }
}

/// A rounding by a chord of 5 at `at`.
fn by_chord(at: Point3) -> Rounding {
    Rounding { at, radius: FilletRadius::Chord { width: Length::mm(5.0) }, section: FilletSection::Circular }
}

/// The housings of the table.
fn housings() -> Vec<Housing> {
    vec![
        Housing { name: "B", roundings: vec![circular(BACK_RIGHT, 3.0), circular(BACK_TOP, 2.0)] },
        Housing { name: "D", roundings: vec![by_chord(BACK_RIGHT), conic(FRONT_RIGHT), circular(BACK_TOP, 2.0)] },
        Housing {
            name: "F",
            roundings: vec![
                circular(FRONT_LEFT, 3.0),
                by_chord(BACK_RIGHT),
                conic(FRONT_RIGHT),
                circular(BACK_TOP, 2.0),
            ],
        },
    ]
}

/// `housing` built in `k`, its bottom as `bottom` says; the key of the body.
fn built(k: &mut Kernel, housing: &Housing, bottom: Bottom) -> u64 {
    k.apply(Ask::new_body(BLOCK, block_at(SIZE, Point3::ORIGIN, Combine::NewBody))).expect("the block");
    let mut body = BLOCK;
    for rounding in &housing.roundings {
        let edge = k.edge(body, rounding.at);
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: rounding.radius.clone(),
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: rounding.section,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: body + 1, from: body }, work, Intent::ChangesFaces))
            .unwrap_or_else(|r| panic!("{}: the rounding at {:?} refused: {r:?}", housing.name, rounding.at));
        body += 1;
    }
    if let Bottom::Recessed = bottom {
        let recess = block_at(RECESS, RECESS_AT, Combine::Cut);
        k.apply(Ask::on(Lands { body: body + 1, from: body }, recess, Intent::RemovesVolumeInside))
            .expect("the recess");
        body += 1;
    }
    body
}

/// The walls of `housing` with `bottom`, `t` inward, opened at the top with its tangent chain: their volume.
fn walls(housing: &Housing, bottom: Bottom, t: f64) -> f64 {
    let mut k = Kernel::new();
    let body = built(&mut k, housing, bottom);
    let top = k.face(body, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 30.0, y: 20.0, z: 30.0 });
    let work = Work::Shell(ShellAsk {
        reach: ChainReach::Tangent,
        thickness: Length::mm(t),
        side: ShellSide::Inward,
        open: vec![top],
    });
    k.apply(Ask::on(Lands { body: WALLS, from: body }, work, Intent::RemovesVolumeInside))
        .unwrap_or_else(|r| panic!("{} {bottom:?} walled {t}: refused: {r:?}", housing.name));
    assert!(k.sound(WALLS), "{} {bottom:?} walled {t}: not sound", housing.name);
    k.volume(WALLS)
}

/// The walls of the plain block opened at the top, `t` inward.
fn walls_of_the_block(t: f64) -> f64 {
    SIZE.x * SIZE.y * SIZE.z - (SIZE.x - 2.0 * t) * (SIZE.y - 2.0 * t) * (SIZE.z - t)
}

/// What the recess adds to the walls `t` inward: the ring round its sides above the bottom wall, the cap over its
/// floor, less the bottom wall it takes the place of.
fn walls_round_the_recess(t: f64) -> f64 {
    let ring = (RECESS.z - t) * (2.0 * t * (RECESS.x + RECESS.y) + 4.0 * t * t);
    let cap = (RECESS.x + 2.0 * t) * (RECESS.y + 2.0 * t) * t;
    ring + cap - RECESS.x * RECESS.y * t
}

#[test]
fn every_housing_with_a_rim_rounding_cut_square_is_walled_under_every_face_at_every_thickness() {
    for housing in housings() {
        for t in THICKNESSES {
            let plain = walls(&housing, Bottom::Plain, t);
            let block = walls_of_the_block(t);
            assert!(
                (plain / block - 1.0).abs() < NEAR_THE_BLOCK,
                "{} walled {t}: {plain} mm^3 against {block} of the plain block",
                housing.name
            );
            let recessed = walls(&housing, Bottom::Recessed, t);
            let added = recessed - plain;
            let drawn = walls_round_the_recess(t);
            assert!(
                (added - drawn).abs() < WITHIN,
                "{} walled {t}: the recess adds {added}, drawn {drawn}",
                housing.name
            );
        }
    }
}
