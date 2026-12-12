//! THE PATH OF A CONTOUR IS THE CHAIN CARRIED INTO ITS SETUP: for a part standing anywhere - turned about Z, turned
//! over about X, moved - with a chain on its top, every side, direction, lead and reference of the bottom, every cut of
//! the path stands the cutter's radius from the chain as the setup sees it, the path goes no lower than the bottom
//! resolved and no higher than the clearance; a chain standing up is refused as not level, a chain of an earlier copy
//! as not of the copy. The path of a pocket of the square round a square island is carried the same way: every cut
//! inside the outline and outside the island, at least the radius from both, down to the bottom.

use std::sync::Arc;

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, ChainEdge, ChainTaken, ContourRecord, ContourSide, CopyHeld, HeightAt,
    HeightFrom, ImportAsk, ImportedPart, IslandTaken, Made, OpLeads, PartSource, PathInput, PocketInput, PocketRecord,
    SetupLaid, apply, contour_path, pocket_path,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name, NameId};
use qymcad_math::{Angle, Bits128, Frame3, Length, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3, tol};
use qymcad_toolpath::{Direction, RunKind};

/// The side of the square chain on the top of the part, mm.
const SIDE: f64 = 20.0;
/// How high the top of the part stands over its bottom, mm.
const HEIGHT: f64 = 10.0;
/// The radius of the cutter of a fresh contour, mm.
const RADIUS: f64 = 3.0;

/// The part brought in standing as `placed`.
fn part_placed(placed: Placement) -> ImportedPart {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let source = PartSource { component, body: BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } } };
    let bring = Bring {
        source,
        name: Name::Given(String::from("Part")),
        recipe: Bits128::of(1),
        copy: CopyHeld::Taken(Arc::from(vec![1u8])),
        placed,
        extent: Span3 { min: Point3::ORIGIN, max: Point3 { x: SIDE, y: SIDE, z: HEIGHT } },
    };
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies: vec![bring] })).expect("in");
    let Made::Parts(parts) = applied.made else { panic!("parts brought in") };
    applied.section.part(parts[0]).expect("the part").clone()
}

/// A square in the plane of the top of the part: its corner nearest the origin and its side.
#[derive(Clone, Copy, Debug)]
struct Square {
    low: Point2,
    side: f64,
}

/// The square the chain runs along: the whole top of the part.
const OUTLINE: Square = Square { low: Point2 { x: 0.0, y: 0.0 }, side: SIDE };
/// The island of the pocket: a square of 4 mm in the middle of the top.
const ISLAND: Square = Square { low: Point2 { x: 8.0, y: 8.0 }, side: 4.0 };

/// The corners of `square`, counter-clockwise from its lowest.
fn corners(square: Square) -> [Point2; 4] {
    let Square { low, side } = square;
    [
        low,
        Point2 { x: low.x + side, y: low.y },
        Point2 { x: low.x + side, y: low.y + side },
        Point2 { x: low.x, y: low.y + side },
    ]
}

/// The edges of `square`, each named by its place.
fn edges(square: Square) -> Vec<ChainEdge> {
    let c = corners(square);
    (0..4)
        .map(|k| ChainEdge {
            name: ron::from_str::<NameId>(&format!("(hash: {k})")).expect("a name"),
            curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }),
        })
        .collect()
}

/// The square on the top of the part, in the plane `plane` of its own frame.
fn chain(plane: Frame3) -> ChainTaken {
    ChainTaken { part: qymcad_cam::PartCopyId::of_raw(1), imports: 1, plane, edges: edges(OUTLINE) }
}

/// The top of the part, its frame lying on it.
fn top() -> Frame3 {
    Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: HEIGHT }, ..Frame3::WORLD }
}

/// The setup of the part placed: its stock the box of the part where it stands, 5 mm over it, the zero at the corner
/// of its top nearest the origin.
fn setup_of(placed: Placement) -> SetupLaid {
    let points: Vec<Point3> = [0.0, SIDE]
        .into_iter()
        .flat_map(|x| [0.0, SIDE].into_iter().flat_map(move |y| [0.0, HEIGHT].map(|z| Point3 { x, y, z })))
        .map(|p| placed.point(p))
        .collect();
    let mut stock = Span3 { min: points[0], max: points[0] };
    for p in &points {
        stock = stock.union(Span3 { min: *p, max: *p });
    }
    stock.max.z += 5.0;
    SetupLaid { stock, zero: Point3 { x: stock.min.x, y: stock.min.y, z: stock.max.z } }
}

/// Where a point of a cut stands against the square carried by `placed`, seen in the setup with its zero at `zero`.
struct AgainstChain {
    /// How far from the square.
    off: f64,
    /// Whether it is inside the square.
    inside: Within,
}

/// Inside or outside a closed chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Within {
    /// Inside.
    Inside,
    /// Outside.
    Outside,
}

