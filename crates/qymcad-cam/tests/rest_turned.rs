//! THE REST OF A SETUP BEFORE READ BY A SETUP OF ANOTHER SIDE: the first setup leaves its stock cut through by a notch
//! along its left edge; a setup that sets the part down on each of its four sides, or turns it over, starts from that
//! rest - every column of its start stands no lower than the highest material the first setup left in it and no higher
//! than it by more than the cells of the two grids, a column the notch passes through is not read empty while material
//! stands past it, and a column with no material along it is read empty. A pocket the first setup left is kept under
//! the top of the columns that pass through it, as gaps of air.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, rates, span};
use qymcad_cam::{
    FaceAsk, FaceDown, FixturesLaid, RestBefore, Setup, SetupLaid, SetupSide, SimAsk, StockStart, XAlong, simulate,
};
use qymcad_math::{Length, Point2, Point3, Unit3, Vec3};
use qymcad_toolpath::{BlockAsk, BlockLeft};

/// The side of a cell of the rest of the first setup and of the probe of a column, mm.
const CELL: f64 = 0.5;

/// How wide the notch the first setup cut through along the left edge of its stock is, mm.
const NOTCH: f64 = 3.0;

/// How far under the material the start may stand by the cells of two grids that do not line up: a cell of each.
const UNDER: f64 = 2.0 * CELL;

/// The rest of the first setup: its whole stock, but a notch [`NOTCH`] wide cut through along its left edge.
fn notched(first: SetupLaid) -> BlockLeft {
    let block = first.block;
    let ask = BlockAsk { span: block, cell: Length::mm(CELL) };
    BlockLeft::topped(ask, |at| (at.x >= block.min.x + NOTCH).then_some(block.max.z)).expect("the rest of the first")
}

/// The rest of the first setup: its whole stock, but a pocket 20 x 14 x [`DEEP`] in the middle of its top.
fn pocketed(first: SetupLaid) -> BlockLeft {
    let block = first.block;
    let ask = BlockAsk { span: block, cell: Length::mm(CELL) };
    let middle = block.centre();
    let in_pocket = |at: Point2| (at.x - middle.x).abs() < 10.0 && (at.y - middle.y).abs() < 7.0;
    BlockLeft::topped(ask, |at| Some(if in_pocket(at) { block.max.z - DEEP } else { block.max.z }))
        .expect("the rest of the first")
}

/// How deep the pocket the first setup cut is, mm.
const DEEP: f64 = 4.0;

/// Whether the rest `left` of the first setup holds material at `at`, a point of its axes.
fn holds(left: &BlockLeft, at: Point3) -> bool {
    left.height_over(at.flat()).is_some_and(|top| at.z <= f64::from(top) && at.z >= f64::from(left.bottom()))
}

/// EVERY COLUMN OF A SETUP OF ANOTHER SIDE STARTS AT THE MATERIAL THE SETUP BEFORE LEFT IN IT: over the four sides and
/// the bottom set down, each column of the second setup walked down by hundredths of the height of its block through
/// the rest of the first, its highest material against the top the start reads there - no lower, no higher by more
/// than [`UNDER`]; a column with none read empty.
#[test]
fn the_rest_read_from_a_side_keeps_the_material_behind_a_notch_cut_through_at_its_edge() {
    let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 40.0, y: 30.0, z: 10.0 })]);
    let part = held.parts[0];
    let first = held.section.measured(&Setup::of(vec![part])).expect("the first setup");
    let left = notched(first);
    let sides = [Unit3::X, Unit3::X.reversed(), Unit3::Y, Unit3::Y.reversed(), Unit3::Z];
    for down in sides {
        let face = FaceDown::new(FaceAsk { part, normal: down, x: XAlong::World }).expect("a face");
        let setup = Setup { side: SetupSide::OnFace(face), ..Setup::of(vec![part]) };
        let second = held.section.measured(&setup).expect("the second setup");
        let run = simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup: second,
            operations: &[],
            rates: rates(),
            parts: None,
            start: StockStart::Rest(RestBefore { left: &left, frame: first.frame }),
            fixtures: &FixturesLaid::default(),
            nose: None,
            change: None,
        })
        .expect("a run of nothing");
        let start = run.stock_at(0.0, None);
        let into_first = second.frame.then(first.frame.inverse());
        let block = second.block;
        let mut under = Vec::new();
        let mut over = Vec::new();
        let mut x = block.min.x + 0.5 * CELL;
        while x < block.max.x {
            let mut y = block.min.y + 0.5 * CELL;
            while y < block.max.y {
                let column = (0..=100).map(|tenth| block.max.z - f64::from(tenth) * 0.01 * (block.max.z - block.min.z));
                let highest = column.into_iter().find(|z| holds(&left, into_first.point(Point3 { x, y, z: *z })));
                let read = start.left().height_over(Point2 { x, y }).map(f64::from);
                match highest {
                    Some(highest) if read.is_none_or(|top| top < highest - UNDER) => {
                        under.push(Point3 { x, y, z: highest });
                    }
                    Some(highest) if read.is_some_and(|top| top > highest + UNDER) => {
                        over.push(Point3 { x, y, z: highest });
                    }
                    None if read.is_some_and(|top| top > block.min.z + UNDER) => {
                        over.push(Point3 { x, y, z: block.min.z });
                    }
                    Some(_) | None => {}
                }
                y += CELL;
            }
            x += CELL;
        }
        assert!(
            under.is_empty(),
            "set down on {down:?}: {} columns read under their material, as {:?}",
            under.len(),
            under.first()
        );
        assert!(
            over.is_empty(),
            "set down on {down:?}: {} columns read over their material, as {:?}",
            over.len(),
            over.first()
        );
    }
}

