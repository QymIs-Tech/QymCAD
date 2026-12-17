//! The 2D profile over every side, direction, lead and shape: the cutter keeps its distance from the chain on every
//! cut and never comes nearer on a lead, never goes below the bottom, starts with a rapid at the clearance height,
//! cuts one pass per level, keeps the wall on the hand the direction and the spindle ask on every loop of the offset
//! (an island and a hole alike, over convex and concave shapes and two chains), and lays the same moves every time.

use qymcad_curve2::Contour;
use qymcad_math::{Length, Point2, tol};
use qymcad_toolpath::{
    Direction, Entry, Lead, LeadSize, Leads, Motion, MoveKind, ProfileJob, ProfileRefusal, Side, SidedChain,
    SpindleTurn, StepDown,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{
    FED, GENTLE, c_shape, circle, direct, ellipse, every_lead, first_pass_area, gap, hands, job, open_ell,
    plunged_into_solid, plunges, samples, shapes, sided, square, steepest_ramp, wanted,
};

/// The sides run round a closed chain, with the distance of the cutter's centre from it.
struct SideCase {
    side: Side,
    keep: f64,
}

/// The side cases of the 6 mm cutter with no stock.
fn sides() -> Vec<SideCase> {
    vec![
        SideCase { side: Side::Outside, keep: 3.0 },
        SideCase { side: Side::Inside, keep: 3.0 },
        SideCase { side: Side::On, keep: 0.0 },
    ]
}

/// The sign of the area a pass on the chain runs round: climb with the spindle clockwise runs the chain's own way,
/// counter-clockwise for the shapes of the kit.
fn turn_on_the_chain(direction: Direction) -> f64 {
    match direction {
        Direction::Climb => 1.0,
        Direction::Conventional => -1.0,
    }
}

#[test]
fn every_side_direction_lead_and_shape_keeps_the_cutter_where_it_belongs() {
    let levels = kit::heights().levels(kit::step_2()).expect("levels");
    for shape in shapes() {
        let chains = [shape.chain.clone()];
        for case in sides() {
            for direction in [Direction::Climb, Direction::Conventional] {
                let leads = match case.side {
                    Side::On => vec![kit::NamedLeads { name: "direct", leads: direct() }],
                    Side::Outside | Side::Inside | Side::Left | Side::Right => every_lead(),
                };
                for lead in leads {
                    let what = format!("{} {:?} {:?} {}", shape.name, case.side, direction, lead.name);
                    let path = job(&sided(&chains, case.side), direction, lead.leads).toolpath().expect(&what);

                    let first = path.moves().first().expect("a move");
                    assert_eq!(first.kind(), MoveKind::Rapid, "{what}: the first move is a rapid");
                    assert!(matches!(first.motion(), Motion::Rapid { .. }), "{what}");
                    assert!((first.to().z - 10.0).abs() <= tol::SAME_POINT.mm, "{what}: arrives at the clearance");

                    let bottom = path.moves().iter().map(|step| step.to().z).fold(f64::INFINITY, f64::min);
                    assert!(bottom >= -7.0 - tol::SAME_POINT.mm, "{what}: never below the bottom, went to {bottom}");
                    assert!((bottom + 7.0).abs() <= tol::SAME_POINT.mm, "{what}: reaches the bottom");

                    assert_eq!(plunges(&path), levels.len(), "{what}: one plunge per pass, ceil(7 / 2) = 4");

                    let top = kit::heights().top();
                    assert_eq!(
                        plunged_into_solid(&path, top, Length::mm(3.0)),
                        None,
                        "{what}: straight down into the material"
                    );
                    let steep = steepest_ramp(&path);
                    assert!(steep > 0.0 && steep <= GENTLE, "{what}: the ramp goes {steep} down a millimetre");

                    for q in samples(&path, &[MoveKind::Cut]) {
                        let off = gap(&chains, q) - case.keep;
                        assert!(off.abs() <= tol::WELD.mm, "{what}: a cut stands {off} off its distance at {q:?}");
                    }
                    for q in samples(&path, &FED) {
                        assert!(
                            gap(&chains, q) >= case.keep - tol::OFFSET.mm,
                            "{what}: a fed move comes nearer the chain than the cutter's radius at {q:?}"
                        );
                    }

                    match case.side {
                        Side::On => {
                            let turn = first_pass_area(&path).signum();
                            assert_eq!(turn, turn_on_the_chain(direction), "{what}: the way round");
                        }
                        Side::Outside | Side::Inside | Side::Left | Side::Right => {
                            let hand = wanted(direction, SpindleTurn::Clockwise);
                            assert!(
                                hands(&path, &chains).iter().all(|&h| h == hand),
                                "{what}: the wall on the {hand:?}"
                            );
                        }
                    }

                    let again = job(&sided(&chains, case.side), direction, lead.leads).toolpath().expect(&what);
                    assert_eq!(path, again, "{what}: one input lays one toolpath");
                }
            }
        }
    }
}

#[test]
fn an_open_chain_is_run_on_the_side_its_way_names() {
    let chains = [open_ell()];
    for side in [Side::Left, Side::Right] {
        for direction in [Direction::Climb, Direction::Conventional] {
            for lead in every_lead() {
                let what = format!("open L {side:?} {direction:?} {}", lead.name);
                let path = job(&sided(&chains, side), direction, lead.leads).toolpath().expect(&what);
                for q in samples(&path, &[MoveKind::Cut]) {
                    let off = gap(&chains, q) - 3.0;
                    assert!(off.abs() <= tol::WELD.mm, "{what}: a cut stands {off} off its distance at {q:?}");
                }
                for q in samples(&path, &FED) {
                    assert!(gap(&chains, q) >= 3.0 - tol::OFFSET.mm, "{what}: a fed move cuts into the chain at {q:?}");
                }
            }
        }
    }
}

#[test]
fn outside_or_inside_of_an_open_chain_is_refused() {
    let chains = [open_ell()];
    for side in [Side::Outside, Side::Inside] {
        let refused = job(&sided(&chains, side), Direction::Climb, direct()).toolpath();
        assert_eq!(refused, Err(ProfileRefusal::SideOfOpenChain { chain: 0 }), "{side:?}");
    }
}

#[test]
fn stock_to_leave_moves_every_cut_out_by_its_amount() {
    for shape in shapes() {
        let chains = [shape.chain.clone()];
        for side in [Side::Outside, Side::Inside] {
            for stock in [0.5, -0.5] {
                let laid = sided(&chains, side);
                let mut asked = job(&laid, Direction::Climb, direct());
                asked.stock_to_leave = Length::mm(stock);
                let path = asked.toolpath().expect(shape.name);
                for q in samples(&path, &[MoveKind::Cut]) {
                    let off = gap(&chains, q) - (3.0 + stock);
                    assert!(off.abs() <= tol::WELD.mm, "{} {side:?} stock {stock}: off by {off}", shape.name);
                }
            }
        }
    }
}

#[test]
fn the_passes_are_as_many_as_the_steps_that_reach_the_bottom() {
    let chains: [Contour<usize>; 1] = [square(30.0)];
    for step in [0.5, 1.0, 2.0, 2.5, 3.5, 7.0, 10.0] {
        let laid = sided(&chains, Side::Outside);
        let mut asked = job(&laid, Direction::Climb, direct());
        asked.step_down = StepDown::new(Length::mm(step)).expect("a step");
        let path = asked.toolpath().expect("a profile");
        let passes = f64::from(u32::try_from(plunges(&path)).expect("few"));
        assert!(passes * step >= 7.0 - tol::SAME_POINT.mm, "step {step}: the passes reach the bottom");
        assert!((passes - 1.0) * step < 7.0, "step {step}: one pass fewer would not, the count is the least");
    }
}

/// One case of chains a profile is run round, by name.
struct Case {
    name: &'static str,
    chains: Vec<Contour<usize>>,
    /// How far a cut may stand off its distance: lines and arcs are offset exactly; an ellipse is offset within
    /// [`tol::OFFSET`] and cut along chords within [`tol::SAG_MIN`] of that.
    within: f64,
}

/// Every shape of the kit alone, the C whose mouth the outside closes, an ellipse, and two chains side by side.
fn cases() -> Vec<Case> {
    let exact = tol::WELD.mm;
    let mut out: Vec<Case> =
        shapes().into_iter().map(|shape| Case { name: shape.name, chains: vec![shape.chain], within: exact }).collect();
    out.push(Case { name: "C 42 x 40, mouth 4", chains: vec![c_shape()], within: exact });
    out.push(Case { name: "ellipse 30 x 20", chains: vec![ellipse()], within: tol::OFFSET.mm + tol::SAG_MIN.mm });
    out.push(Case {
        name: "square 30 and circle r5 apart",
        chains: vec![square(30.0), circle(Point2 { x: 40.0, y: 0.0 }, 5.0)],
        within: exact,
    });
    out
}

#[test]
fn every_cut_keeps_the_wall_on_the_hand_the_direction_and_the_spindle_ask() {
    for case in cases() {
        for side in [Side::Outside, Side::Inside, Side::Left, Side::Right] {
            for direction in [Direction::Climb, Direction::Conventional] {
                for spindle in [SpindleTurn::Clockwise, SpindleTurn::CounterClockwise] {
                    for lead in every_lead() {
                        let what = format!("{} {side:?} {direction:?} {spindle:?} {}", case.name, lead.name);
                        let laid = sided(&case.chains, side);
                        let mut asked = job(&laid, direction, lead.leads);
                        asked.spindle = spindle;
                        let path = asked.toolpath().expect(&what);
                        let cut = hands(&path, &case.chains);
                        assert!(!cut.is_empty(), "{what}: cuts");
                        let hand = wanted(direction, spindle);
                        assert!(cut.iter().all(|&h| h == hand), "{what}: every cut has the wall on its {hand:?}");
                        for q in samples(&path, &[MoveKind::Cut]) {
                            let off = gap(&case.chains, q) - 3.0;
                            assert!(off.abs() <= case.within, "{what}: a cut stands {off} off its distance at {q:?}");
                        }
                        for q in samples(&path, &FED) {
                            assert!(
                                gap(&case.chains, q) >= 3.0 - tol::OFFSET.mm.max(case.within),
                                "{what}: a fed move cuts in at {q:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_outside_of_the_c_cuts_its_cavity_as_a_hole_of_its_own() {
    let chains = [c_shape()];
    let path =
        job(&sided(&chains, Side::Outside), Direction::Climb, direct()).toolpath().expect("the outside of the C");
    assert_eq!(plunges(&path), 2 * 4, "the outer loop and the cavity, four passes each");
}

/// A LEAD AS LONG AS THE CUTTER IS WIDE STANDS OVER SOLID STOCK beside the course, so no level is entered there: arcs
/// of the radius and of twice it, and a straight one of 10 mm.
#[test]
fn a_cutter_with_long_leads_never_comes_straight_down_into_the_stock_beside_its_course() {
    let size = |mm: f64| LeadSize::new(Length::mm(mm)).expect("a lead");
    let block = [square(30.0)];
    for lead in [Lead::Arc(size(3.0)), Lead::Arc(size(6.0)), Lead::Straight(size(10.0))] {
        let laid = sided(&block, Side::Outside);
        let job = job(&laid, Direction::Climb, Leads { lead_in: lead, lead_out: lead });
        let path = job.toolpath().expect("the outside of the block");
        assert_eq!(
            plunged_into_solid(&path, job.heights.top(), Length::mm(3.0)),
            None,
            "{lead:?}: straight down into the stock"
        );
    }
}

#[test]
fn a_lead_that_runs_into_the_band_of_a_chain_is_refused_and_one_in_the_air_is_laid() {
    let arc = |r: f64| Lead::Arc(LeadSize::new(Length::mm(r)).expect("a lead"));
    let round = [circle(Point2 { x: 0.0, y: 0.0 }, 12.0)];
    // inside a circle of 12 the centre runs a circle of 9: an arc lead of 10 tangent to it bulges past it into the
    // wall, one of 5 stays inside
    let laid = sided(&round, Side::Inside);
    let wide = job(&laid, Direction::Climb, Leads { lead_in: Lead::Direct, lead_out: arc(10.0) });
    assert_eq!(wide.toolpath(), Err(ProfileRefusal::LeadHitsPart { chain: 0 }));
    // the same arc before the pass, laid where the cutter goes straight down
    let before = Leads { lead_in: arc(10.0), lead_out: Lead::Direct };
    let laid = sided(&round, Side::Inside);
    let wide = ProfileJob { entry: Entry::Plunge, ..job(&laid, Direction::Climb, before) };
    assert_eq!(wide.toolpath(), Err(ProfileRefusal::LeadHitsPart { chain: 0 }), "a lead-in into the wall");
    let laid = sided(&round, Side::Inside);
    let narrow = job(&laid, Direction::Climb, Leads { lead_in: arc(5.0), lead_out: arc(5.0) });
    assert!(narrow.toolpath().is_ok(), "an arc lead of 5 inside a run of 9 is laid");

    // a straight lead of 10 off the middle of any side of the square runs through a post 5 mm out from it
    let mut fenced = vec![square(30.0)];
    fenced.extend(
        [
            Point2 { x: 23.0, y: 0.0 },
            Point2 { x: -23.0, y: 0.0 },
            Point2 { x: 0.0, y: 23.0 },
            Point2 { x: 0.0, y: -23.0 },
        ]
        .map(|at| circle(at, 1.0)),
    );
    let straight = Lead::Straight(LeadSize::new(Length::mm(10.0)).expect("a lead"));
    let laid = sided(&fenced, Side::Outside);
    let through = job(&laid, Direction::Climb, Leads { lead_in: Lead::Direct, lead_out: straight });
    assert_eq!(through.toolpath(), Err(ProfileRefusal::LeadHitsPart { chain: 0 }), "a lead through another chain");
    let before = Leads { lead_in: straight, lead_out: Lead::Direct };
    let laid = sided(&fenced, Side::Outside);
    let through = ProfileJob { entry: Entry::Plunge, ..job(&laid, Direction::Climb, before) };
    assert_eq!(through.toolpath(), Err(ProfileRefusal::LeadHitsPart { chain: 0 }), "a lead-in through another chain");
}

/// CHAINS CUT EACH ON ITS OWN SIDE IN ONE JOB: the hole of a ring inside, its outline outside - the path is the two cut
/// alone, one after the other, and no cut stands in the ring.
#[test]
fn a_ring_is_cut_with_its_hole_inside_and_its_outline_outside_in_one_path() {
    let outline = square(60.0);
    let hole = circle(Point2 { x: 0.0, y: 0.0 }, 12.0);
    for side in [Side::Outside, Side::Inside] {
        let of_hole = if side == Side::Outside { Side::Inside } else { Side::Outside };
        let chains = [SidedChain { chain: hole.clone(), side: of_hole }, SidedChain { chain: outline.clone(), side }];
        for lead in every_lead() {
            let what = format!("{side:?} {}", lead.name);
            let path = job(&chains, Direction::Climb, lead.leads).toolpath().expect(&what);
            let alone = chains
                .iter()
                .map(|one| job(std::slice::from_ref(one), Direction::Climb, lead.leads).toolpath().expect(&what));
            let joined: Vec<_> = alone.flat_map(|path| path.moves().to_vec()).collect();
            assert_eq!(path.moves(), joined.as_slice(), "{what}: not the hole and then the outline");
            let in_ring = |p: Point2| outline.contains(p) && !hole.contains(p);
            let wanted = side == Side::Inside;
            assert!(samples(&path, &[MoveKind::Cut]).iter().all(|p| in_ring(p.flat()) == wanted), "{what}");
        }
    }
}
