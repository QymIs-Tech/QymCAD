//! TABS HOLD THE PART, over generated counts, widths, heights, step downs, sides and both directions: the material left
//! between the two ends of every tab is at least as wide as asked, round a corner too, the rest of the course is cut to
//! the bottom, and the cutter never goes straight down into what is not cut yet. A loop too short for the tabs of the
//! outline it is cut with has fewer, or none. Tabs the outline cannot hold are refused by their own words.

use proptest::prelude::*;
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_toolpath::{Direction, MoveKind, ProfileJob, Side, SidedChain, Start, StepDown, Tabs, TabsSpec, Toolpath};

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
}

fn case() -> impl Strategy<Value = Case> {
    let side = prop_oneof![Just(Side::Outside), Just(Side::Inside)];
    let direction = prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)];
    (1..6u16, 1.0..8.0f64, 0.1..5.0f64, 0.5..7.0f64, side, direction).prop_map(
        |(count, width, height, step, side, direction)| Case {
            tabs: TabsSpec { count, width: Length::mm(width), height: Length::mm(height) },
            step,
            side,
            direction,
        },
    )
}

/// The path of the contour of `case` round the square, with `tabs`.
fn path(case: &Case, tabs: Option<Tabs>) -> Toolpath {
    let laid = kit::sided(&[kit::square(SIDE)], case.side);
    let step_down = StepDown::new(Length::mm(case.step)).expect("a step");
    let job = ProfileJob { step_down, tabs, ..kit::job(&laid, case.direction, kit::direct()) };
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

/// THE CUTTER NEVER GOES STRAIGHT DOWN INTO WHAT IS NOT CUT: every move straight down ends no lower than some fed move
/// before it ran over the same place, or than the top of the stock.
fn goes_down_in_the_air(path: &Toolpath) -> Result<(), TestCaseError> {
    let mut cut: Vec<Point3> = Vec::new();
    for leg in path.legs() {
        let Start::At(from) = leg.start else { continue };
        let laid = leg.laid(tol::SAG_MIN).expect("a move from where the one before ended");
        if leg.step.kind() == MoveKind::Plunge {
            let to = leg.step.to();
            let here = cut.iter().filter(|at| at.flat().distance(to.flat()) <= tol::WELD.mm).map(|at| at.z);
            let open = here.fold(kit::heights().top(), f64::min);
            prop_assert!(to.z >= open - 1e-6, "straight down to {} where {} is cut", to.z, open);
        } else if leg.step.kind() != MoveKind::Rapid && from.z <= kit::heights().top() {
            cut.extend(laid);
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
    let mut tabs = 0;
    for wall in 0..4u8 {
        let along = |p: &Point3| if wall % 2 == 0 { p.x } else { p.y };
        let beside = |p: &Point3| {
            let across = if wall % 2 == 0 { p.y } else { p.x };
            let line = if wall < 2 { -SIDE / 2.0 } else { SIDE / 2.0 };
            (across - line).abs() <= radius + tol::WELD.mm
        };
        let mut places: Vec<f64> = low.iter().filter(|at| beside(at)).map(along).collect();
        places.sort_by(f64::total_cmp);
        for pair in places.windows(2) {
            let gap = pair[1] - pair[0];
            if gap > 2.0 * radius {
                tabs += 1;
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
    };
    let bare = path(&case, None);
    let held = path(&case, Some(Tabs::new(case.tabs).expect("tabs")));
    let top = kit::heights().bottom() + 1.0;
    let same = bare.moves().iter().zip(held.moves()).take_while(|(one, other)| one == other).count();
    let under = held.moves().iter().position(|step| step.to().z < top).expect("the last pass");
    // the last pass alone goes under the tabs: its ramp begins within a lap of four sides of the level before it
    let lap = bare.moves().iter().rposition(|step| step.kind() == MoveKind::Retract).expect("the way up");
    assert!(same <= lap, "nothing changed");
    assert!(held.moves()[same..under].iter().all(|step| step.to().z < -5.0), "a pass above the tabs changed: {same}");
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