/// Where `p` stands against `square` on the top carried by `placed`, seen in the setup with its zero at `zero`.
fn against(p: Point3, square: Square, placed: Placement, zero: Point3) -> AgainstChain {
    let c = corners(square).map(|q| {
        let world = placed.point(top().lift(q));
        Point2 { x: world.x - zero.x, y: world.y - zero.y }
    });
    let at = Point2 { x: p.x, y: p.y };
    let lines: Vec<Segment2> = (0..4).map(|k| Segment2 { from: c[k], to: c[(k + 1) % 4] }).collect();
    let off = lines.iter().map(|line| Curve::Line(*line).nearest(at).point.distance(at)).fold(f64::INFINITY, f64::min);
    // the sum of the turns the sides make seen from the point: a whole turn inside, none outside
    let turned: f64 = lines
        .iter()
        .map(|line| (line.to - at).heading().to_radians() - (line.from - at).heading().to_radians())
        .map(|a| (a + core::f64::consts::PI).rem_euclid(core::f64::consts::TAU) - core::f64::consts::PI)
        .sum();
    let inside = if turned.abs() > core::f64::consts::PI { Within::Inside } else { Within::Outside };
    AgainstChain { off, inside }
}

/// How the part lies on the table.
#[derive(Clone, Copy, Debug)]
enum Lying {
    /// As it was built.
    AsBuilt,
    /// Turned over about X: its top faces down.
    TurnedOver,
}

prop_compose! {
    /// A placement of the part that keeps its top level: turned about Z, turned over about X or not, moved.
    fn level_placement()(
        turn in 0.0..360.0f64,
        lying in prop_oneof![Just(Lying::AsBuilt), Just(Lying::TurnedOver)],
        shift in (-50.0..50.0f64, -50.0..50.0f64, -20.0..20.0f64).prop_map(|(x, y, z)| Vec3 { x, y, z }),
    ) -> Placement {
        let about_z = Rotation3::about(Unit3::Z, Angle::degrees(turn));
        let rotation = match lying {
            Lying::AsBuilt => about_z,
            Lying::TurnedOver => Rotation3::about(Unit3::X, Angle::degrees(180.0)).after(about_z),
        };
        Placement { rotation, shift }
    }
}

/// Every side, direction, lead and reference of the bottom of a contour on the top of the part placed as `placed`.
fn every_contour_of_the_part(placed: Placement) -> Result<(), TestCaseError> {
    let part = part_placed(placed);
    let setup = setup_of(placed);
    for side in [ContourSide::Outside, ContourSide::Inside] {
        for direction in [Direction::Climb, Direction::Conventional] {
            for leads in [OpLeads::Direct, OpLeads::Arc { radius: Length::mm(1.5) }] {
                for from in [HeightFrom::Chain, HeightFrom::StockTop, HeightFrom::Zero] {
                    let mut record = ContourRecord::of(chain(top()));
                    record.side = side;
                    record.direction = direction;
                    record.leads = leads;
                    let offset = match from {
                        HeightFrom::Chain => 0.0,
                        HeightFrom::StockTop | HeightFrom::Zero => -8.0,
                    };
                    record.heights.bottom = HeightAt { from, offset: Length::mm(offset) };
                    let what = format!("{side:?} {direction:?} {leads:?} {from:?}");
                    let path = contour_path(PathInput { contour: &record, setup, part: &part })
                        .map_err(|refused| TestCaseError::fail(format!("{what}: {refused:?}")))?;
                    prop_assert!(path.zero.distance(setup.zero) <= tol::SAME_POINT.mm, "{what}: the zero moved");
                    let level = placed.point(top().origin).z - setup.zero.z;
                    let bottom = match from {
                        HeightFrom::Chain => level,
                        HeightFrom::StockTop => setup.stock.max.z - setup.zero.z - 8.0,
                        HeightFrom::Zero => -8.0,
                    };
                    let runs = path.toolpath.drawn(tol::SAG_MIN);
                    let points: Vec<Point3> = runs.iter().flat_map(|run| run.points.iter().copied()).collect();
                    let lowest = points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
                    let highest = points.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
                    prop_assert!((lowest - bottom).abs() <= tol::WELD.mm, "{what}: lowest {lowest}, bottom {bottom}");
                    prop_assert!(
                        (highest - (setup.stock.max.z - setup.zero.z + 10.0)).abs() <= tol::WELD.mm,
                        "{what}: highest {highest}"
                    );
                    // the way round the setup sees: with the spindle clockwise, climb runs an outline clockwise and a
                    // hole counter-clockwise, conventional the other way
                    let clockwise = match side {
                        ContourSide::Outside => direction == Direction::Climb,
                        ContourSide::Inside => direction == Direction::Conventional,
                    };
                    for run in runs.iter().filter(|run| run.kind == RunKind::Cut) {
                        let area: f64 =
                            run.points.windows(2).map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y).sum();
                        prop_assert_eq!(area < 0.0, clockwise, "{}: a pass runs the other way round", what);
                    }
                    let cuts = runs.iter().filter(|run| run.kind == RunKind::Cut);
                    let wanted = match side {
                        ContourSide::Outside => Within::Outside,
                        ContourSide::Inside => Within::Inside,
                    };
                    for p in cuts.flat_map(|run| run.points.iter()) {
                        let at = against(*p, OUTLINE, placed, setup.zero);
                        prop_assert!(
                            (at.off - RADIUS).abs() <= 2.0 * tol::SAG_MIN.mm,
                            "{what}: a cut {} off the chain",
                            at.off
                        );
                        prop_assert_eq!(at.inside, wanted, "{}: a cut on the other side of the chain", what);
                    }
                }
            }
        }
    }
    Ok(())
}

