//! THE PATH OF A CONTOUR IS THE CHAIN CARRIED INTO ITS SETUP: for a part standing anywhere - turned about Z, turned
//! over about X, moved - with a chain on its top, every side, direction, lead and reference of the bottom, every cut of
//! the path stands the cutter's radius from the chain as the setup sees it, the path goes no lower than the bottom
//! resolved and no higher than the clearance; a chain standing up is refused as not level, a chain of an earlier copy
//! as not of the copy. The path of a pocket of the square round a square island is carried the same way: every cut
//! inside the outline and outside the island, at least the radius from both, down to the bottom. A drilling of two
//! holes of the top - through and blind - for every cycle and return and the part turned about Z: every hole drilled
//! at its place from the zero, down to its bottom (a hole that comes out past it by 1 mm and the point of the drill),
//! from the retract plane 2 over its mouth; a hole standing aside, holes of two diameters, a drill wider than the hole
//! and holes of an earlier copy refused. An engraving of a line and an arc of a sketch on the top: every cut on the
//! curves carried into the setup, at the depth below them, wherever the part stands.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;
mod drilled_holes;
mod taken_curves;

use common::{bring_of, laid_over};

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CopyPick, CopyTaken, CurveRun,
    CurvesFrom, CurvesTaken, DrillInput, DrillRecord, EngraveRecord, FaceRecord, HeightAt, HeightFrom, HoleEndKept,
    HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, ImportAsk, ImportedPart, OpLead, OperationInput, OperationKind,
    OperationParts, PartPoint, PartSource, PathInput, PocketInput, PocketRecord, SetupLaid, ShapeSource, SketchSource,
    ToolOrigin, apply, contour_path, drill_cycles, operation_path, pocket_path,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, NameId};
use qymcad_math::{
    Angle, Bits128, Box3, Frame3, Length, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3, tol,
};
use qymcad_toolpath::{Direction, DrillSpec, InputRefusal, RunKind, TwistDrillSize};

/// The spindle turning clockwise, as every cut of these probes turns it.
const CW: qymcad_toolpath::SpindleTurn = qymcad_toolpath::SpindleTurn::Clockwise;

/// The side of the square chain on the top of the part, mm.
const SIDE: f64 = 20.0;
/// How high the top of the part stands over its bottom, mm.
const HEIGHT: f64 = 10.0;
/// The radius of the cutter of a fresh contour, mm.
const RADIUS: f64 = 3.0;

/// The box of the world the part reaches over where it stands as `placed`.
fn reached(placed: Placement) -> Span3 {
    let own = Span3 { min: Point3::ORIGIN, max: Point3 { x: SIDE, y: SIDE, z: HEIGHT } };
    let Box3::Spanned(reached) = Box3::Spanned(own).placed(placed) else { panic!("a part of no size") };
    reached
}

/// The section of the part brought in standing as `placed`: what a path reads the part of a chain from.
fn section_placed(placed: Placement) -> CamSection {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let source =
        PartSource { component, shape: ShapeSource::Body(BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } }) };
    let extent = reached(placed);
    let bring = Bring { placed, ..bring_of(source, extent) };
    apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies: vec![bring], unseen: Vec::new() }))
        .expect("in")
        .section
}

/// The part brought in standing as `placed`.
fn part_placed(placed: Placement) -> ImportedPart {
    section_placed(placed).parts().next().map(|entry| entry.part.clone()).expect("the part")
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

/// The sides of `square`, one closed run.
fn sides(square: Square) -> CurveRun {
    let c = corners(square);
    CurveRun { curves: (0..4).map(|k| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] })).collect() }
}

/// The square on the top of the part, in the plane `plane` of its own frame.
fn chain(plane: Frame3) -> CurvesTaken {
    let name = |k: u8| ron::from_str::<NameId>(&format!("(hash: {k})")).expect("a name");
    let from = CurvesFrom::Copy(CopyTaken { imports: 1, picked: CopyPick::Edges((0..4).map(name).collect()) });
    CurvesTaken { part: qymcad_cam::PartCopyId::of_raw(0), plane, runs: vec![sides(OUTLINE)], from }
}

