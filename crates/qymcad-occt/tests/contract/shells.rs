//! WALLS ON EVERY SIDE: a block of 10 opened on top, walled 2 inward, outward and centred on its surface. Inward the
//! wall holds the block less the cavity; outward it holds the skin round the block, the block its cavity, the box grown
//! by 2 on every side but the open top, its walls meeting sharp; centred it holds the half of each, the box grown by 1.
//! An outward wall holds less than the block and is still a wall, and a centred one holds both halves. A wall thicker
//! than a round of the block meets sharp behind the round.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, BoxReading, Intent, Question, RefusalReason, ShellAsk, ShellSide, Work};
use qymcad_math::{Box3, Point3, Span3, Vec3};

use super::fixture::{Ask, Kernel, Lands, Within, near};

/// The block.
const BLOCK: u64 = 1;
/// The wall.
const WALL: u64 = 2;

/// A wall as built: its volume and its box.
struct Walled {
    volume: f64,
    span: Span3,
}

/// The way the top of the block looks.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

/// The block of 10 at the origin walled `thickness` to `side`, opened on top.
fn walled(side: ShellSide, thickness: f64) -> Walled {
    walled_open(side, thickness, &[UP])
}

/// The block of 10 at the origin walled `thickness` to `side`, opened at the faces looking the ways `open`.
fn walled_open(side: ShellSide, thickness: f64, open: &[Vec3]) -> Walled {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let open = open
        .iter()
        .map(|&out| k.face(BLOCK, out, Point3 { x: 5.0 + 5.0 * out.x, y: 5.0 + 5.0 * out.y, z: 5.0 + 5.0 * out.z }))
        .collect();
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(thickness),
        side,
        open,
    });
    k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces))
        .unwrap_or_else(|r| panic!("{side:?}: the wall refused: {r:?}"));
    let Answer::Bounds(Box3::Spanned(span)) =
        k.ask(&Question::Bounds { body: BodyKey::from_bits(WALL), reading: BoxReading::Exact })
    else {
        panic!("the box of the wall")
    };
    Walled { volume: k.volume(WALL), span }
}

/// The skin of a block of 10 opened on top walled `t` outward, its walls meeting sharp as the walls of a pro-CAD shell
/// do: the box grown by `t` on every side but the top, less the block. Rounded joins held 1268.1 mm^3 at `t` = 2.
fn skin(t: f64) -> f64 {
    (10.0 + 2.0 * t) * (10.0 + 2.0 * t) * (10.0 + t) - 1000.0
}

#[test]
fn a_wall_inward_holds_the_block_less_its_cavity() {
    let Walled { volume: v, span: b } = walled(ShellSide::Inward, 2.0);
    assert!(near(v, Within { expected: 1000.0 - 6.0 * 6.0 * 8.0, tolerance: 1e-3 }), "inward 2: {v}");
    assert!(b.min.x > -1e-6 && b.max.z < 10.0 + 1e-6, "inward the box stays the block's: {b:?}");
}

#[test]
fn a_wall_outward_holds_the_skin_round_the_block() {
    let Walled { volume: v, span: b } = walled(ShellSide::Outward, 2.0);
    assert!(near(v, Within { expected: skin(2.0), tolerance: 1e-3 }), "outward 2 holds {v:.3}, not {:.3}", skin(2.0));
    assert!(
        (b.min.x + 2.0).abs() < 1e-3 && (b.min.z + 2.0).abs() < 1e-3 && b.max.z < 10.0 + 1e-3,
        "outward the box grows by 2 but at the open top: {b:?}"
    );
}

/// A block opened at every face but the lowest is a slab under it or in it, `t` thick, and of a volume above zero: a
/// slab turned inside out weighs -100 mm^3 and is no wall.
#[test]
fn a_block_opened_at_five_faces_is_walled_to_a_slab_of_its_volume() {
    let way = |x: f64, y: f64| Vec3 { x, y, z: 0.0 };
    let open = [UP, way(1.0, 0.0), way(-1.0, 0.0), way(0.0, 1.0), way(0.0, -1.0)];
    for side in [ShellSide::Inward, ShellSide::Outward] {
        for t in [0.5, 1.0, 2.0] {
            let v = walled_open(side, t, &open).volume;
            assert!(near(v, Within { expected: 100.0 * t, tolerance: 1e-6 }), "{side:?} {t}: the slab holds {v}");
        }
    }
}

