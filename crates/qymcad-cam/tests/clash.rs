//! THE PATH OF AN OPERATION HELD AGAINST THE CLAMPS OF ITS SETUP: a clamp stood on the course of the cutter, at any
//! place of the cut drawn, is told as the cutter fed into it, by the check of the path and by the simulation alike; a
//! clamp of any shape stood clear of the path, at any place round it, is told by neither. A tall clamp the holder
//! passes clear of but the nose of the spindle over it does not is told as the spindle struck by both, and by neither
//! where the machine tells no nose.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, path_asked, rates, set_up};

use std::collections::HashSet;

use proptest::prelude::*;
use qymcad_cam::{
    BlockSize, BoltSize, ClashAsk, ClashGrounds, ClashKind, CopyLaid, Fixture, FixtureAt, FixtureShape, FixtureStands,
    FixturesAsk, FixturesLaid, GroundsAsk, OperationDraft, OperationId, OperationParts, PartCopyId, PathClash, PathOf,
    SetupLaid, SetupSide, SimAsk, SimEventKind, SimOperation, StockStart, StrapSize, fixtures_laid, path_clashes,
    simulate, with_nose,
};
use qymcad_math::{Angle, Length, Point3, tol};
use qymcad_toolpath::{Holder, HolderStep, RecordName, RunKind, SpindleNose, ToolReach};

/// A contour of a part of 10 mm a side on its setup, its path and its tool whole.
struct Bench {
    held: SetUp,
    draft: OperationDraft,
    laid: SetupLaid,
    path: PathOf,
    reach: ToolReach,
}

/// The contour of the first part of a fresh section, its path computed as the setup stands.
fn bench() -> Bench {
    let held = set_up(1);
    let draft = held.contour(0);
    let path = path_asked(&held, SetupSide::Top, &draft.kind).expect("the path of the contour");
    let setup = held.section.setup(held.setups[0]).expect("the setup");
    let laid = held.section.measured(setup).expect("measured");
    let reach = draft.tool.record.reach();
    Bench { held, draft, laid, path, reach }
}

/// A clamp of no copy: the shape of a copy is never read here.
fn no_copy(_: PartCopyId) -> Option<CopyLaid> {
    None
}

impl Bench {
    /// The clamps `fixtures` laid in the axes of the setup.
    fn laid_clamps(&self, fixtures: &[Fixture]) -> FixturesLaid {
        fixtures_laid(FixturesAsk { laid: self.laid, fixtures, copy: &no_copy })
    }

    /// The moves of the path that go wrong against the clamps `fixtures`, its parts left out.
    fn clashes(&self, fixtures: &[Fixture]) -> Vec<PathClash> {
        let clamps = self.laid_clamps(fixtures);
        let ask = GroundsAsk { laid: self.laid, parts: None, fixtures: &clamps, widest: self.reach.widest() };
        let grounds = ClashGrounds::of(ask).expect("the grounds of the setup");
        path_clashes(ClashAsk { path: &self.path, reach: &self.reach, grounds: &grounds, rates: rates() })
    }

    /// What goes wrong in the run of the contour against the clamps `fixtures`, the clamps' kinds alone, no nose told.
    fn simulated(&self, fixtures: &[Fixture]) -> HashSet<SimEventKind> {
        self.simulated_under(fixtures, None)
    }

