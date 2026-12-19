//! THE REST OF A SETUP BEFORE READ BY A SETUP OF ANOTHER SIDE: the first setup leaves its stock cut through by a notch
//! along its left edge; a setup that sets the part down on each of its four sides, or turns it over, starts from that
//! rest - every column of its start stands no lower than the highest material the first setup left in it and no higher
//! than it by more than the cells of the two grids, a column the notch passes through is not read empty while material
//! stands past it, and a column with no material along it is read empty.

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
            setup: second,
            operations: &[],
            rates: rates(),
            parts: None,
            start: StockStart::Rest(RestBefore { left: &left, frame: first.frame }),
            fixtures: &FixturesLaid::default(),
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