#[test]
fn a_wall_centred_holds_half_inward_and_half_outward() {
    let Walled { volume: v, span: b } = walled(ShellSide::Centred, 2.0);
    let want = 1000.0 - 8.0 * 8.0 * 9.0 + skin(1.0);
    assert!(near(v, Within { expected: want, tolerance: 1e-3 }), "centred 2 holds {v:.3}, not {want:.3}");
    assert!(
        (b.min.x + 1.0).abs() < 1e-3 && b.max.z < 10.0 + 1e-3,
        "centred the box grows by 1 but at the open top: {b:?}"
    );
}

#[test]
fn a_wall_thicker_than_a_round_meets_sharp_behind_it() {
    // the block 40 x 40 x 30 with one upright edge rounded R4, opened on top and walled 10 inward: the round is
    // swallowed by the wall, whose inner corner stands sharp - the block less the round less the cavity 20 x 20 x 20
    let mut k = Kernel::new();
    let block = super::fixture::block_at(
        Vec3 { x: 40.0, y: 40.0, z: 30.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let edge = k.edge(BLOCK, Point3 { x: 40.0, y: 40.0, z: 15.0 });
    k.apply(Ask::on(Lands { body: 3, from: BLOCK }, super::matrix::fillet(vec![edge], 4.0), Intent::ChangesFaces))
        .expect("the round");
    let top = k.face(3, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 20.0, y: 20.0, z: 30.0 });
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(10.0),
        side: ShellSide::Inward,
        open: vec![top],
    });
    let walled = k.apply(Ask::on(Lands { body: WALL, from: 3 }, work, Intent::ChangesFaces));
    let want = 48000.0 - 30.0 * (16.0 - 4.0 * PI) - 8000.0;
    let v = walled.as_ref().map(|_| k.volume(WALL));
    assert!(
        v.as_ref().is_ok_and(|v| near(*v, Within { expected: want, tolerance: 1e-3 })),
        "walled 10: {v:?}, not {want:.3}"
    );
}

/// The block 40 x 30 x 20 of [`a_wall_of_any_thickness_on_a_rounded_and_bevelled_block_holds_its_volume`]: one upright
/// edge rounded R2, another bevelled 2, opened on top.
const ROUNDED_AND_BEVELLED: Box3Size = Box3Size { long: 40.0, wide: 30.0, high: 20.0 };

/// The sides of a block, mm.
#[derive(Clone, Copy)]
struct Box3Size {
    long: f64,
    wide: f64,
    high: f64,
}

/// The round and the bevel of its edges, mm.
const ROUND: f64 = 2.0;
/// The leg of the bevel.
const BEVEL: f64 = 2.0;

/// The volume of the wall of `t` to `side` on the rounded and bevelled block, by the areas of its sections: a corner
/// rounded r takes (1 - pi/4) r^2 off the section, a bevel of leg c takes c^2 / 2. Inward the round of the inner corner
/// is R - t, nought past it, and the bevel's plane moved in by t cuts the inner corner at a leg of c - (2 - sqrt 2) t;
/// outward the round grows to R + t and the bevel's leg to c + (2 - sqrt 2) t, the walls meeting sharp.
fn wall_of(t: f64, side: ShellSide) -> f64 {
    let Box3Size { long, wide, high } = ROUNDED_AND_BEVELLED;
    let k = 1.0 - PI / 4.0;
    let s = 2.0 - 2.0_f64.sqrt();
    let body = (long * wide - k * ROUND * ROUND - BEVEL * BEVEL / 2.0) * high;
    match side {
        ShellSide::Inward => {
            let round = (ROUND - t).max(0.0);
            let leg = (BEVEL - s * t).max(0.0);
            let inner = (long - 2.0 * t) * (wide - 2.0 * t) - k * round * round - leg * leg / 2.0;
            body - inner * (high - t)
        }
        ShellSide::Outward | ShellSide::Centred => {
            let round = ROUND + t;
            let leg = BEVEL + s * t;
            let grown = (long + 2.0 * t) * (wide + 2.0 * t) - k * round * round - leg * leg / 2.0;
            grown * (high + t) - body
        }
    }
}