    /// What goes wrong in the run of the contour against the clamps `fixtures` under the nose `nose`, the clamps' kinds
    /// alone.
    fn simulated_under(&self, fixtures: &[Fixture], nose: Option<&SpindleNose>) -> HashSet<SimEventKind> {
        let clamps = self.laid_clamps(fixtures);
        let parts = OperationParts::of(&self.held.section, &self.draft.kind);
        let operations = [SimOperation {
            id: OperationId::of_raw(1),
            asked: self.draft.clone(),
            cut: qymcad_cam::CopyCut::Every,
            parts,
            left_top: self.laid.left_top,
            laid: None,
        }];
        let run = simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup: self.laid,
            operations: &operations,
            rates: rates(),
            parts: None,
            start: StockStart::OfSetup,
            fixtures: &clamps,
            nose,
            change: None,
        })
        .expect("a run");
        let of_clamps = [
            SimEventKind::CutterInFixture,
            SimEventKind::RapidInFixture,
            SimEventKind::HolderInFixture,
            SimEventKind::SpindleInFixture,
        ];
        run.events().iter().map(|event| event.kind).filter(|kind| of_clamps.contains(kind)).collect()
    }

    /// The places the cutter cuts along, in the axes of the setup.
    fn cuts(&self) -> Vec<Point3> {
        let runs = self.path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
        runs.flat_map(|run| run.points).collect()
    }

    /// A bolt of 3 mm on the table under `at`, standing 2 mm over it.
    fn bolt_at(&self, at: Point3) -> Fixture {
        let middle = self.laid.block.centre();
        let height = (at.z - self.laid.block.min.z).max(0.0) + 2.0;
        Fixture {
            setup: self.held.setups[0],
            shape: FixtureShape::Bolt(BoltSize { diameter: Length::mm(3.0), height: Length::mm(height) }),
            at: FixtureAt {
                x: Length::mm(at.x - middle.x),
                y: Length::mm(at.y - middle.y),
                turn: Angle::ZERO,
                stands: FixtureStands::Table,
            },
        }
    }
}

/// The bench with its cutter 20 mm out of a holder of one step 20 tall and 30 across; its tool under `nose`.
fn held_under(nose: Option<&SpindleNose>) -> Bench {
    let mut bench = bench();
    let record = &mut bench.draft.tool.record;
    record.body.stickout = Some(Length::mm(20.0));
    let step = HolderStep { height: Length::mm(20.0), bottom: Length::mm(30.0), top: Length::mm(30.0) };
    record.holder = Some(Holder { name: RecordName::Described, steps: vec![step] });
    bench.reach = with_nose(record.reach(), nose);
    bench
}

#[test]
fn a_tall_clamp_clear_of_the_holder_is_struck_by_the_nose_of_the_spindle_where_one_is_told() {
    let wide = HolderStep { height: Length::mm(40.0), bottom: Length::mm(300.0), top: Length::mm(300.0) };
    let nose = SpindleNose::of(vec![wide]).expect("a nose");
    let tall = BlockSize { length: Length::mm(10.0), width: Length::mm(10.0), height: Length::mm(100.0) };
    for way in [0.0, 90.0, 180.0, 270.0_f64] {
        let bare = held_under(None);
        let at = FixtureAt {
            x: Length::mm(60.0 * way.to_radians().cos()),
            y: Length::mm(60.0 * way.to_radians().sin()),
            turn: Angle::ZERO,
            stands: FixtureStands::Table,
        };
        let clamp = Fixture { setup: bare.held.setups[0], shape: FixtureShape::Block(tall), at };
        assert_eq!(bare.clashes(&[clamp]), Vec::new(), "{way} deg: no nose, the holder passes clear");
        assert_eq!(bare.simulated(&[clamp]), HashSet::new(), "{way} deg: no nose, nothing in the run");
        let under = held_under(Some(&nose));
        let kinds: HashSet<ClashKind> = under.clashes(&[clamp]).iter().map(|clash| clash.kind).collect();
        assert_eq!(kinds, HashSet::from([ClashKind::SpindleInFixture]), "{way} deg");
        let simulated = under.simulated_under(&[clamp], Some(&nose));
        assert_eq!(simulated, HashSet::from([SimEventKind::SpindleInFixture]), "{way} deg");
    }
}