/// The square on the top of the part and the island in it, as a pocket takes them.
fn round_the_island() -> CurvesTaken {
    CurvesTaken { runs: vec![sides(OUTLINE), sides(ISLAND)], ..chain(top()) }
}

/// The top of the part, its frame lying on it.
fn top() -> Frame3 {
    Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: HEIGHT }, ..Frame3::WORLD }
}

/// The setup of the part placed: its stock the box of the part where it stands, 5 mm over it, the zero at the corner
/// of its top nearest the origin.
fn setup_of(placed: Placement) -> SetupLaid {
    let mut stock = reached(placed);
    stock.max.z += 5.0;
    let zero = Point3 { x: stock.min.x, y: stock.min.y, z: stock.max.z };
    laid_over(stock, Placement::shift(zero.to_vec()))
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
    let at = p.flat();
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

/// THE START GOES WITH THE PART: picked on a side of it, the contour begins a radius off it wherever the part is laid.
fn begins_where_picked(placed: Placement, along: f64) -> Result<(), TestCaseError> {
    let mut record = ContourRecord::of(vec![chain(top())], &mill());
    let at = Point3 { x: along, y: 0.0, z: HEIGHT };
    record.start = Some(PartPoint { part: record.curves[0].part, at });
    let parts = OperationParts::of(&section_placed(placed), &OperationKind::Contour(record.clone()));
    let input = PathInput { contour: &record, tool: &mill(), setup: setup_of(placed), parts: &parts, turn: CW };
    let path = contour_path(input).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let runs = path.drawn(tol::SAG_MIN);
    let first = runs.iter().find(|run| run.kind == RunKind::Cut).and_then(|run| run.points.first()).copied();
    let begins = path.frame.point(first.expect("a cut")).flat();
    let off = begins.distance(placed.point(at).flat());
    prop_assert!((off - RADIUS).abs() <= tol::WELD.mm, "begins {} from the place picked", off);
    Ok(())
}

/// Every side, direction, lead and reference of the bottom of a contour on the top of the part placed as `placed`.
fn every_contour_of_the_part(placed: Placement) -> Result<(), TestCaseError> {
    let section = section_placed(placed);
    let setup = setup_of(placed);
    for side in [ContourSide::Outside, ContourSide::Inside] {
        for direction in [Direction::Climb, Direction::Conventional] {
            for leads in [OpLead::Direct, OpLead::Arc { radius: Length::mm(1.5) }] {
                for from in [HeightFrom::Chain, HeightFrom::StockTop, HeightFrom::Zero] {
                    let mut record = ContourRecord::of(vec![chain(top())], &mill());
                    record.side = side;
                    record.direction = direction;
                    record.lead_in = leads;
                    record.lead_out = leads;
                    let offset = match from {
                        HeightFrom::Chain => 0.0,
                        HeightFrom::StockTop | HeightFrom::Zero => -8.0,
                    };
                    record.heights.bottom = HeightAt { from, offset: Length::mm(offset) };
                    let what = format!("{side:?} {direction:?} {leads:?} {from:?}");
                    let path = contour_path(PathInput {
                        contour: &record,
                        tool: &mill(),
                        setup,
                        parts: &OperationParts::of(&section, &OperationKind::Contour(record.clone())),
                        turn: CW,
                    })
                    .map_err(|refused| TestCaseError::fail(format!("{what}: {refused:?}")))?;
                    prop_assert!(
                        path.frame.point(Point3::ORIGIN).distance(setup.zero) <= tol::SAME_POINT.mm,
                        "{what}: the zero moved"
                    );
                    let level = placed.point(top().origin).z - setup.zero.z;
                    let bottom = match from {
                        HeightFrom::Chain => level,
                        HeightFrom::StockTop => setup.stock_top() - 8.0,
                        HeightFrom::Zero => -8.0,
                    };
                    let runs = path.drawn(tol::SAG_MIN);
                    let points: Vec<Point3> = runs.iter().flat_map(|run| run.points.iter().copied()).collect();
                    let lowest = points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
                    let highest = points.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
                    prop_assert!((lowest - bottom).abs() <= tol::WELD.mm, "{what}: lowest {lowest}, bottom {bottom}");
                    prop_assert!(
                        (highest - (setup.stock_top() + 10.0)).abs() <= tol::WELD.mm,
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
    let section = section_placed(placed);
    let setup = setup_of(placed);
    for direction in [Direction::Climb, Direction::Conventional] {
        let mut record = PocketRecord::of(vec![round_the_island()], &mill());
        record.direction = direction;
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-4.0) };
        let what = format!("{direction:?}");
        let parts = OperationParts::of(&section, &OperationKind::Pocket(record.clone()));
        let path = pocket_path(PocketInput { pocket: &record, tool: &mill(), setup, parts: &parts, turn: CW })
            .map_err(|refused| TestCaseError::fail(format!("{what}: {refused:?}")))?;
        let bottom = placed.point(top().origin).z - setup.zero.z - 4.0;
        let runs = path.drawn(tol::SAG_MIN);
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
        // the ring along the walls runs the way round the setup sees: with the spindle clockwise, climb keeps the wall
        // on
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
    fn a_contour_begins_at_the_place_picked_wherever_the_part_stands(
        placed in level_placement(),
        share in 0.2..0.8f64,
    ) {
        begins_where_picked(placed, share * SIDE)?;
    }

    #[test]
    fn every_cut_of_a_pocket_stands_inside_its_outline_and_outside_its_island_wherever_the_part_stands(
        placed in level_placement(),
    ) {
        every_pocket_of_the_part(placed)?;
    }
}

/// A CONTOUR ASKED TO STAY DOWN BETWEEN LEVELS RISES ONCE FOR ITS LOOP, outside and inside, of every lead: the record
/// carries the choice to the strategy, where it lifted rises after every level.
#[test]
fn a_contour_asked_to_stay_down_rises_once_for_its_loop_where_lifted_it_rises_every_level() {
    let placed = Placement::IDENTITY;
    let section = section_placed(placed);
    let setup = setup_of(placed);
    let rises = |between| {
        let mut record = ContourRecord::of(vec![chain(top())], &mill());
        record.between = between;
        record.heights.bottom = HeightAt { from: HeightFrom::Zero, offset: Length::mm(-8.0) };
        let parts = OperationParts::of(&section, &OperationKind::Contour(record.clone()));
        let path = contour_path(PathInput { contour: &record, tool: &mill(), setup, parts: &parts, turn: CW })
            .expect("a path");
        let qymcad_cam::PathWork::Moves(moves) = path.work else { panic!("a contour of moves") };
        moves.moves().iter().filter(|step| step.kind() == qymcad_toolpath::MoveKind::Retract).count()
    };
    let lifted = rises(qymcad_toolpath::Between::Lift);
    let down = rises(qymcad_toolpath::Between::StayDown);
    assert!(lifted > 2, "lifted it rises {lifted} times");
    assert_eq!(down, 2, "staying down it rises {down} times, lifted {lifted}");
}

#[test]
fn a_pocket_asked_to_stay_down_rises_fewer_times_than_lifted_and_cuts_as_deep() {
    let placed = Placement::IDENTITY;
    let section = section_placed(placed);
    let setup = setup_of(placed);
    let cut = |between| {
        let mut record = PocketRecord::of(vec![chain(top())], &mill());
        record.between = between;
        record.heights.bottom = HeightAt { from: HeightFrom::Zero, offset: Length::mm(-8.0) };
        let parts = OperationParts::of(&section, &OperationKind::Pocket(record.clone()));
        let path = pocket_path(PocketInput { pocket: &record, tool: &mill(), setup, parts: &parts, turn: CW })
            .expect("a path");
        let runs = path.drawn(tol::SAG_MIN);
        let lowest = runs.iter().flat_map(|run| run.points.iter()).map(|p| p.z).fold(f64::INFINITY, f64::min);
        let qymcad_cam::PathWork::Moves(moves) = path.work else { panic!("a pocket of moves") };
        let rises = moves.moves().iter().filter(|step| step.kind() == qymcad_toolpath::MoveKind::Retract).count();
        PocketCut { rises, lowest }
    };
    let lifted = cut(qymcad_toolpath::Between::Lift);
    let down = cut(qymcad_toolpath::Between::StayDown);
    assert!(lifted.rises > 2, "lifted it rises {} times", lifted.rises);
    assert_eq!(down.rises, 2, "staying down it rises {} times, lifted {}", down.rises, lifted.rises);
    assert!((down.lowest - lifted.lowest).abs() <= tol::WELD.mm, "down {} lifted {}", down.lowest, lifted.lowest);
}

/// What a pocket cut came to: how many times the cutter rose, and its lowest point.
struct PocketCut {
    rises: usize,
    lowest: f64,
}

#[test]
fn a_chain_standing_up_is_refused_as_not_level_and_one_of_an_earlier_copy_as_not_of_the_copy() {
    let standing = Placement { rotation: Rotation3::about(Unit3::X, Angle::degrees(90.0)), shift: Vec3::ZERO };
    let section = section_placed(standing);
    let record = ContourRecord::of(vec![chain(top())], &mill());
    let refused = contour_path(PathInput {
        contour: &record,
        tool: &mill(),
        setup: setup_of(standing),
        parts: &OperationParts::of(&section, &OperationKind::Contour(record.clone())),
        turn: CW,
    });
    assert_eq!(refused.err(), Some(CamRefusal::ChainNotLevel), "a chain standing up is cut");
    let section = section_placed(Placement::IDENTITY);
    let stale = ContourRecord::of(vec![chain(top()).as_of(0)], &mill());
    let refused = contour_path(PathInput {
        contour: &stale,
        tool: &mill(),
        setup: setup_of(Placement::IDENTITY),
        parts: &OperationParts::of(&section, &OperationKind::Contour(stale.clone())),
        turn: CW,
    });
    assert_eq!(refused.err(), Some(CamRefusal::ChainNotOfCopy), "a chain of an earlier copy is cut");
}

/// The end mill the cuts of the checks are cut with: the fresh one, 6 mm.
fn mill() -> CamTool {
    CamTool::fresh_end_mill()
}

/// A fresh drill of `diameter` mm.
fn drill_of(diameter: f64) -> CamTool {
    CamTool::fresh_drill(Length::mm(diameter))
}

/// A fresh drilling of the holes of the top.
fn drilling() -> DrillRecord {
    DrillRecord::of(holes()).expect("a drilling of holes")
}

/// The three holes of the top of the part, 6 across: one through at (5, 5), one blind 4 deep at (15, 12), one 3 deep
/// ending in the point of a drill 1.8 long at (5, 15).
fn holes() -> HolesTaken {
    let hole = |at: Point2, depth: f64, end: HoleEndKept| HoleTaken {
        faces: Vec::new(),
        top: Point3 { x: at.x, y: at.y, z: HEIGHT },
        down: Unit3::Z.reversed(),
        diameter: Length::mm(6.0),
        depth: Length::mm(depth),
        end,
        mouth: HoleMouthKept::Plain,
    };
    HolesTaken {
        part: qymcad_cam::PartCopyId::of_raw(0),
        from: HolesFrom::Copy { imports: 1 },
        holes: vec![
            hole(Point2 { x: 5.0, y: 5.0 }, HEIGHT, HoleEndKept::Through),
            hole(Point2 { x: 15.0, y: 12.0 }, 4.0, HoleEndKept::Flat),
            hole(Point2 { x: 5.0, y: 15.0 }, 3.0, HoleEndKept::Tip { length: Length::mm(1.8) }),
        ],
    }
}

/// The bottom of a hole of [`holes`] whose mouth stands at `mouth`, written out: 1 mm and the point past a hole that
/// comes out, the full diameter down to the end of the point a drill left, the floor of a flat one.
fn bottom_under(mouth: f64, end: HoleEndKept) -> f64 {
    let tip = drill_of(6.0).hole_cutter().expect("a drill").tip_length().mm;
    match end {
        HoleEndKept::Through => mouth - HEIGHT - 1.0 - tip,
        HoleEndKept::Tip { .. } => mouth - 3.0 - 1.8,
        HoleEndKept::Flat => mouth - 4.0,
    }
}

/// The curves engraved on the top: a line from (2, 2) to (18, 2) and on from it an arc to (18, 18) bulging out.
fn engraved() -> EngraveRecord {
    let arc = qymcad_curve2::Contour::<usize>::of_bulges(
        &[
            qymcad_curve2::Bulge { at: Point2 { x: 2.0, y: 2.0 }, bulge: 0.0 },
            qymcad_curve2::Bulge { at: Point2 { x: 18.0, y: 2.0 }, bulge: 0.4 },
            qymcad_curve2::Bulge { at: Point2 { x: 18.0, y: 18.0 }, bulge: 0.0 },
        ],
        qymcad_curve2::Closure::Open,
    )
    .expect("a run");
    let run = CurveRun { curves: arc.edges().iter().map(|edge| edge.curve.clone()).collect() };
    let source = SketchSource { sketch: ron::from_str("1").expect("an id"), picks: Vec::new(), print: Bits128::of(0) };
    EngraveRecord::of(CurvesTaken {
        part: qymcad_cam::PartCopyId::of_raw(0),
        plane: top(),
        runs: vec![run],
        from: CurvesFrom::Sketch(source),
    })
}

fn engraving_on_the_part(placed: Placement) -> Result<(), TestCaseError> {
    let section = section_placed(placed);
    let setup = setup_of(placed);
    let record = engraved();
    let kind = OperationKind::Engrave(record.clone());
    let path = operation_path(
        OperationInput {
            kind: &kind,
            tool: &CamTool::fresh_engraver(),
            setup,
            parts: &OperationParts::of(&section, &kind),
            turn: CW,
            found: qymcad_cam::StockFound::AsSetup,
        },
        &|| false,
    )
    .map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let contour = record.curves.contours().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let level = placed.point(top().origin).z - setup.zero.z - qymcad_cam::FIRST_DEPTH;
    let sag = tol::SAG_MIN.mm + tol::SAG_MAX.mm + tol::SAME_POINT.mm;
    let cuts: Vec<Point3> = path
        .drawn(tol::SAG_MIN)
        .into_iter()
        .filter(|run| run.kind == RunKind::Cut)
        .flat_map(|run| run.points)
        .collect();
    prop_assert!(!cuts.is_empty(), "nothing engraved");
    for p in cuts {
        prop_assert!((p.z - level).abs() <= tol::WELD.mm, "a cut at {} not {}", p.z, level);
        // the point back in the plane of the curves on the copy
        let world = Point3 { x: p.x + setup.zero.x, y: p.y + setup.zero.y, z: p.z + setup.zero.z };
        let on_copy = placed.inverse().point(world);
        let flat = top().project(on_copy);
        let off = contour[0].distance_to(flat).unwrap_or(f64::INFINITY);
        prop_assert!(off <= sag, "a cut {} off its curves", off);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn every_cut_of_an_engraving_lies_on_its_curves_at_its_depth_wherever_the_part_stands(placed in level_placement()) {
        engraving_on_the_part(placed)?;
    }
}

/// The print of the curves of [`engraved`] taken again as they were, on their plane moved by `placed`, and with the
/// last curve of their run left off.
fn prints_apart(placed: Placement) -> Result<(), TestCaseError> {
    let taken = engraved().curves;
    let print = qymcad_cam::runs_print(taken.plane, &taken.runs);
    prop_assert_eq!(print, qymcad_cam::runs_print(taken.plane, &taken.runs.clone()), "taken again, printed otherwise");
    let moved = taken.plane.moved(placed);
    if moved != taken.plane {
        prop_assert_ne!(print, qymcad_cam::runs_print(moved, &taken.runs), "moved, printed alike");
    }
    let mut shorter = taken.runs.clone();
    let _last = shorter[0].curves.pop();
    prop_assert_ne!(print, qymcad_cam::runs_print(taken.plane, &shorter), "a curve fewer, printed alike");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn the_print_of_curves_is_the_same_taken_again_and_another_moved_or_shortened(placed in level_placement()) {
        prints_apart(placed)?;
    }
}

#[test]
fn a_drill_is_refused_where_its_flutes_end() {
    let part = part_placed(Placement::IDENTITY);
    let setup = setup_of(Placement::IDENTITY);
    // the deepest of the holes is the one that comes out: the part, 1 mm past it and the point
    let deepest = -bottom_under(0.0, HoleEndKept::Through);
    let size = TwistDrillSize {
        diameter: Length::mm(6.0),
        tip_angle: Angle::degrees(118.0),
        flute_length: Length::mm(deepest),
    };
    let drill = |flutes: f64| {
        let size = TwistDrillSize { flute_length: Length::mm(flutes), ..size };
        let tool = CamTool::drill(2, size, ToolOrigin::Typed);
        drill_cycles(DrillInput { drill: &drilling(), tool: &tool, setup, part: &part }).map(|_| ())
    };
    assert_eq!(drill(deepest + 0.01), Ok(()), "flutes as long as the hole is deep drill it");
    let short = drill(deepest - 0.01);
    assert!(
        matches!(short, Err(CamRefusal::Value { value: InputRefusal::DeeperThanFlutes { .. } })),
        "flutes shorter than the hole is deep: {short:?}"
    );
}

/// An operation of the part cut from below: what it is, its kind, its tool.
struct Cut {
    /// What it is.
    what: &'static str,
    /// Its kind.
    kind: OperationKind,
    /// Its tool.
    tool: CamTool,
}

/// The setup of the part standing as it stands in the CAD, cut from its bottom: its stock the box of the part, 5 mm
/// past its bottom, turned over about X - the zero at the front left corner of the bottom as the setup sees it, the
/// setup's Y and Z against the world's.
fn setup_from_the_bottom() -> SetupLaid {
    let stock = Span3 { min: Point3 { x: 0.0, y: 0.0, z: -5.0 }, max: Point3 { x: SIDE, y: SIDE, z: HEIGHT } };
    let zero = Point3 { x: stock.min.x, y: stock.max.y, z: stock.min.z };
    let rotation = Rotation3::about(Unit3::X, Angle::degrees(180.0));
    laid_over(stock, Placement { rotation, shift: zero.to_vec() })
}

#[test]
fn a_drilling_and_a_contour_from_the_bottom_cut_the_part_turned_over() {
    let part = part_placed(Placement::IDENTITY);
    let section = section_placed(Placement::IDENTITY);
    let setup = setup_from_the_bottom();
    assert!(setup.stock_top().abs() <= tol::SAME_POINT.mm, "GUARD: the zero stands on the face toward the spindle");
    // the holes of the top run down the world's Z, up the setup's: from the bottom they are refused; turned over -
    // their mouths on the bottom of the part, running up the world - they are drilled, each mouth 5 mm under the face
    // of the stock toward the spindle
    let drill =
        |record: &DrillRecord| drill_cycles(DrillInput { drill: record, tool: &drill_of(6.0), setup, part: &part });
    assert_eq!(drill(&drilling()).err(), Some(CamRefusal::HoleNotAlongZ), "a hole of the top drilled from below");
    let mut turned = drilling();
    for hole in &mut turned.holes.holes {
        hole.top.z = 0.0;
        hole.down = Unit3::Z;
    }
    let cycles = drill(&turned).expect("the holes of the bottom drilled");
    for hole in &turned.holes.holes {
        let bottom = bottom_under(-5.0, hole.end);
        let at_it = |spec: &DrillSpec| (spec.bottom - bottom).abs() <= tol::HELD.mm;
        assert!(cycles.cycles.iter().any(|cycle| at_it(cycle.spec())), "no hole of the bottom drilled to {bottom}");
    }
    for cycle in &cycles.cycles {
        let spec = cycle.spec();
        assert!((spec.retract - 2.0).abs() <= tol::HELD.mm, "the retract {} is not over the stock", spec.retract);
        for at in &spec.holes {
            let world = setup.frame.point(Point3 { x: at.x, y: at.y, z: 0.0 });
            assert!(world.x >= 0.0 && world.x <= SIDE && world.y >= 0.0 && world.y <= SIDE, "a hole off the part");
        }
    }
    // a contour of the top of the part, cut from below: every move under the bottom of the stock in the world, at the
    // clearance past the face toward the spindle
    let record = ContourRecord::of(vec![chain(top())], &mill());
    let path = contour_path(PathInput {
        contour: &record,
        tool: &mill(),
        setup,
        parts: &OperationParts::of(&section, &OperationKind::Contour(record.clone())),
        turn: CW,
    })
    .expect("the contour");
    let lowest = path
        .drawn(tol::SAG_MAX)
        .iter()
        .flat_map(|run| run.points.iter().map(|p| path.frame.point(*p).z))
        .fold(f64::MAX, f64::min);
    assert!(
        lowest < common::stock_of(setup).min.z,
        "the cutter does not come from below: lowest {lowest} over {setup:?}"
    );
    // a pocket, a facing and an engraving of the top, from below: each cut in the turned axes, the cutter coming from
    // under the stock and reaching the level of the top
    let pocket = PocketRecord::of(vec![round_the_island()], &mill());
    let facing = OperationKind::Face(FaceRecord::of(qymcad_cam::FaceTo::Plane(round_the_island()), &mill()));
    let engraving = OperationKind::Engrave(engraved());
    let cuts = [
        Cut { what: "pocket", kind: OperationKind::Pocket(pocket), tool: mill() },
        Cut { what: "facing", kind: facing, tool: mill() },
        Cut { what: "engraving", kind: engraving, tool: CamTool::fresh_engraver() },
    ];
    for Cut { what, kind, tool } in cuts {
        let path = operation_path(
            OperationInput {
                kind: &kind,
                tool: &tool,
                setup,
                parts: &OperationParts::of(&section, &kind),
                turn: CW,
                found: qymcad_cam::StockFound::AsSetup,
            },
            &|| false,
        )
        .unwrap_or_else(|refused| panic!("the {what} from below: {refused:?}"));
        let world: Vec<f64> =
            path.drawn(tol::SAG_MAX).iter().flat_map(|run| run.points.iter().map(|p| path.frame.point(*p).z)).collect();
        let lowest = world.iter().copied().fold(f64::MAX, f64::min);
        let highest = world.iter().copied().fold(f64::MIN, f64::max);
        assert!(lowest < common::stock_of(setup).min.z, "the {what} does not come from below: lowest {lowest}");
        assert!(
            highest >= HEIGHT - tol::SAME_POINT.mm,
            "the {what} does not reach the top from below: highest {highest}"
        );
    }
    // the top of the stock measured over a zero that stands under it
    let shift = Vec3 { z: setup.zero.z + 3.0, ..setup.zero.to_vec() };
    let under = laid_over(common::stock_of(setup), Placement { shift, ..setup.frame });
    let over = under.stock_top();
    assert!((over - 3.0).abs() <= tol::SAME_POINT.mm, "the top of the stock over a zero 3 under it: {over}");
}

/// The section of two parts brought in: the first standing as it stands, the second standing `second` from it.
fn two_parts(second: Placement) -> CamSection {
    let mut ids = IdAlloc::past(1, None);
    let mut bring = |placed: Placement| {
        let component = ids.fresh();
        let shape = ShapeSource::Body(BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } });
        Bring { placed, ..bring_of(PartSource { component, shape }, reached(placed)) }
    };
    let bodies = vec![bring(Placement::IDENTITY), bring(second)];
    apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies, unseen: Vec::new() })).expect("in").section
}

#[test]
fn a_contour_runs_along_the_chain_of_each_part_in_its_order_and_refuses_chains_at_two_levels() {
    let along = Placement::shift(Vec3 { x: SIDE + 30.0, y: 0.0, z: 0.0 });
    let section = two_parts(along);
    let chain_of = |raw: u64| CurvesTaken { part: qymcad_cam::PartCopyId::of_raw(raw), ..chain(top()) };
    // the stock of both, the zero at the corner of the top of the first
    let stock = Span3 { min: Point3::ORIGIN, max: Point3 { x: SIDE + 30.0 + SIDE, y: SIDE, z: HEIGHT + 5.0 } };
    let zero = Point3 { x: 0.0, y: 0.0, z: stock.max.z };
    let setup = laid_over(stock, Placement::shift(zero.to_vec()));
    let record = ContourRecord::of(vec![chain_of(1), chain_of(0)], &mill());
    let path = contour_path(PathInput {
        contour: &record,
        tool: &mill(),
        setup,
        parts: &OperationParts::of(&section, &OperationKind::Contour(record.clone())),
        turn: CW,
    })
    .expect("both");
    // every cut stands the radius off one of the two squares, the cuts of the second part first
    let cuts: Vec<Point3> = path
        .drawn(tol::SAG_MIN)
        .into_iter()
        .filter(|run| run.kind == RunKind::Cut)
        .flat_map(|run| run.points)
        .map(|p| path.frame.point(p))
        .collect();
    let on_second = |p: &Point3| p.x > SIDE + 15.0;
    assert!(cuts.iter().any(on_second) && cuts.iter().any(|p| !on_second(p)), "both chains are not cut");
    assert!(cuts.first().is_some_and(on_second), "the chain of the second part, first in the record, is not cut first");
    // a chain of the second part 5 under its top: on another level of the setup
    let lower = Frame3 { origin: Point3 { z: HEIGHT - 5.0, ..Point3::ORIGIN }, ..Frame3::WORLD };
    let at_levels = vec![CurvesTaken { part: qymcad_cam::PartCopyId::of_raw(1), ..chain(lower) }, chain_of(0)];
    let record = ContourRecord::of(at_levels.clone(), &mill());
    let refused = contour_path(PathInput {
        contour: &record,
        tool: &mill(),
        setup,
        parts: &OperationParts::of(&section, &OperationKind::Contour(record.clone())),
        turn: CW,
    })
    .err();
    assert_eq!(refused, Some(CamRefusal::ChainsAtLevels), "chains at two levels are cut as one");
    // a pocket of the same takings clears inside both, the second part first
    let pocket = PocketRecord::of(vec![chain_of(1), chain_of(0)], &mill());
    let cleared = |pocket: &PocketRecord| {
        let parts = OperationParts::of(&section, &OperationKind::Pocket(pocket.clone()));
        pocket_path(PocketInput { pocket, tool: &mill(), setup, parts: &parts, turn: CW })
    };
    let path = cleared(&pocket).expect("both pockets");
    let runs = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
    let cuts: Vec<Point3> = runs.flat_map(|run| run.points).map(|p| path.frame.point(p)).collect();
    let walled = |p: &Point3| {
        let x = if on_second(p) { p.x - SIDE - 30.0 } else { p.x };
        (RADIUS - 0.01..=SIDE - RADIUS + 0.01).contains(&x) && (RADIUS - 0.01..=SIDE - RADIUS + 0.01).contains(&p.y)
    };
    assert!(cuts.iter().all(walled), "a pocket of two parts cuts outside its walls");
    assert!(cuts.iter().any(|p| !on_second(p)) && cuts.first().is_some_and(on_second), "the parts are not cleared");
    // of takings at two levels each goes down to its own bottom under its own curves
    let bottoms = vec![Length::mm(-1.0), Length::mm(-2.0)];
    let path = cleared(&PocketRecord { bottoms, ..PocketRecord::of(at_levels, &mill()) }).expect("pockets at levels");
    let runs = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
    let cuts: Vec<Point3> = runs.flat_map(|run| run.points).map(|p| path.frame.point(p)).collect();
    let lowest =
        |second: bool| cuts.iter().filter(|p| on_second(p) == second).map(|p| p.z).fold(f64::INFINITY, f64::min);
    assert!((lowest(true) - (HEIGHT - 6.0)).abs() < 1e-9, "the lower chain is cleared to {}", lowest(true));
    assert!((lowest(false) - (HEIGHT - 2.0)).abs() < 1e-9, "the higher chain is cleared to {}", lowest(false));
}