/// A WALL OF ANY THICKNESS ON A ROUNDED AND BEVELLED BLOCK HOLDS ITS VOLUME: the block 40 x 30 x 20 with one upright
/// edge rounded R2 and another bevelled 2, opened on top, walled 1, 2 and 3 inward and outward - every wall lands and
/// holds the volume its sections give ([`wall_of`]): inward at 2 and 3 the round is swallowed and its inner corner
/// stands sharp, the bevel's inner face narrower. Reported behaviour: walls of 1 and 3 inward built and a wall of 2,
/// the radius of the round, was refused, while outward 2 built.
#[test]
fn a_wall_of_any_thickness_on_a_rounded_and_bevelled_block_holds_its_volume() {
    use qymcad_kernel_port::{ChamferAsk, ChamferSize, EdgeChoice};
    let Box3Size { long, wide, high } = ROUNDED_AND_BEVELLED;
    let mut faults = Vec::new();
    for t in [1.0, 2.0, 3.0] {
        for side in [ShellSide::Inward, ShellSide::Outward] {
            let mut k = Kernel::new();
            let block = super::fixture::block_at(
                Vec3 { x: long, y: wide, z: high },
                Point3::ORIGIN,
                qymcad_kernel_port::Combine::NewBody,
            );
            k.apply(Ask::new_body(BLOCK, block)).expect("the block");
            let rounded = k.edge(BLOCK, Point3 { x: long, y: wide, z: high / 2.0 });
            k.apply(Ask::on(
                Lands { body: 3, from: BLOCK },
                super::matrix::fillet(vec![rounded], ROUND),
                Intent::ChangesFaces,
            ))
            .expect("the round");
            let bevelled = k.edge(3, Point3 { x: 0.0, y: 0.0, z: high / 2.0 });
            let bevel = Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: vec![bevelled] },
                size: ChamferSize::Equal { leg: qymcad_math::Length::mm(BEVEL) },
                sets: Vec::new(),
                turned: Vec::new(),
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::ChamferCorner::Flat,
                partial: qymcad_kernel_port::FilletPartial::Whole,
                spans: Vec::new(),
            });
            k.apply(Ask::on(Lands { body: 4, from: 3 }, bevel, Intent::ChangesFaces)).expect("the bevel");
            let top = k.face(4, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: long / 2.0, y: wide / 2.0, z: high });
            let work = Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: qymcad_math::Length::mm(t),
                side,
                open: vec![top],
            });
            let want = wall_of(t, side);
            match k.apply(Ask::on(Lands { body: WALL, from: 4 }, work, Intent::ChangesFaces)) {
                Ok(_) => {
                    let v = k.volume(WALL);
                    if !near(v, Within { expected: want, tolerance: 1e-3 }) {
                        faults.push(format!("{side:?} {t}: holds {v:.4}, not {want:.4}"));
                    }
                }
                Err(refusal) => faults.push(format!("{side:?} {t}: refused {:?}", refusal.reason)),
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A WALL INWARD GOES AWAY FROM A HOLE: a block of 20 drilled through R1 at its middle, opened on top and walled 3
/// inward, is built, or refused for anything but a wall thicker than a rounding - the hole is no rounding the wall goes
/// into. Reported behaviour: such a refusal said "thicker than the smallest rounding (1)", the radius of the hole.
#[test]
fn a_wall_inward_is_never_refused_as_thicker_than_a_hole() {
    let mut k = Kernel::new();
    let plate = super::fixture::block_at(
        Vec3 { x: 20.0, y: 20.0, z: 20.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(3, plate)).expect("the block");
    let hole = super::fixture::rod_at(
        super::fixture::Rod { radius: 1.0, height: 20.0 },
        Point3 { x: 10.0, y: 10.0, z: 0.0 },
        qymcad_kernel_port::Combine::Cut,
    );
    k.apply(Ask::on(Lands { body: BLOCK, from: 3 }, hole, Intent::RemovesVolumeInside)).expect("the hole");
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 3.0, y: 3.0, z: 20.0 });
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(3.0),
        side: ShellSide::Inward,
        open: vec![top],
    });
    let came = k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces));
    assert!(
        !matches!(&came, Err(refused) if matches!(refused.reason, RefusalReason::ShellThicknessOverRound { .. })),
        "the hole was said to be a rounding the wall is thicker than: {came:?}"
    );
}