/// The rest of the first setup with its pocket and the start of the second setup set down on `down`.
struct Read {
    left: BlockLeft,
    first: SetupLaid,
    second: SetupLaid,
    start: BlockLeft,
}

/// The block 40 x 30 x 10 of one part, its first setup leaving [`pocketed`], read by a setup set down on `down`.
fn read_down(down: Unit3) -> Read {
    let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 40.0, y: 30.0, z: 10.0 })]);
    let part = held.parts[0];
    let first = held.section.measured(&Setup::of(vec![part])).expect("the first setup");
    let left = pocketed(first);
    let face = FaceDown::new(FaceAsk { part, normal: down, x: XAlong::World }).expect("a face");
    let setup = Setup { side: SetupSide::OnFace(face), ..Setup::of(vec![part]) };
    let second = held.section.measured(&setup).expect("the second setup");
    let run = simulate(SimAsk {
        stopped: &|| false,
        threads: None,
        setup: second,
        operations: &[],
        rates: rates(),
        parts: None,
        start: StockStart::Rest(RestBefore { left: &left, frame: first.frame }),
        fixtures: &FixturesLaid::default(),
        nose: None,
        change: None,
    })
    .expect("a run of nothing");
    let start = run.stock_at(0.0, None).left().clone();
    Read { left, first, second, start }
}

/// A POCKET OF THE SETUP BEFORE IS KEPT AS AIR UNDER THE TOP of every column of a setup of another side that passes
/// through it: over the four sides and the bottom set down, each column of the second setup walked down by cells, every
/// point that stands further than [`UNDER`] from the edges of the material the first setup left - in it or out of it -
/// stands so in the start of the second: under its top and in none of its gaps, or not.
#[test]
fn a_pocket_of_the_setup_before_stays_air_under_the_top_of_a_setup_of_another_side() {
    let sides = [Unit3::X, Unit3::X.reversed(), Unit3::Y, Unit3::Y.reversed(), Unit3::Z];
    for down in sides {
        let Read { left, first, second, start } = read_down(down);
        let into_first = second.frame.then(first.frame.inverse());
        let block = second.block;
        let expected = |at: Point3| holds(&left, into_first.point(at));
        let found = |at: Point3| {
            let top = start.height_over(at.flat()).map(f64::from);
            top.is_some_and(|top| at.z <= top && at.z >= f64::from(start.bottom())) && !start.in_hollow(at)
        };
        let mut wrong = Vec::new();
        let mut hollow = 0_usize;
        let mut x = block.min.x + 0.5 * CELL;
        while x < block.max.x {
            let mut y = block.min.y + 0.5 * CELL;
            while y < block.max.y {
                let mut z = block.max.z - 0.5 * CELL;
                while z > block.min.z {
                    let at = Point3 { x, y, z };
                    // the grids of the two setups do not line up: a point a cell from an edge of the material is
                    // read either way
                    let near = [
                        Vec3 { x: UNDER, y: 0.0, z: 0.0 },
                        Vec3 { x: -UNDER, y: 0.0, z: 0.0 },
                        Vec3 { x: 0.0, y: UNDER, z: 0.0 },
                        Vec3 { x: 0.0, y: -UNDER, z: 0.0 },
                        Vec3 { x: 0.0, y: 0.0, z: UNDER },
                        Vec3 { x: 0.0, y: 0.0, z: -UNDER },
                    ]
                    .map(|by| expected(at + by));
                    let here = expected(at);
                    let top = start.height_over(at.flat()).map_or(block.min.z, f64::from);
                    if !here && z < top {
                        hollow += 1;
                    }
                    if near.iter().all(|one| *one == here) && found(at) != here {
                        wrong.push(at);
                    }
                    z -= CELL;
                }
                y += CELL;
            }
            x += CELL;
        }
        assert!(wrong.is_empty(), "set down on {down:?}: {} points read wrong, as {:?}", wrong.len(), wrong.first());
        if down == Unit3::Z {
            assert!(hollow > 0, "GUARD: turned over, the pocket stands under the top");
        }
    }
}
