//! TABS HOLD THE PART, over generated counts, widths, heights, step downs, sides and both directions: the material left
//! between the two ends of every tab is at least as wide as asked, round a corner too, the rest of the course is cut to
//! the bottom, and the cutter never goes straight down into what is not cut yet. A loop too short for the tabs of the
//! outline it is cut with has fewer, or none. Tabs the outline cannot hold are refused by their own words.

use proptest::prelude::*;
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_toolpath::{
    Direction, FinishStock, MoveKind, ProfileJob, Side, SidedChain, Start, StepDown, Tabs, TabsSpec, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The side of the square cut round, mm.
const SIDE: f64 = 60.0;
/// How far apart the places of a straight move are read, mm.
const STEP: f64 = 0.2;

#[derive(Clone, Copy, Debug)]
struct Case {
    tabs: TabsSpec,
    step: f64,
    side: Side,
    direction: Direction,
    /// What is left for a finishing pass.
    finish: Option<FinishStock>,
}

/// What is left for a finishing pass, `thick` mm of it.
fn finishing(thick: f64) -> FinishStock {
    FinishStock::new(Length::mm(thick)).expect("a thickness above zero")
}

fn case() -> impl Strategy<Value = Case> {
    let side = prop_oneof![Just(Side::Outside), Just(Side::Inside)];
    let direction = prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)];
    let finish = proptest::option::of((0.1..9.0f64).prop_map(finishing));
    (1..6u16, 1.0..8.0f64, 0.1..5.0f64, 0.5..7.0f64, side, direction, finish).prop_map(
        |(count, width, height, step, side, direction, finish)| Case {
            tabs: TabsSpec { count, width: Length::mm(width), height: Length::mm(height) },
            step,
            side,
            direction,
            finish,
        },
    )
}

/// The path of the contour of `case` round the square, with `tabs`.
fn path(case: &Case, tabs: Option<Tabs>) -> Toolpath {
    let laid = kit::sided(&[kit::square(SIDE)], case.side);
    let step_down = StepDown::new(Length::mm(case.step)).expect("a step");
    let job = ProfileJob { step_down, tabs, finish: case.finish, ..kit::job(&laid, case.direction, kit::direct()) };
    job.toolpath().expect("a contour")
}

/// The places of the cutter along every fed move of `path`, none farther than 0.2 mm from the one before.
fn cut_places(path: &Toolpath) -> Vec<Point3> {
    let mut places = Vec::new();
    for leg in path.legs().filter(|leg| leg.step.kind() != MoveKind::Rapid) {
        let laid = leg.laid(tol::SAG_MIN).expect("a move from where the one before ended");
        for pair in laid.windows(2) {
            let long = pair[0].distance(pair[1]);
            let mut gone = 0.0;
            while gone < long {
                places.push(pair[0].lerp(pair[1], gone / long));
                gone += STEP;
            }
            places.push(pair[1]);
        }
    }
    places
}

/// How far apart, seen straight, the cutter comes onto each tab of the last pass of `path` and leaves it, the tops at
/// `top`: the stretches of its level moves at that height, joined end to end.
fn crossings(path: &Toolpath, top: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    let mut onto: Option<Point3> = None;
    let mut between_passes = false;
    for leg in path.legs() {
        let Start::At(from) = leg.start else { continue };
        if from.z > kit::heights().top() {
            between_passes = true;
        }
        if between_passes && leg.step.kind() == MoveKind::Cut {
            // a pass begins anew: the last one is what stays
            found.clear();
            between_passes = false;
        }
        let to = leg.step.to();
        if leg.step.kind() != MoveKind::Cut || (to.z - top).abs() > tol::SAME_POINT.mm {
            onto = None;
        } else if let Some((onto, last)) = onto.zip(found.last_mut()) {
            *last = onto.distance(to);
        } else {
            onto = Some(from);
            found.push(from.distance(to));
        }
    }
    found
}

/// A straight stretch the cutter was fed along.
struct Segment3 {
    from: Point3,
    to: Point3,
}

impl Segment3 {
    /// How far `p` stands from it, seen from above.
    fn off(&self, p: Point2) -> f64 {
        let along = Curve::Line(Segment2 { from: self.from.flat(), to: self.to.flat() });
        along.nearest(p).point.distance(p)
    }
}

