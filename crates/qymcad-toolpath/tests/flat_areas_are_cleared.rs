//! THE FLAT AREAS OF A PART ARE CLEARED EACH AT ITS LEVEL AND NOTHING THAT STANDS OVER THEM IS TOUCHED, over generated
//! areas - open on every side, beside a wall, on a ledge narrower than the cutter, inside a recess, round a boss, with
//! a hole going down in them - every corner of the 6 mm cutter short of a ball and every layer left on the walls: no
//! cut goes nearer what stands over the area than its radius and that layer, every place of the area the flat of the
//! cutter can come over is cut at its level, no move goes below it, and the same areas asked twice are the same path.
//! Areas at several levels are cut in the order given, one the cutter does not get over is passed over and counted.

use proptest::prelude::*;
use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Angle, Length, Point2, Point3, Span2, Vec2, tol};
use qymcad_toolpath::{
    Direction, Entry, EntrySlope, FlatArea, FlatsJob, Heights, HeightsSpec, HelixEntry, Lead, LeadSize, Leads,
    MoveKind, PocketRefusal, SpindleTurn, Stepover,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// What stands round a flat area.
#[derive(Clone, Copy, Debug)]
enum Round {
    /// Nothing: the top of a part.
    Open,
    /// A wall along its left side as long as it is: a step.
    Wall,
    /// Walls on all its sides: the floor of a recess.
    Recess,
    /// A round boss in its middle, of this radius.
    Boss(f64),
    /// A round hole down in its middle, of this radius.
    Hole(f64),
}

/// A flat area drawn.
#[derive(Clone, Copy, Debug)]
struct Case {
    size: Vec2,
    round: Round,
    /// The corner of the cutter, mm.
    corner: f64,
    /// What is left on the walls, mm.
    left: f64,
    direction: Direction,
    /// The radius of the arcs its edges are come onto and left by, mm; none for straight across.
    lead: Option<f64>,
}

/// The outline of `span`, counter-clockwise.
fn rectangle(span: Span2) -> Contour<usize> {
    let Span2 { min: from, max: to } = span;
    kit::polygon(&[from, Point2 { x: to.x, y: from.y }, to, Point2 { x: from.x, y: to.y }])
}

impl Case {
    /// The area and the loops of what stands over it.
    fn area(&self) -> FlatArea<usize> {
        let far = Point2::ORIGIN + self.size;
        let middle = Point2::ORIGIN + self.size * 0.5;
        let outer = rectangle(Span2 { min: Point2::ORIGIN, max: far });
        let wall = || rectangle(Span2 { min: Point2 { x: -15.0, y: 0.0 }, max: Point2 { x: 0.0, y: self.size.y } });
        let block = || rectangle(Span2 { min: Point2 { x: -20.0, y: -20.0 }, max: far + Vec2 { x: 20.0, y: 20.0 } });
        let (holes, over) = match self.round {
            Round::Open => (Vec::new(), Vec::new()),
            Round::Wall => (Vec::new(), vec![wall()]),
            Round::Recess => (Vec::new(), vec![outer.clone(), block()]),
            Round::Boss(radius) => (vec![kit::circle(middle, radius)], vec![kit::circle(middle, radius)]),
            Round::Hole(radius) => (vec![kit::circle(middle, radius)], Vec::new()),
        };
        FlatArea { area: Region { outer, holes }, over, heights: kit::heights() }
    }

    /// Whether `p` stands in what is over the area, and how far from its walls.
    fn clear_of(&self, p: Point2) -> f64 {
        let over = self.area().over;
        let walls = over.iter().filter_map(|one| one.distance_to(p)).fold(f64::INFINITY, f64::min);
        if over.iter().filter(|one| one.contains(p)).count() % 2 == 1 { -walls } else { walls }
    }
}

/// The job of `areas` by `case`.
fn job<'a>(case: &Case, areas: &'a [FlatArea<usize>]) -> FlatsJob<'a, usize> {
    let lead = case.lead.map_or(Lead::Direct, |r| Lead::Arc(LeadSize::new(Length::mm(r)).expect("a lead")));
    let pocket = kit::pocket(&[], Stepover::new(Length::mm(0.4)).expect("a stepover"));
    FlatsJob {
        areas,
        tool: kit::mill_rounded(case.corner),
        step_down: kit::step_2(),
        stepover: Stepover::new(Length::mm(0.8 * (3.0 - case.corner))).expect("a stepover"),
        keeps_off: Length::mm(case.left),
        entry: pocket.entry,
        feeds: kit::feeds(),
        direction: case.direction,
        spindle: SpindleTurn::Clockwise,
        between: pocket.between,
        leads: Leads { lead_in: lead, lead_out: lead },
    }
}