/// A WALL INWARD OVER ROUNDINGS: a block of 10 with every edge rounded R1, opened on top and walled 2 inward, is built
/// sound, its inner edges sharp where the roundings were swallowed, as a pro-CAD shell builds it.
#[test]
fn a_wall_inward_over_roundings_it_swallows_is_built_sound() {
    let mut k = Kernel::new();
    k.block(3, 10.0, Point3::ORIGIN);
    let rounded = super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Every, 1.0);
    k.apply(Ask::on(Lands { body: BLOCK, from: 3 }, rounded, Intent::ChangesFaces)).expect("the roundings");
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(2.0),
        side: ShellSide::Inward,
        open: vec![top],
    });
    k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces)).expect("the wall over roundings");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(WALL) });
    let wall = k.volume(WALL);
    assert!(
        matches!(sound, Answer::Validity(qymcad_kernel_port::Validity::Sound)) && wall > 0.0 && wall < k.volume(BLOCK),
        "{sound:?}, wall {wall}"
    );
}

/// A WALL BESIDE A BEVEL OF THE OPEN FACE: a block of 10 with its four top edges bevelled 1, opened on top and walled 2
/// inward - the open top stays where it is, so the wall under each bevel stands its full 2 from it: the inner bevel
/// runs z = x + 9 - 2 sqrt 2 from the inner wall x = 2 to the open top, of leg a = 2 sqrt 2 - 1 each way, and the
/// cavity is the box 6 x 6 x 8 less four prisms of a^2 / 2 along 6, the corners where two meet counted once (a^3 / 3
/// each): 288 - 12 a^2 + 4 a^3 / 3, some 256.03 mm^3. Reported behaviour: the opening cut by a prism of the open face's
/// image left the wall under each bevel 0.71 thick and the cavity a square box of 288.
#[test]
fn a_wall_beside_a_bevel_of_the_open_face_keeps_its_thickness_under_the_bevel() {
    let mut k = Kernel::new();
    k.block(3, 10.0, Point3::ORIGIN);
    let at = [
        Point3 { x: 5.0, y: 0.0, z: 10.0 },
        Point3 { x: 10.0, y: 5.0, z: 10.0 },
        Point3 { x: 5.0, y: 10.0, z: 10.0 },
        Point3 { x: 0.0, y: 5.0, z: 10.0 },
    ];
    let edges = at.iter().map(|p| k.edge(3, *p)).collect();
    let bevel = super::cross_shapes::chamfer(qymcad_kernel_port::EdgeChoice::Named { edges }, 1.0);
    k.apply(Ask::on(Lands { body: BLOCK, from: 3 }, bevel, Intent::ChangesFaces)).expect("the bevels");
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(2.0),
        side: ShellSide::Inward,
        open: vec![top],
    });
    k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces)).expect("the wall");
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(WALL) });
    let cavity = k.volume(BLOCK) - k.volume(WALL);
    let a = 2.0 * std::f64::consts::SQRT_2 - 1.0;
    let want = 288.0 - 12.0 * a * a + 4.0 * a * a * a / 3.0;
    assert!(
        matches!(sound, Answer::Validity(qymcad_kernel_port::Validity::Sound))
            && near(cavity, Within { expected: want, tolerance: 1e-3 }),
        "{sound:?}, cavity {cavity}, not {want}"
    );
}

