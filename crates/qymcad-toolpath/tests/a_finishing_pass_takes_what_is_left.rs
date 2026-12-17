//! THE FINISHING PASS OF A PROFILE: the passes by the step down leave its stock on the walls, then one pass at the full
//! depth takes it; into a nook they did not enter it goes down by the steps. A run that does not close is entered down
//! a slope, never straight down into the solid.

use proptest::prelude::*;
use qymcad_curve2::Contour;
use qymcad_math::{Length, Point2, tol};
use qymcad_phrase::Said as _;
use qymcad_toolpath::{Direction, FinishStock, MoveKind, ProfileJob, Side, SidedChain, Start, Toolpath};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How far the middle of a chord of an arc laid stands off it at most, mm.
const ROUND: f64 = 2.0 * tol::SAG_MIN.mm;

/// What is left for a finishing pass, `thick` mm of it.
fn finishing(thick: f64) -> FinishStock {
    FinishStock::new(Length::mm(thick)).expect("a thickness above zero")
}

/// How a pass of a path cuts: the level it cuts at and the one it came down from.
#[derive(Clone, Copy, Debug)]
struct PassCut {
    z: f64,
    /// How near its cuts come to the chain.
    near: f64,
    /// How far from the chain they run at most.
    far: f64,
    /// How many moves of it go down a slope.
    ramps: usize,
}

/// The passes of `path` round `chains`: the cuts between two rises.
fn passes(path: &Toolpath, chains: &[Contour<usize>]) -> Vec<PassCut> {
    let mut found: Vec<PassCut> = Vec::new();
    let mut fresh = true;
    let mut ramps = 0;
    for leg in path.legs() {
        match leg.step.kind() {
            MoveKind::Cut => {
                let Start::At(from) = leg.start else { continue };
                let laid = leg.laid(tol::SAG_MIN).expect("a move");
                let middles = laid.windows(2).map(|pair| pair[0].lerp(pair[1], 0.5));
                for at in laid.iter().copied().chain(middles) {
                    let off = kit::gap(chains, at);
                    match found.last_mut() {
                        Some(pass) if !fresh => {
                            pass.near = pass.near.min(off);
                            pass.far = pass.far.max(off);
                        }
                        Some(_) | None => found.push(PassCut { z: from.z, near: off, far: off, ramps }),
                    }
                    fresh = false;
                }
            }
            MoveKind::Retract => {
                fresh = true;
                ramps = 0;
            }
            MoveKind::Ramp => ramps += 1,
            MoveKind::Plunge | MoveKind::Rapid | MoveKind::LeadIn | MoveKind::LeadOut => {}
        }
    }
    found
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_passes_leave_the_finish_and_one_at_the_full_depth_takes_it(
        finish in 0.05..1.5f64,
        stock in -0.5..2.0f64,
        side in prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        direction in prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        lead in 0..4usize,
    ) {
        let chains = [kit::square(60.0)];
        let laid = kit::sided(&chains, side);
        let job = ProfileJob {
            stock_to_leave: Length::mm(stock),
            finish: Some(finishing(finish)),
            ..kit::job(&laid, direction, kit::every_lead()[lead % kit::every_lead().len()].leads)
        };
        let path = job.toolpath().expect("a contour");
        let levels = kit::heights().levels(kit::step_2()).expect("levels");
        let found = passes(&path, &chains);
        prop_assert_eq!(found.len(), levels.len() + 1, "{:?}", found);
        let keep = 3.0 + stock;
        for (pass, level) in found.iter().zip(&levels) {
            prop_assert!((pass.z - level).abs() <= tol::WELD.mm);
            prop_assert!((pass.near - keep - finish).abs() <= ROUND, "{:?}", pass);
        }
        let last = found[levels.len()];
        // it goes down where the passes before cut, not down a slope on the wall, and never into the solid
        prop_assert_eq!(last.ramps, 0, "the last pass spirals down the wall");
        prop_assert!(found[..levels.len()].iter().all(|pass| pass.ramps > 0), "{:?}", found);
        prop_assert_eq!(kit::plunged_into_solid(&path, kit::heights().top(), Length::mm(3.0)), None);
        prop_assert!((last.z - kit::heights().bottom()).abs() <= tol::WELD.mm);
        prop_assert!((last.near - keep).abs() <= ROUND && (last.far - keep).abs() <= ROUND, "{:?}", last);
    }
}

/// A NOOK THE PASSES BEFORE DID NOT ENTER IS SOLID: a room of 40 mm with a slot 6.5 mm wide off it. The cutter of 6 mm
/// with 1 mm left for the finish does not go into the slot, so the pass that does goes down by the steps.
#[test]
fn the_finishing_pass_goes_into_a_nook_by_the_steps() {
    let at = |x, y| Point2 { x, y };
    let slot = [
        at(0.0, 0.0),
        at(40.0, 0.0),
        at(40.0, 16.0),
        at(70.0, 16.0),
        at(70.0, 22.5),
        at(40.0, 22.5),
        at(40.0, 40.0),
        at(0.0, 40.0),
    ];
    let chains = [kit::polygon(&slot)];
    let laid = kit::sided(&chains, Side::Inside);
    let job = |stock| ProfileJob { finish: Some(finishing(stock)), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    let levels = kit::heights().levels(kit::step_2()).expect("levels");
    let into = passes(&job(1.0).toolpath().expect("a contour"), &chains);
    assert_eq!(into.len(), 2 * levels.len(), "{into:?}");
    // a finish the slot leaves room for is taken in one pass: the passes before went into the slot too
    let light = passes(&job(0.2).toolpath().expect("a contour"), &chains);
    assert_eq!(light.len(), levels.len() + 1, "{light:?}");
    // a hole the cutter enters with no finish alone is cut by the steps along its wall
    let tight = [kit::circle(Point2::ORIGIN, 3.5)];
    let laid = kit::sided(&tight, Side::Inside);
    let job = ProfileJob { finish: Some(finishing(1.0)), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    assert_eq!(passes(&job.toolpath().expect("a hole"), &tight).len(), levels.len());
}

#[test]
fn a_run_that_does_not_close_is_entered_down_a_slope_on_every_side() {
    let chain = kit::open_ell();
    for side in [Side::On, Side::Left, Side::Right] {
        for direction in [Direction::Climb, Direction::Conventional] {
            let laid = [SidedChain { chain: chain.clone(), side }];
            let path = kit::job(&laid, direction, kit::direct()).toolpath().expect("an open run");
            let solid = kit::plunged_into_solid(&path, kit::heights().top(), Length::mm(3.0));
            assert_eq!(solid, None, "{side:?} {direction:?}: straight down into the material");
            let steep = kit::steepest_ramp(&path);
            assert!(steep > 0.0 && steep <= kit::GENTLE, "{side:?}: the ramp goes {steep} down a millimetre");
        }
    }
}

#[test]
fn a_finish_of_nothing_and_one_on_the_chain_are_refused_in_words() {
    for stock in [0.0, -0.1, f64::NAN, f64::INFINITY] {
        let refused = FinishStock::new(Length::mm(stock)).expect_err("refused");
        assert_eq!(refused.phrase().key.text(), "toolpath-finish-not-positive", "{stock}");
    }
    let chains = [kit::square(60.0)];
    let laid = kit::sided(&chains, Side::On);
    let job = ProfileJob { finish: Some(finishing(0.2)), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    let refused = job.toolpath().expect_err("refused");
    assert_eq!(refused.phrase().key.text(), "toolpath-profile-stock-on-centreline");
}