/// THE CUTTER NEVER GOES STRAIGHT DOWN INTO WHAT IS NOT CUT: every move straight down ends no lower than some fed move
/// before it ran over the same place, or than the top of the stock.
fn goes_down_in_the_air(path: &Toolpath) -> Result<(), TestCaseError> {
    let mut cut: Vec<Segment3> = Vec::new();
    for leg in path.legs() {
        let Start::At(from) = leg.start else { continue };
        let laid = leg.laid(tol::SAG_MIN).expect("a move from where the one before ended");
        if leg.step.kind() == MoveKind::Plunge {
            let to = leg.step.to();
            let over = |one: &&Segment3| one.off(to.flat()) <= tol::WELD.mm;
            let here = cut.iter().filter(over).map(|one| one.from.z.max(one.to.z));
            let open = here.fold(kit::heights().top(), f64::min);
            prop_assert!(to.z >= open - 1e-6, "straight down to {} where {} is cut", to.z, open);
        } else if leg.step.kind() != MoveKind::Rapid && from.z <= kit::heights().top() {
            cut.extend(laid.windows(2).map(|pair| Segment3 { from: pair[0], to: pair[1] }));
        }
    }
    Ok(())
}

fn held_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let heights = kit::heights();
    prop_assume!(case.tabs.height.mm < heights.depth().mm - 0.01);
    let path = path(case, Some(Tabs::new(case.tabs).expect("tabs")));
    goes_down_in_the_air(&path)?;
    let top = heights.bottom() + case.tabs.height.mm;
    let radius = kit::mill_6().radius().mm;
    let low: Vec<Point3> = cut_places(&path).into_iter().filter(|at| at.z < top - tol::SAME_POINT.mm).collect();
    let deepest = low.iter().map(|at| at.z).fold(f64::INFINITY, f64::min);
    prop_assert!((deepest - heights.bottom()).abs() <= tol::WELD.mm, "the contour is not cut through: {}", deepest);
    let long = crossings(&path, top);
    prop_assert_eq!(long.len(), usize::from(case.tabs.count));
    for one in long {
        // the cutter takes its radius off either end
        let left = one - 2.0 * radius;
        prop_assert!(left >= case.tabs.width.mm - 1e-6, "a tab {} wide", left);
    }
    // along every straight wall: the stretches of it wider than the cutter nothing under the top of the tabs comes to
    let finish = case.finish.map_or(0.0, |stock| stock.length().mm);
    let mut tabs = 0;
    for wall in 0..4u8 {
        let along = |p: &Point3| if wall % 2 == 0 { p.x } else { p.y };
        let beside = |p: &Point3| {
            let across = if wall % 2 == 0 { p.y } else { p.x };
            let line = if wall < 2 { -SIDE / 2.0 } else { SIDE / 2.0 };
            (across - line).abs() <= radius + finish + tol::WELD.mm
        };
        let mut places: Vec<f64> = low.iter().filter(|at| beside(at)).map(along).collect();
        places.sort_by(f64::total_cmp);
        for pair in places.windows(2) {
            let gap = pair[1] - pair[0];
            if gap > 2.0 * radius {
                tabs += 1;
                // the passes before the finishing one leave each where it leaves it, to within what they leave
                let left = gap - 2.0 * radius;
                prop_assert!(
                    case.tabs.count != 4 || left >= case.tabs.width.mm - 2.0 * finish - 1e-6,
                    "a tab {} wide",
                    left
                );
            }
        }
    }
    // four tabs stand one along every wall, none round a corner
    prop_assert!(case.tabs.count != 4 || tabs == 4, "{} tabs of 4 stand along the walls", tabs);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_contour_leaves_its_tabs_whole_and_cuts_the_rest_through(case in case()) {
        held_as_it_should(&case)?;
    }
}

/// THE CUTTER GOES OVER EVERY TAB ON EVERY PASS UNDER ITS TOP: as many rises as tabs on the last pass, and the passes
/// above the tabs run as with none.
#[test]
fn the_passes_above_the_tabs_run_as_with_none() {
    let case = Case {
        tabs: TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.0) },
        step: 2.0,
        side: Side::Outside,
        direction: Direction::Climb,
        finish: None,
    };
    let bare = path(&case, None);
    let held = path(&case, Some(Tabs::new(case.tabs).expect("tabs")));
    let top = kit::heights().bottom() + 1.0;
    let same = bare.moves().iter().zip(held.moves()).take_while(|(one, other)| one == other).count();
    let under = held.moves().iter().position(|step| step.to().z < top).expect("the last pass");
    // the last pass alone goes under the tabs: its ramp begins within a lap of four sides of the level before it
    let lap = bare.moves().iter().rposition(|step| step.kind() == MoveKind::Retract).expect("the way up");
    assert!(same <= lap, "nothing changed");
    // the path may run as the bare one past the top of the tabs, to the first of them
    assert!(
        held.moves()[same.min(under)..under].iter().all(|step| step.to().z < -5.0),
        "a pass above the tabs changed: {same}"
    );
    assert!(held.moves().len() > bare.moves().len(), "no tab is crossed");
}