/// A WALL OUTWARD OVER A CONCAVE ROUNDING IT SWALLOWS: a plate 20 x 20 x 5 with a boss 10 x 10 x 5 on it, the four
/// edges of the boss's root rounded R1 (concave), opened at the top of the boss and walled 2 outward - the rounding's
/// offset outward turns inside out, the rounding is taken off the copy grown, and the wall is built sound round the
/// body.
#[test]
fn a_wall_outward_over_a_concave_rounding_it_swallows_is_built() {
    let mut k = Kernel::new();
    let plate = super::fixture::block_at(
        Vec3 { x: 20.0, y: 20.0, z: 5.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(3, plate)).expect("the plate");
    let boss = super::fixture::block_at(
        Vec3 { x: 10.0, y: 10.0, z: 5.0 },
        Point3 { x: 5.0, y: 5.0, z: 5.0 },
        qymcad_kernel_port::Combine::Add,
    );
    k.apply(Ask::on(Lands { body: 4, from: 3 }, boss, Intent::AddsVolume)).expect("the boss");
    let at = [
        Point3 { x: 10.0, y: 5.0, z: 5.0 },
        Point3 { x: 15.0, y: 10.0, z: 5.0 },
        Point3 { x: 10.0, y: 15.0, z: 5.0 },
        Point3 { x: 5.0, y: 10.0, z: 5.0 },
    ];
    let edges = at.iter().map(|p| k.edge(4, *p)).collect();
    let rounded = super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges }, 1.0);
    k.apply(Ask::on(Lands { body: BLOCK, from: 4 }, rounded, Intent::ChangesFaces)).expect("the root rounded");
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 10.0, y: 10.0, z: 10.0 });
    let work = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: qymcad_math::Length::mm(2.0),
        side: ShellSide::Outward,
        open: vec![top],
    });
    let came = k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces));
    let sound = came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(WALL) }));
    // the wall grows the plate by 2 every way but up, and its rim stands level with the open top of the boss
    // asked only of a wall that landed: the refusal is what a wall that did not land tells
    let bounds = came
        .as_ref()
        .ok()
        .map(|_| k.ask(&Question::Bounds { body: BodyKey::from_bits(WALL), reading: BoxReading::Exact }));
    let span = if let Some(Answer::Bounds(Box3::Spanned(span))) = bounds { Some(span) } else { None };
    let grown =
        span.is_some_and(|b| (b.min.x + 2.0).abs() < 1e-3 && (b.min.z + 2.0).abs() < 1e-3 && b.max.z < 10.0 + 1e-3);
    assert!(
        matches!(sound, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound))) && grown,
        "{:?}, {sound:?}, {span:?}",
        came.err()
    );
}

/// The outline of a plate with bosses on its corners.
#[derive(Clone, Copy, Debug)]
enum Outline {
    /// 60 x 40, the bosses on three of its corners.
    Rectangle,
    /// An equilateral triangle of side 60, a boss on each corner.
    Triangle,
}

/// The feet of the bosses, where they stand on the top of the plate.
#[derive(Clone, Copy, Debug)]
enum Feet {
    Sharp,
    /// Rounded R1.
    Rounded,
}

impl Outline {
    /// The corners the bosses stand on.
    fn corners(self) -> [Point3; 3] {
        let tip = match self {
            Outline::Rectangle => Point3 { x: 30.0, y: 40.0, z: 0.0 },
            Outline::Triangle => Point3 { x: 30.0, y: 30.0 * 3f64.sqrt(), z: 0.0 },
        };
        [Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 60.0, y: 0.0, z: 0.0 }, tip]
    }

    /// A point of the top of the plate away from the bosses.
    fn inside(self) -> Point3 {
        match self {
            Outline::Rectangle => Point3 { x: 30.0, y: 15.0, z: PLATE_TOP },
            Outline::Triangle => Point3 { x: 30.0, y: 10.0 * 3f64.sqrt(), z: PLATE_TOP },
        }
    }

    /// The plate, 10 thick, on the table.
    fn plate(self) -> Work {
        match self {
            Outline::Rectangle => super::fixture::block_at(
                Vec3 { x: 60.0, y: 40.0, z: PLATE_TOP },
                Point3::ORIGIN,
                qymcad_kernel_port::Combine::NewBody,
            ),
            Outline::Triangle => {
                let [a, b, c] = self.corners().map(Point3::flat);
                let side = |from, to| qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to });
                let sides = [side(a, b), side(b, c), side(c, a)];
                Work::Prism(qymcad_kernel_port::PrismAsk {
                    profiles: super::fixture::on_table(qymcad_curve2::wire::encode_curves(&sides)),
                    reach: super::merges::up(PLATE_TOP),
                    combine: qymcad_kernel_port::Combine::NewBody,
                })
            }
        }
    }
}

/// A row of the walls of a plate with bosses: its feet, and whether it is walled as built or as its image.
struct Walls {
    feet: Feet,
    mirrored: Mirrored,
}

/// The body a row walls and a point amid the top it opens.
struct WalledTop {
    from: u64,
    inside: Point3,
}

/// Whether a plate with bosses is walled as built or as its mirror image.
#[derive(Clone, Copy, Debug)]
enum Mirrored {
    AsBuilt,
    Through,
}

/// The height of the top of a plate with bosses, mm.
const PLATE_TOP: f64 = 10.0;
/// The radius of a boss, mm.
const BOSS_RADIUS: f64 = 8.0;