/// The simulation's name of what the check of a path tells of a clamp.
fn as_simulated(kind: ClashKind) -> Option<SimEventKind> {
    match kind {
        ClashKind::CutterInFixture => Some(SimEventKind::CutterInFixture),
        ClashKind::RapidInFixture => Some(SimEventKind::RapidInFixture),
        ClashKind::HolderInFixture => Some(SimEventKind::HolderInFixture),
        ClashKind::SpindleInFixture => Some(SimEventKind::SpindleInFixture),
        ClashKind::HolderInPart | ClashKind::ShankInPart | ClashKind::SpindleInPart => None,
    }
}

/// Sizes of a simple clamp, from 1 to 30 mm.
fn size() -> impl Strategy<Value = Length> + Clone {
    (1.0..30.0_f64).prop_map(Length::mm)
}

/// Every simple shape of a clamp, no larger than 30 mm across.
fn shape() -> impl Strategy<Value = FixtureShape> {
    let block = (size(), size(), size()).prop_map(|(length, width, height)| BlockSize { length, width, height });
    let bolt = (size(), size()).prop_map(|(diameter, height)| BoltSize { diameter, height });
    prop_oneof![
        block.clone().prop_map(FixtureShape::Block),
        block.clone().prop_map(FixtureShape::ViseJaw),
        bolt.clone().prop_map(FixtureShape::Bolt),
        (block, bolt).prop_map(|(bar, bolt)| FixtureShape::Strap(StrapSize { bar, bolt })),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// A CLAMP ON THE COURSE OF THE CUTTER: a bolt stood under any place the contour cuts, over its height, is told as
    /// the cutter fed into a clamp by the check of the path, and every clamp the check tells the simulation tells too.
    #[test]
    fn a_clamp_on_the_course_of_the_cutter_is_told_by_the_check_of_the_path_and_by_the_simulation(
        pick in any::<prop::sample::Index>(),
    ) {
        let bench = bench();
        let cuts = bench.cuts();
        prop_assert!(!cuts.is_empty(), "a contour of no cut");
        let bolt = bench.bolt_at(*pick.get(&cuts));
        let found = bench.clashes(&[bolt]);
        let kinds: HashSet<ClashKind> = found.iter().map(|clash| clash.kind).collect();
        prop_assert!(kinds.contains(&ClashKind::CutterInFixture), "{bolt:?}: {kinds:?}");
        let of_parts = [ClashKind::HolderInPart, ClashKind::ShankInPart];
        prop_assert!(kinds.iter().all(|kind| !of_parts.contains(kind)), "parts left out told: {kinds:?}");
        let told: HashSet<SimEventKind> = kinds.iter().filter_map(|kind| as_simulated(*kind)).collect();
        let simulated = bench.simulated(&[bolt]);
        prop_assert!(told.is_subset(&simulated), "the check tells {told:?}, the simulation {simulated:?}");
    }

    /// A CLAMP CLEAR OF THE PATH: any shape, turned any way, standing on the table or on the stock 100 to 400 mm from
    /// the middle of the stock - past the 7 mm the stock reaches, the 22 a clamp of 30 mm reaches and the widest tool -
    /// is told by neither the check of the path nor the simulation.
    #[test]
    fn a_clamp_clear_of_the_path_is_told_by_neither_the_check_nor_the_simulation(
        shape in shape(),
        off in 100.0..400.0_f64,
        way in 0.0..360.0_f64,
        turn in -180.0..180.0_f64,
        stands in prop::sample::select(FixtureStands::ALL.to_vec()),
    ) {
        let bench = bench();
        let at = FixtureAt {
            x: Length::mm(off * way.to_radians().cos()),
            y: Length::mm(off * way.to_radians().sin()),
            turn: Angle::degrees(turn),
            stands,
        };
        let clamp = Fixture { setup: bench.held.setups[0], shape, at };
        let found = bench.clashes(&[clamp]);
        prop_assert!(found.is_empty(), "{clamp:?}: {found:?}");
        let simulated = bench.simulated(&[clamp]);
        prop_assert!(simulated.is_empty(), "{clamp:?}: {simulated:?}");
    }
}