fn case() -> impl Strategy<Value = Case> {
    let round = prop_oneof![
        Just(Round::Open),
        Just(Round::Wall),
        Just(Round::Recess),
        (1.0..5.0f64).prop_map(Round::Boss),
        (1.0..5.0f64).prop_map(Round::Hole),
    ];
    let way = prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)];
    let lead = prop_oneof![Just(None), (0.3..3.0f64).prop_map(Some)];
    (1.0..40.0f64, 12.0..40.0f64, round, 0.0..2.0f64, 0.0..0.5f64, way, lead).prop_map(
        |(x, y, round, corner, left, direction, lead)| {
            // a boss, a hole and a recess want room about them; a step is drawn down to a ledge
            let x = if matches!(round, Round::Wall) { x } else { x.max(12.0) };
            Case { size: Vec2 { x, y }, round, corner, left, direction, lead }
        },
    )
}

/// `case` cleared as it should be.
fn cleared_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let areas = [case.area()];
    let job = job(case, &areas);
    let flat = 3.0 - case.corner;
    let keep = 3.0 + case.left;
    // the places the flat of the cutter comes over from where its side keeps off what stands there
    let stands = |p: Point2| {
        (0..=8u8).flat_map(|ring| (0..24u8).map(move |k| (f64::from(ring) / 8.0, f64::from(k) / 24.0))).any(
            |(share, turn)| {
                let way = std::f64::consts::TAU * turn;
                let off = Vec2 { x: way.cos(), y: way.sin() } * (0.9 * flat * share);
                case.clear_of(p + off) >= keep + 0.01
            },
        )
    };
    let region = &areas[0].area;
    let grid = (0..=12u8).flat_map(|i| (0..=12u8).map(move |j| (f64::from(i) / 12.0, f64::from(j) / 12.0)));
    let places: Vec<Point2> = grid
        .map(|(i, j)| Point2 { x: case.size.x * i, y: case.size.y * j })
        .filter(|p| region.contains(*p) && stands(*p))
        .collect();
    let path = match job.toolpath() {
        Ok(path) => path,
        Err(PocketRefusal::ToolTooBig { .. }) => {
            prop_assert!(places.is_empty(), "refused, though the cutter gets over {:?}", places.first());
            let counted = matches!(job.unreached(), Err(PocketRefusal::ToolTooBig { .. }));
            prop_assert!(counted, "an area alone and refused is told otherwise when counted");
            return Ok(());
        }
        Err(refused) => return Err(TestCaseError::fail(format!("{refused:?}"))),
    };
    prop_assert_eq!(&path, &job.toolpath().expect("asked again"), "asked twice");
    let bottom = kit::heights().bottom();
    let down = [MoveKind::Cut, MoveKind::Ramp, MoveKind::LeadIn, MoveKind::Plunge];
    let mut floor: Vec<Point2> = Vec::new();
    for p in kit::samples(&path, &down) {
        prop_assert!(p.z >= bottom - tol::SAME_POINT.mm, "{p:?} goes below the area");
        let clear = case.clear_of(p.flat());
        prop_assert!(
            clear >= keep - 2.0 * tol::OFFSET.mm,
            "{p:?} stands {clear} off what is over the area, {keep} asked"
        );
    }
    for leg in path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut) {
        let course = leg.course().expect("a cut from where the one before ended");
        let places = (0..=400u16).map(|k| course.at(f64::from(k) / 400.0));
        floor.extend(places.filter(|p| p.z <= bottom + tol::SAME_POINT.mm).map(Point3::flat));
    }
    for p in places {
        let near = floor.iter().map(|at| at.distance(p)).fold(f64::INFINITY, f64::min);
        prop_assert!(
            near <= flat + 0.05,
            "{p:?} of the area stands {near} from the cuts at its level, the flat {flat}"
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_flat_area_is_cleared_to_its_edges_and_nothing_over_it_is_touched(case in case()) {
        cleared_as_it_should(&case)?;
    }
}

/// A plain case of `size` with `round` about it.
fn plain(size: Vec2, round: Round) -> Case {
    Case { size, round, corner: 0.0, left: 0.0, direction: Direction::Climb, lead: None }
}

#[test]
fn a_ledge_narrower_than_the_cutter_is_cut_from_over_its_edge() {
    for wide in [1.0, 2.0, 4.0] {
        cleared_as_it_should(&plain(Vec2 { x: wide, y: 30.0 }, Round::Wall)).expect("the ledge cut");
        let areas = [plain(Vec2 { x: wide, y: 30.0 }, Round::Wall).area()];
        assert!(
            job(&plain(Vec2 { x: wide, y: 30.0 }, Round::Wall), &areas).toolpath().is_ok(),
            "{wide} wide is refused"
        );
    }
}

#[test]
fn areas_are_cut_in_their_order_each_to_its_level_and_a_recess_too_narrow_is_passed_over() {
    let at = |bottom: f64, case: Case| {
        let top = kit::heights().top();
        let spec = HeightsSpec { clearance: top + 10.0, retract: top + 5.0, top, bottom };
        FlatArea { heights: Heights::new(spec).expect("heights"), ..case.area() }
    };
    let top = kit::heights().top();
    let wide = plain(Vec2 { x: 30.0, y: 30.0 }, Round::Wall);
    let narrow = plain(Vec2 { x: 4.0, y: 30.0 }, Round::Recess);
    let areas = [at(top - 1.0, wide), at(top - 2.0, narrow), at(top - 5.0, wide)];
    let job = job(&wide, &areas);
    assert_eq!(job.unreached(), Ok(1), "the recess of 4 mm is not passed over");
    let path = job.toolpath().expect("the others are cut");
    let cuts: Vec<f64> = kit::samples(&path, &[MoveKind::Cut]).iter().map(|p| p.z).collect();
    let mut levels = cuts.clone();
    levels.dedup();
    assert_eq!(levels.first(), Some(&(top - 1.0)), "the first area is not cut first");
    assert_eq!(levels.last(), Some(&(top - 5.0)), "the last area is not cut down to its level");
    let none: [FlatArea<usize>; 0] = [];
    assert_eq!(FlatsJob { areas: &none, ..job }.toolpath(), Err(PocketRefusal::NoRegions), "no area is cut");
}

#[test]
fn an_area_too_narrow_for_the_helix_is_passed_over_and_the_others_are_cut() {
    let wide = plain(Vec2 { x: 40.0, y: 40.0 }, Round::Wall);
    let narrow = plain(Vec2 { x: 8.0, y: 30.0 }, Round::Recess);
    let slope = EntrySlope::new(Angle::degrees(3.0)).expect("a slope");
    let entry = Entry::Helix(HelixEntry::new(Length::mm(4.0), slope).expect("a helix"));
    let alone = [wide.area()];
    let both = [narrow.area(), wide.area()];
    let path = |areas| FlatsJob { entry, ..job(&wide, areas) }.toolpath();
    assert_eq!(FlatsJob { entry, ..job(&wide, &both) }.unreached(), Ok(1), "the narrow area is not counted");
    assert_eq!(
        path(&both).expect("the wide one is cut"),
        path(&alone).expect("alone"),
        "the wide one is cut otherwise"
    );
    let refused = path(&both[..1]);
    assert!(matches!(refused, Err(PocketRefusal::HelixTooWide { .. })), "nothing to cut is not told: {refused:?}");
}