/// The plate of `outline` with a boss R8, 20 high, on each of its corners, grown into it, its feet as `feet` asks;
/// the body it landed as.
fn plate_with_bosses(k: &mut Kernel, outline: Outline, feet: Feet) -> u64 {
    k.apply(Ask::new_body(1, outline.plate())).expect("the plate");
    let mut from = 1;
    for at in outline.corners() {
        let into = from + 1;
        let rod = super::fixture::Rod { radius: BOSS_RADIUS, height: 20.0 };
        let boss = super::fixture::rod_at(rod, at, qymcad_kernel_port::Combine::Add);
        k.apply(Ask::on(Lands { body: into, from }, boss, Intent::AddsVolume)).expect("a boss");
        from = into;
    }
    if let Feet::Rounded = feet {
        // the feet: the arcs on the top of the plate R8 off a corner
        let foot = |p: Point3| {
            (p.z - PLATE_TOP).abs() < 1e-6
                && outline.corners().iter().any(|c| ((p.x - c.x).hypot(p.y - c.y) - BOSS_RADIUS).abs() < 1e-3)
        };
        let edges = k.edges(from).into_iter().filter(|e| foot(e.edge.middle)).map(|e| e.edge.name).collect();
        let rounded = super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges }, 1.0);
        let into = from + 1;
        k.apply(Ask::on(Lands { body: into, from }, rounded, Intent::ChangesFaces)).expect("the feet rounded");
        from = into;
    }
    from
}

/// The wall of the plate with bosses as measured, where it is: the rectangle with sharp feet, the bosses hollowed with
/// the plate, lies between a model leaving out the walls of the bosses under the open rim (12285.6 mm^3) and one
/// rounding the cavity at 2 (13094.6; a sampling of 400000 points gives 13120 on a body sampled 34060 of 34053.1) -
/// the middle of the two within half their span.
fn measured_wall(outline: Outline, feet: Feet) -> Option<Within> {
    match outline {
        Outline::Rectangle => match feet {
            Feet::Sharp => Some(Within { expected: f64::midpoint(12_285.6, 13_094.6), tolerance: 404.5 }),
            Feet::Rounded => None,
        },
        Outline::Triangle => None,
    }
}

