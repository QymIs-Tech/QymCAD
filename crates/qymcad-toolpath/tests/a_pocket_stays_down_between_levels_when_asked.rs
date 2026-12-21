//! A POCKET ASKED TO STAY DOWN GOES BACK OVER THE FLOOR OF A LEVEL AND ON DOWN, over the shapes of the kit, with an
//! island and without, a ramp and a plunge, two stepovers: where every loop of a level after the first was come onto
//! over the floor, the cutter goes back over it to the first loop and down round it to the next level, rising once for
//! the region where lifted it rises after every level; it cuts the same levels, down to the bottom, its way back
//! crosses no solid, and under a ramp it never goes straight down into material. Where a loop was come onto from
//! above, it rises as it does lifted. An adaptive clearing asked to stay down goes back over the floor of a level to
//! the circle it went down round and on down round it, rising once less a level; that it takes no more than its load
//! on the way is checked with the walk itself (`an_adaptive_pocket_holds_its_load`).
//!
//! Reported behaviour: a pocket rose to the retract plane after every level and came down again, with no setting to
//! keep the cutter down as other CAM programs do.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2};
use qymcad_toolpath::{Between, ClearBy, Entry, EntrySlope, HelixEntry, Stepover, Toolpath};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How many levels the step down of the kit cuts 7 mm in: 2, 2, 2 and 1.
const LEVELS: usize = 4;
/// The bottom of the heights of the kit, mm.
const BOTTOM: f64 = -7.0;
/// The radius of the cutter of the kit, mm.
const RADIUS: f64 = 3.0;

/// The path of the pocket of `region` cleared `stepover` apart, entered by `entry`, between levels by `between`.
fn path_of(region: &Region<usize>, ask: Ask) -> Toolpath {
    let regions = std::slice::from_ref(region);
    let job = qymcad_toolpath::PocketJob {
        entry: ask.entry,
        between: ask.between,
        clearing: ask.clearing,
        ..kit::pocket(regions, ask.stepover)
    };
    job.toolpath().unwrap_or_else(|why| panic!("{ask:?}: {why:?}"))
}

/// A region pocketed, by name.
struct Pocketed {
    name: &'static str,
    region: Region<usize>,
}

/// One row of the table.
#[derive(Clone, Copy, Debug)]
struct Ask {
    stepover: Stepover,
    entry: Entry,
    between: Between,
    clearing: ClearBy,
}

#[test]
fn a_pocket_asked_to_stay_down_rises_once_where_its_loops_lead_over_the_floor_and_cuts_every_level() {
    let island = kit::circle(Point2::ORIGIN, 4.0);
    let shapes = [
        Pocketed { name: "square 40", region: Region { outer: kit::square(40.0), holes: Vec::new() } },
        Pocketed { name: "circle r20", region: Region { outer: kit::circle(Point2::ORIGIN, 20.0), holes: Vec::new() } },
        Pocketed {
            name: "circle r20 round an island",
            region: Region { outer: kit::circle(Point2::ORIGIN, 20.0), holes: vec![island] },
        },
    ];
    let mut stayed = 0;
    for shape in &shapes {
        for step in [1.5, 3.0] {
            for entry in [Entry::Plunge, Entry::Ramp(EntrySlope::DEFAULT)] {
                let stepover = Stepover::new(Length::mm(step)).expect("a stepover");
                let ask = |between| Ask { stepover, entry, between, clearing: ClearBy::Rings };
                let lifted = path_of(&shape.region, ask(Between::Lift));
                let down = path_of(&shape.region, ask(Between::StayDown));
                let row = format!("{} step {step} {entry:?}", shape.name);
                assert_eq!(kit::levels_cut(&down), kit::levels_cut(&lifted), "{row}: the levels cut differ");
                assert_eq!(kit::levels_cut(&down).len(), LEVELS, "{row}: levels cut");
                let lowest = down.moves().iter().map(|step| step.to().z).fold(f64::INFINITY, f64::min);
                assert!((lowest - BOTTOM).abs() < 1e-9, "{row}: it stops at {lowest}");
                assert!(kit::rises(&down) <= kit::rises(&lifted), "{row}: staying down it rises more");
                if kit::rises(&down) == 2 {
                    stayed += 1;
                }
                let crossed = kit::crossed_the_solid(&down, stepover, Length::mm(RADIUS));
                assert_eq!(crossed, None, "{row}: the way back crosses the solid");
                if matches!(entry, Entry::Ramp(_)) {
                    let plunged = kit::plunged_into_solid(&down, kit::heights().top(), Length::mm(RADIUS));
                    assert_eq!(plunged, None, "{row}: it goes straight down into material");
                }
            }
        }
    }
    // the square and the circle with no island lead over the floor from ring to ring at every step
    assert!(stayed >= 8, "only {stayed} rows stayed down once");
}

#[test]
fn an_adaptive_pocket_asked_to_stay_down_rises_once_less_a_level_and_cuts_every_level() {
    let shapes = [
        Pocketed { name: "square 40", region: Region { outer: kit::square(40.0), holes: Vec::new() } },
        Pocketed { name: "circle r20", region: Region { outer: kit::circle(Point2::ORIGIN, 20.0), holes: Vec::new() } },
        Pocketed {
            name: "circle r20 round an island",
            region: Region { outer: kit::circle(Point2::ORIGIN, 20.0), holes: vec![kit::circle(Point2::ORIGIN, 4.0)] },
        },
    ];
    let helix = HelixEntry::new(Length::mm(1.5), EntrySlope::DEFAULT).expect("a helix");
    // a load of 1.2 mm: 0.4 of the radius, the middle of the range the walk is held over
    let load = 1.2;
    for shape in &shapes {
        for entry in [Entry::Plunge, Entry::Ramp(EntrySlope::DEFAULT), Entry::Helix(helix)] {
            let stepover = Stepover::new(Length::mm(load)).expect("a load");
            let ask = |between| Ask { stepover, entry, between, clearing: ClearBy::Adaptive };
            let lifted = path_of(&shape.region, ask(Between::Lift));
            let down = path_of(&shape.region, ask(Between::StayDown));
            let row = format!("{} load {load} {entry:?}", shape.name);
            assert_eq!(kit::levels_cut(&down), kit::levels_cut(&lifted), "{row}: the levels cut differ");
            assert_eq!(kit::levels_cut(&down).len(), LEVELS, "{row}: levels cut");
            assert_eq!(kit::rises(&down) + LEVELS - 1, kit::rises(&lifted), "{row}: rises");
            if !matches!(entry, Entry::Plunge) {
                let plunged = kit::plunged_into_solid(&down, kit::heights().top(), Length::mm(RADIUS));
                assert_eq!(plunged, None, "{row}: it goes straight down into material");
            }
        }
    }
}
