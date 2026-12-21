//! A CUTTER ASKED TO STAY DOWN GOES ON ROUND A CLOSED COURSE FROM LEVEL TO LEVEL, over every shape of the kit, every
//! side, every way down but a helix and every lead: it rises to the retract plane once for the course, after its last
//! level, where lifted it rises after every level; it still cuts every level, down to the bottom, goes down a ramp
//! round the course where asked to ramp - never straight down after its first cut - and no fed move cuts into the
//! part. Where it cannot go on it rises as it does lifted: a course that does not close, a level over tabs, the radius
//! told to the controller.
//!
//! Reported behaviour: a contour went down onto a pass, ran it, rose to the retract plane, came down again and ran
//! the next pass, with no setting to keep the cutter down as other CAM programs do.

use qymcad_curve2::Contour;
use qymcad_math::Length;
use qymcad_toolpath::{
    Between, Compensation, Direction, Entry, EntrySlope, Lead, LeadSize, Leads, MoveKind, Side, Tabs, TabsSpec,
    Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The bottom of the heights of the kit, mm.
const BOTTOM: f64 = -7.0;
/// How many levels the step down of the kit cuts 7 mm in: 2, 2, 2 and 1.
const LEVELS: usize = 4;
/// How far a fed move of the cutter of the kit may come to the part, mm: its radius, less the rounding of an arc.
const KEEPS: f64 = 3.0 - 1e-6;

/// How many times the cutter rises to the retract plane or over it along `path`.
fn rises(path: &Toolpath) -> usize {
    path.moves().iter().filter(|step| step.kind() == MoveKind::Retract).count()
}

/// The lowest a fed move of `path` goes.
fn lowest(path: &Toolpath) -> f64 {
    let fed = path.moves().iter().filter(|step| step.kind() != MoveKind::Rapid && step.kind() != MoveKind::Retract);
    fed.map(|step| step.to().z).fold(f64::INFINITY, f64::min)
}

/// The levels the cutter cuts at along `path`, in thousandths of a mm, each once.
fn levels_cut(path: &Toolpath) -> Vec<i64> {
    let mut levels: Vec<i64> = path
        .moves()
        .iter()
        .filter(|step| step.kind() == MoveKind::Cut)
        .filter_map(|step| qymcad_value::grid_cell(step.to().z * 1000.0, qymcad_value::CellSide::UNIT))
        .collect();
    levels.sort_unstable();
    levels.dedup();
    levels
}

/// Whether the cutter goes straight down anywhere after its first cut along `path`.
fn plunges_after_a_cut(path: &Toolpath) -> bool {
    let kinds = path.moves().iter().map(qymcad_toolpath::Move::kind);
    kinds.skip_while(|kind| *kind != MoveKind::Cut).any(|kind| kind == MoveKind::Plunge)
}

/// The path of `chain` cut as `ask` says.
fn path_of(chain: &Contour<usize>, ask: Ask) -> Toolpath {
    let chains = kit::sided(std::slice::from_ref(chain), ask.side);
    let job = qymcad_toolpath::ProfileJob {
        entry: ask.entry,
        between: ask.between,
        tabs: ask.tabs,
        compensation: ask.compensation,
        ..kit::job(&chains, Direction::Climb, ask.leads)
    };
    job.toolpath().unwrap_or_else(|why| panic!("{ask:?}: {why:?}"))
}

/// One row of the table.
#[derive(Clone, Copy, Debug)]
struct Ask {
    side: Side,
    entry: Entry,
    leads: Leads,
    between: Between,
    tabs: Option<Tabs>,
    compensation: Compensation,
}

impl Ask {
    /// The row of `side`, `entry` and `leads`, with no tabs and the centre told.
    fn plain(side: Side, entry: Entry, leads: Leads) -> impl Fn(Between) -> Ask {
        move |between| Ask { side, entry, leads, between, tabs: None, compensation: Compensation::InComputer }
    }
}

#[test]
fn a_cutter_asked_to_stay_down_rises_once_for_a_closed_course_and_cuts_every_level() {
    let entries = [Entry::Plunge, Entry::Ramp(EntrySlope::DEFAULT)];
    for shape in kit::shapes() {
        for side in [Side::Outside, Side::Inside, Side::On] {
            for entry in entries {
                for named in kit::every_lead() {
                    let leads = if side == Side::On { kit::direct() } else { named.leads };
                    let ask = Ask::plain(side, entry, leads);
                    let lifted = path_of(&shape.chain, ask(Between::Lift));
                    let down = path_of(&shape.chain, ask(Between::StayDown));
                    let row = format!("{} {side:?} {entry:?} {}", shape.name, named.name);
                    // after every level and once more to the clearance plane, lifted; once and the clearance, down
                    assert_eq!(rises(&lifted), LEVELS + 1, "{row}: lifted");
                    assert_eq!(rises(&down), 2, "{row}: staying down it rises {} times", rises(&down));
                    assert!((lowest(&down) - BOTTOM).abs() < 1e-9, "{row}: it stops at {}", lowest(&down));
                    assert_eq!(levels_cut(&down), levels_cut(&lifted), "{row}: the levels cut differ");
                    assert_eq!(levels_cut(&down).len(), LEVELS, "{row}: levels cut");
                    if matches!(entry, Entry::Ramp(_)) {
                        assert!(!plunges_after_a_cut(&down), "{row}: it goes straight down between levels");
                    }
                    if side != Side::On {
                        let cut = kit::samples(&down, &[MoveKind::Cut, MoveKind::Ramp, MoveKind::LeadIn]);
                        let near = cut.iter().map(|at| kit::gap(std::slice::from_ref(&shape.chain), *at));
                        let nearest = near.fold(f64::INFINITY, f64::min);
                        assert!(nearest >= KEEPS, "{row}: a fed move comes {nearest} mm to the part");
                    }
                }
            }
        }
    }
}

#[test]
fn a_course_that_does_not_close_rises_after_every_level_even_asked_to_stay_down() {
    let chain = kit::open_ell();
    for side in [Side::On, Side::Left, Side::Right] {
        let ask = Ask::plain(side, Entry::Ramp(EntrySlope::DEFAULT), kit::direct());
        let lifted = path_of(&chain, ask(Between::Lift));
        let down = path_of(&chain, ask(Between::StayDown));
        assert_eq!(rises(&down), rises(&lifted), "{side:?}");
        assert_eq!(down.moves(), lifted.moves(), "{side:?}: an open course is cut alike either way");
    }
}

#[test]
fn a_level_over_tabs_and_a_radius_told_make_the_cutter_rise_as_it_does_lifted() {
    let chain = kit::square(30.0);
    let entry = Entry::Ramp(EntrySlope::DEFAULT);
    // tabs 1.5 mm over the bottom of -7: the levels of -6 and -7 run over them
    let tabs = Tabs::new(TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.5) }).expect("tabs");
    let tabbed = |between| Ask { tabs: Some(tabs), ..Ask::plain(Side::Outside, entry, kit::direct())(between) };
    let lifted = path_of(&chain, tabbed(Between::Lift));
    let down = path_of(&chain, tabbed(Between::StayDown));
    // down from -2 to -4 only, up after -4, -6 and -7 as lifted: one rise fewer, the hops over the tabs alike
    assert_eq!(rises(&down) + 1, rises(&lifted), "staying down over tabs it rises {} times", rises(&down));
    assert_eq!(levels_cut(&down), levels_cut(&lifted), "over tabs the levels cut differ");
    let straight = Lead::Straight(LeadSize::new(Length::mm(2.0)).expect("a lead"));
    let led = Leads { lead_in: straight, lead_out: straight };
    for compensation in [Compensation::InControl, Compensation::Wear, Compensation::InverseWear] {
        let told = |between| Ask { compensation, ..Ask::plain(Side::Outside, entry, led)(between) };
        let lifted = path_of(&chain, told(Between::Lift));
        let down = path_of(&chain, told(Between::StayDown));
        assert_eq!(down.moves(), lifted.moves(), "{compensation:?}: a radius told is cut alike either way");
        assert_eq!(down.told(), lifted.told(), "{compensation:?}: told alike");
    }
}