#[test]
fn tabs_a_contour_cannot_hold_are_refused_in_words() {
    use qymcad_phrase::{Said as _, Tone};
    let spec = |count, width, height| TabsSpec { count, width: Length::mm(width), height: Length::mm(height) };
    for none in [spec(0, 6.0, 1.0), spec(4, 0.0, 1.0), spec(4, 6.0, 0.0), spec(4, f64::NAN, 1.0)] {
        let refused = Tabs::new(none).expect_err("tabs of nothing");
        assert_eq!(refused.phrase().key.text(), "toolpath-tabs-of-nothing", "{none:?}");
    }
    let laid = kit::sided(&[kit::square(SIDE)], Side::Outside);
    let with = |spec| {
        let tabs = Some(Tabs::new(spec).expect("tabs"));
        ProfileJob { tabs, ..kit::job(&laid, Direction::Climb, kit::direct()) }.toolpath().expect_err("refused")
    };
    let said = |refused: qymcad_toolpath::ProfileRefusal, key: &str| {
        assert_eq!(refused.phrase().key.text(), key);
        assert_eq!(refused.tone(), Tone::Refusal);
    };
    said(with(spec(4, 6.0, 500.0)), "toolpath-tabs-past-depth");
    said(with(spec(40, 6.0, 1.0)), "toolpath-profile-tabs-too-many");
}

/// A ROUGH COURSE SHORTER THAN ITS WALL MAY HAVE NO ROOM FOR A TAB THE WALL HOLDS: the hole is cut by the steps along
/// its wall, its tab left, and nothing is refused.
#[test]
fn a_hole_whose_rough_course_holds_no_tab_is_cut_by_the_steps_with_its_tab() {
    let tabs = Tabs::new(TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.0) }).expect("tabs");
    let top = kit::heights().bottom() + 1.0;
    for radius in [6.5, 6.9, 7.3, 8.0, 10.0, 14.0] {
        for finish in [0.2, 1.0, 2.0, 3.4] {
            let outline = SidedChain { chain: kit::square(SIDE), side: Side::Outside };
            let hole = SidedChain { chain: kit::circle(Point2::ORIGIN, radius), side: Side::Inside };
            let laid = [outline, hole];
            let of =
                |finish| ProfileJob { finish, tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
            let with =
                of(Some(finishing(finish))).toolpath().unwrap_or_else(|fault| panic!("{radius} {finish}: {fault:?}"));
            let bare = of(None).toolpath().expect("a contour with a hole");
            assert_eq!(crossings(&with, top).len(), crossings(&bare, top).len(), "a hole of {radius}, finish {finish}");
        }
    }
}

/// A RUN THAT DOES NOT CLOSE KEEPS ITS TABS TOO, and is cut through between them.
#[test]
fn a_contour_beside_a_run_that_does_not_close_leaves_its_tabs() {
    let tabs = Tabs::new(TabsSpec { count: 2, width: Length::mm(4.0), height: Length::mm(1.0) }).expect("tabs");
    let top = kit::heights().bottom() + 1.0;
    for side in [Side::Left, Side::Right] {
        for finish in [None, Some(finishing(0.3))] {
            let laid = [SidedChain { chain: kit::open_ell(), side }];
            let job = ProfileJob { finish, tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
            let path = job.toolpath().expect("an open run with tabs");
            let found = crossings(&path, top);
            assert_eq!(found.len(), 2, "{side:?} {finish:?}");
            assert!(found.iter().all(|one| one - 6.0 >= 4.0 - 1e-6), "a tab too narrow: {found:?}");
            let lowest = cut_places(&path).iter().map(|at| at.z).fold(f64::INFINITY, f64::min);
            assert!((lowest - kit::heights().bottom()).abs() <= tol::WELD.mm, "the bottom at {lowest}");
        }
    }
}

#[test]
fn a_hole_too_small_for_the_tabs_of_the_outline_is_cut_with_fewer_or_none() {
    let tabs = Tabs::new(TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.0) }).expect("tabs");
    let top = kit::heights().bottom() + 1.0;
    let with_hole = |radius: f64| {
        let outline = SidedChain { chain: kit::square(SIDE), side: Side::Outside };
        let hole = SidedChain { chain: kit::circle(Point2::ORIGIN, radius), side: Side::Inside };
        let laid = [outline, hole];
        let job = ProfileJob { tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
        // the hole is cut last: its last pass is the one read
        crossings(&job.toolpath().expect("a contour with a hole"), top)
    };
    assert!(with_hole(6.0).is_empty(), "a tab in a hole of 12 mm: {:?}", with_hole(6.0));
    let in_28 = with_hole(14.0);
    assert!((1..4).contains(&in_28.len()), "{} tabs in a hole of 28 mm", in_28.len());
    assert!(in_28.iter().all(|one| one - 6.0 >= 6.0 - 1e-6), "a tab too narrow: {in_28:?}");
}