/// A pocket of the top round the island, 4 mm deep under the chain, either direction, on the part placed as `placed`.
fn every_pocket_of_the_part(placed: Placement) -> Result<(), TestCaseError> {
    let part = part_placed(placed);
    let setup = setup_of(placed);
    for direction in [Direction::Climb, Direction::Conventional] {
        let mut record = PocketRecord::of(chain(top()), vec![IslandTaken { edges: edges(ISLAND) }]);
        record.direction = direction;
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-4.0) };
        let what = format!("{direction:?}");
        let path = pocket_path(PocketInput { pocket: &record, setup, part: &part })
            .map_err(|refused| TestCaseError::fail(format!("{what}: {refused:?}")))?;
        let bottom = placed.point(top().origin).z - setup.zero.z - 4.0;
        let runs = path.toolpath.drawn(tol::SAG_MIN);
        let lowest = runs.iter().flat_map(|run| run.points.iter()).map(|p| p.z).fold(f64::INFINITY, f64::min);
        prop_assert!((lowest - bottom).abs() <= tol::WELD.mm, "{what}: lowest {lowest}, bottom {bottom}");
        let mut nearest_wall = f64::INFINITY;
        let mut nearest_island = f64::INFINITY;
        for p in runs.iter().filter(|run| run.kind == RunKind::Cut).flat_map(|run| run.points.iter()) {
            let wall = against(*p, OUTLINE, placed, setup.zero);
            let island = against(*p, ISLAND, placed, setup.zero);
            prop_assert_eq!(wall.inside, Within::Inside, "{}: a cut outside the outline", what);
            prop_assert_eq!(island.inside, Within::Outside, "{}: a cut inside the island", what);
            for at in [wall.off, island.off] {
                prop_assert!(at >= RADIUS - 2.0 * tol::SAG_MIN.mm, "{what}: a cut {at} off a wall");
            }
            nearest_wall = nearest_wall.min(wall.off);
            nearest_island = nearest_island.min(island.off);
        }
        // the ring along the walls runs the way round the setup sees: with the spindle clockwise, climb keeps the wall on
        // its right - counter-clockwise inside the outline - conventional the other way
        for run in runs.iter().filter(|run| run.kind == RunKind::Cut) {
            let along_walls = run
                .points
                .iter()
                .all(|p| (against(*p, OUTLINE, placed, setup.zero).off - RADIUS).abs() <= 2.0 * tol::SAG_MIN.mm);
            if !along_walls {
                continue;
            }
            let area: f64 = run.points.windows(2).map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y).sum();
            prop_assert_eq!(
                area > 0.0,
                direction == Direction::Climb,
                "{}: the ring along the walls runs the other way",
                what
            );
        }
        // the cutter runs along both: the walls and the island are where the setup sees them, not elsewhere
        for at in [nearest_wall, nearest_island] {
            prop_assert!((at - RADIUS).abs() <= 2.0 * tol::SAG_MIN.mm, "{what}: the nearest cut {at} off a wall");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn every_cut_of_a_contour_stands_the_radius_from_its_chain_wherever_the_part_stands(placed in level_placement()) {
        every_contour_of_the_part(placed)?;
    }

    #[test]
    fn every_cut_of_a_pocket_stands_inside_its_outline_and_outside_its_island_wherever_the_part_stands(
        placed in level_placement(),
    ) {
        every_pocket_of_the_part(placed)?;
    }
}

#[test]
fn a_chain_standing_up_is_refused_as_not_level_and_one_of_an_earlier_copy_as_not_of_the_copy() {
    let standing = Placement { rotation: Rotation3::about(Unit3::X, Angle::degrees(90.0)), shift: Vec3::ZERO };
    let part = part_placed(standing);
    let record = ContourRecord::of(chain(top()));
    let refused = contour_path(PathInput { contour: &record, setup: setup_of(standing), part: &part });
    assert_eq!(refused.err(), Some(CamRefusal::ChainNotLevel), "a chain standing up is cut");
    let part = part_placed(Placement::IDENTITY);
    let stale = ContourRecord::of(ChainTaken { imports: 0, ..chain(top()) });
    let refused = contour_path(PathInput { contour: &stale, setup: setup_of(Placement::IDENTITY), part: &part });
    assert_eq!(refused.err(), Some(CamRefusal::ChainNotOfCopy), "a chain of an earlier copy is cut");
}