/// A PLATE WITH BOSSES STANDING ABOVE IT IS WALLED FROM ITS TOP: a plate 10 thick, a rectangle 60 x 40 or a triangle
/// of side 60, with a round boss R8, 20 high, standing on each of three corners and grown into it, the feet of the
/// bosses sharp or rounded R1, opened at the top of the plate and walled 2 inward - built sound, holding less than the
/// body, the rectangle with sharp feet as much as measured ([`measured_wall`]). Reported behaviour: refused, "the
/// result is no whole body and could not be mended", on such parts of the person's own; with the feet rounded,
/// "cannot be built".
#[test]
fn a_plate_with_bosses_above_it_is_walled_from_its_top() {
    let mut faults = Vec::new();
    for outline in [Outline::Rectangle, Outline::Triangle] {
        let rows = [
            Walls { feet: Feet::Sharp, mirrored: Mirrored::AsBuilt },
            Walls { feet: Feet::Rounded, mirrored: Mirrored::AsBuilt },
            Walls { feet: Feet::Rounded, mirrored: Mirrored::Through },
        ];
        for Walls { feet, mirrored } in rows {
            let mut k = Kernel::new();
            let built = plate_with_bosses(&mut k, outline, feet);
            let p = outline.inside();
            // the image through the plane x = -1: its round faces stand on frames laid the other way round
            let WalledTop { from, inside } = match mirrored {
                Mirrored::AsBuilt => WalledTop { from: built, inside: p },
                Mirrored::Through => {
                    let plane = qymcad_math::Plane {
                        origin: Point3 { x: -1.0, y: 0.0, z: 0.0 },
                        normal: qymcad_math::Unit3::X,
                    };
                    let image = Work::Mirror(qymcad_kernel_port::MirrorAsk {
                        plane,
                        of: qymcad_kernel_port::MirrorOf::Body { keeps: qymcad_kernel_port::MirrorKeeps::Image },
                        with: Vec::new(),
                    });
                    k.apply(Ask::on(Lands { body: built + 1, from: built }, image, Intent::Places)).expect("the image");
                    WalledTop { from: built + 1, inside: Point3 { x: -2.0 - p.x, ..p } }
                }
            };
            let top = k.face(from, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, inside);
            let work = Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: qymcad_math::Length::mm(2.0),
                side: ShellSide::Inward,
                open: vec![top],
            });
            let wall = 100;
            let came = k.apply(Ask::on(Lands { body: wall, from }, work, Intent::ChangesFaces));
            let sound = came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(wall) }));
            let sound = matches!(sound, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound)));
            let held = k.volume(wall);
            let measured = measured_wall(outline, feet).is_none_or(|wall| near(held, wall));
            if !sound || held >= k.volume(from) || !measured {
                faults
                    .push(format!("{outline:?}, feet {feet:?}, {mirrored:?}: {:?}, sound {sound}, {held}", came.err()));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE TOP FRONT EDGE OF A PLATE BETWEEN TWO BOSSES IS ROUNDED KEPT ON ITS SURFACE: the plate of
/// [`a_plate_with_bosses_above_it_is_walled_from_its_top`], its top front edge between the bosses rounded R5 with the
/// rounding kept on its surface - built sound and taking material off, as rolled along its edges it is. Reported
/// behaviour: no preview and nothing built with "Keep surface" ticked on such a part of the person's own.
#[test]
fn the_top_front_edge_between_two_bosses_rounded_kept_on_its_surface_is_built() {
    for overflow in [qymcad_kernel_port::BlendOverflow::KeepEdge, qymcad_kernel_port::BlendOverflow::KeepSurface] {
        let mut k = Kernel::new();
        let from = plate_with_bosses(&mut k, Outline::Rectangle, Feet::Sharp);
        let edge = k.edge(from, Point3 { x: 30.0, y: 0.0, z: 10.0 });
        let work = Work::Fillet(qymcad_kernel_port::FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow,
            edges: qymcad_kernel_port::EdgeChoice::Named { edges: vec![edge] },
            radius: qymcad_kernel_port::FilletRadius::Constant { radius: qymcad_math::Length::mm(5.0) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        let came = k.apply(Ask::on(Lands { body: WALL, from }, work, Intent::ChangesFaces));
        let sound = came.as_ref().ok().map(|_| k.ask(&Question::Validity { body: BodyKey::from_bits(WALL) }));
        assert!(
            matches!(sound, Some(Answer::Validity(qymcad_kernel_port::Validity::Sound)))
                && k.volume(WALL) < k.volume(from),
            "{overflow:?}: {:?}, {sound:?}",
            came.err()
        );
    }
}

/// A wall of a side and the volume it holds.
struct SideHolds {
    side: ShellSide,
    volume: f64,
}

/// A CYLINDER OPENED AT AN END IS WALLED ON EVERY SIDE: a cylinder of R5, 20 tall, its top opened, walled 2 inward,
/// outward and centred. Reported behaviour: a cylinder opened at its end walled 2 was refused as an internal fault.
/// Inward it holds `pi (25 * 20 - 9 * 18)`, outward `pi (49 * 22 - 25 * 20)`, centred `pi (36 * 21 - 16 * 19)`.
#[test]
fn a_cylinder_opened_at_an_end_is_walled_on_every_side() {
    let table = [
        SideHolds { side: ShellSide::Inward, volume: PI * (25.0 * 20.0 - 9.0 * 18.0) },
        SideHolds { side: ShellSide::Outward, volume: PI * (49.0 * 22.0 - 25.0 * 20.0) },
        SideHolds { side: ShellSide::Centred, volume: PI * (36.0 * 21.0 - 16.0 * 19.0) },
    ];
    let mut wrong = Vec::new();
    for row in table {
        let mut k = Kernel::new();
        let rod = super::fixture::Rod { radius: 5.0, height: 20.0 };
        k.apply(Ask::new_body(
            BLOCK,
            super::fixture::rod_at(rod, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody),
        ))
        .expect("the cylinder");
        let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 20.0 });
        let work = Work::Shell(ShellAsk {
            reach: qymcad_kernel_port::ChainReach::Asked,
            thickness: qymcad_math::Length::mm(2.0),
            side: row.side,
            open: vec![top],
        });
        match k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces)) {
            Ok(_) => {
                let v = k.volume(WALL);
                if !near(v, Within { expected: row.volume, tolerance: 1e-3 }) {
                    wrong.push(format!("{:?}: {v:.3}, not {:.3}", row.side, row.volume));
                }
            }
            Err(refused) => wrong.push(format!("{:?}: refused {refused:?}", row.side)),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
