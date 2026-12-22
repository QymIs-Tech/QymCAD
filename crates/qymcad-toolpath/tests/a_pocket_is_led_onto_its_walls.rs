//! THE LOOPS ALONG THE WALLS OF A POCKET ARE COME ONTO AND LEFT BY THE LEADS ASKED, over a square, a round room with an
//! island off its middle, two rooms joined by a neck and a slot one loop wide, straight and arc leads, both
//! directions, every way down, by rings and adaptive, with a finishing pass and without, lifted or staying down: every
//! loop along a wall begins at the end of a lead in and is left by a lead out, an arc one along the way of the loop; no
//! fed place of the centre stands nearer a wall than the radius of the cutter; the loops cut are as long as with no
//! leads; no ramp or helix gives way to a plunge into the material. Leads with no room at any place of a wall are
//! refused by their own key, and flat areas with no room for them are cleared with none.
//!
//! An adaptive clearing asked to stay down goes back to its first circle round an island that stands between.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, tol};
use qymcad_phrase::{Said as _, Tone};
use qymcad_toolpath::{
    Between, ClearBy, Direction, Entry, EntrySlope, FinishStock, FlatArea, FlatsJob, HelixEntry, Lead, LeadSize, Leads,
    Leg, MoveKind, PocketJob, Start, Stepover, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The radius of the cutter of the kit, mm.
const RADIUS: f64 = 3.0;

/// The side of a cell of the sheet an adaptive clearing reads the material by: a thirtieth of the radius.
const SHEET_CELL: Length = Length::mm(RADIUS / 30.0);

/// A room pocketed, by name, with the ways of clearing it has room for.
struct Room {
    name: &'static str,
    region: Region<usize>,
    clearings: &'static [ClearBy],
    entries: Vec<Entry>,
}

/// A room of straight walls through `corners` with no island.
fn walled(corners: &[Point2]) -> Region<usize> {
    Region { outer: kit::polygon(corners), holes: Vec::new() }
}

/// Every room of the table.
fn rooms() -> Vec<Room> {
    let at = |x: f64, y: f64| Point2 { x, y };
    let helix = Entry::Helix(HelixEntry::new(Length::mm(1.5), EntrySlope::DEFAULT).expect("a helix"));
    let every = || vec![Entry::Plunge, Entry::Ramp(EntrySlope::DEFAULT), helix];
    let both: &'static [ClearBy] = &[ClearBy::Rings, ClearBy::Adaptive];
    let island = kit::circle(at(0.0, -6.0), 6.0);
    // a neck of 5 mm the 6 mm cutter does not pass: the walls are two loops with no floor between
    let neck = [
        at(-35.0, -14.0),
        at(-5.0, -14.0),
        at(-5.0, -2.5),
        at(5.0, -2.5),
        at(5.0, -14.0),
        at(35.0, -14.0),
        at(35.0, 14.0),
        at(5.0, 14.0),
        at(5.0, 2.5),
        at(-5.0, 2.5),
        at(-5.0, 14.0),
        at(-35.0, 14.0),
    ];
    let slot = [at(-20.0, -4.0), at(20.0, -4.0), at(20.0, 4.0), at(-20.0, 4.0)];
    let square = Region { outer: kit::square(40.0), holes: Vec::new() };
    let round = Region { outer: kit::circle(Point2::ORIGIN, 24.0), holes: vec![island] };
    vec![
        Room { name: "square 40", region: square, clearings: both, entries: every() },
        Room { name: "round an island", region: round, clearings: both, entries: every() },
        Room { name: "two rooms and a neck", region: walled(&neck), clearings: both, entries: every() },
        Room {
            name: "a slot one loop wide",
            region: walled(&slot),
            clearings: &[ClearBy::Rings],
            // two millimetres for the centre: no room for a helix
            entries: vec![Entry::Plunge, Entry::Ramp(EntrySlope::DEFAULT)],
        },
    ]
}

/// How a loop along a wall was run.
struct Lap {
    /// The way of the cutter at the end of the move before it and at its own start, as the cosine between them.
    onto: Option<f64>,
    /// The same at its end and at the start of the move after it.
    off: Option<f64>,
}

/// Two moves run one after the other.
struct Pair<'a, 'b> {
    one: &'a Leg<'b>,
    next: &'a Leg<'b>,
}

/// The cosine between the way the one ends by and the way the next starts by; `None` where one of them has none.
fn joined(pair: &Pair<'_, '_>) -> Option<f64> {
    let ends = kit::seen_from_above(pair.one)?.tangent(1.0)?.get();
    let starts = kit::seen_from_above(pair.next)?.tangent(0.0)?.get();
    Some(ends.x * starts.x + ends.y * starts.y)
}

/// The loops of `path` run along the walls of `region`, each closed run of cuts the radius of the cutter off them.
fn laps(path: &Toolpath, region: &Region<usize>) -> Vec<Lap> {
    let legs: Vec<Leg<'_>> = path.legs().collect();
    let on_wall = |leg: &Leg<'_>| {
        let curve = kit::seen_from_above(leg);
        let off = curve.and_then(|curve| region.distance_to(curve.at(0.5)));
        leg.step.kind() == MoveKind::Cut && off.is_some_and(|off| (off - RADIUS).abs() < 2.0 * tol::OFFSET.mm)
    };
    let from = |leg: &Leg<'_>| match leg.start {
        Start::At(from) => Some(from),
        Start::Unknown => None,
    };
    let mut out = Vec::new();
    let mut first = 0;
    while first < legs.len() {
        let long = legs[first..].iter().take_while(|leg| on_wall(leg)).count();
        let last = first + long;
        let closed =
            long > 0 && from(&legs[first]).is_some_and(|at| at.distance(legs[last - 1].step.to()) < tol::OFFSET.mm);
        if closed {
            let before = legs[..first].last().filter(|leg| leg.step.kind() == MoveKind::LeadIn);
            let after = legs.get(last).filter(|leg| leg.step.kind() == MoveKind::LeadOut);
            out.push(Lap {
                onto: before.and_then(|before| joined(&Pair { one: before, next: &legs[first] })),
                off: after.and_then(|after| joined(&Pair { one: &legs[last - 1], next: after })),
            });
        }
        first = last.max(first + 1);
    }
    out
}

/// How long the cuts of `path` are, seen from above.
fn cut_length(path: &Toolpath) -> f64 {
    let cuts = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut);
    cuts.filter_map(|leg| kit::seen_from_above(&leg)).map(|curve| curve.length()).sum()
}

/// A lead asked and what its join to a loop is: the cosine between the two ways.
struct Joined {
    lead: Lead,
    cosine: f64,
}

/// The leads of the table: a straight one square to the loop, two arcs along it.
fn leads() -> Vec<Joined> {
    let size = |mm: f64| LeadSize::new(Length::mm(mm)).expect("a lead");
    vec![
        Joined { lead: Lead::Straight(size(1.5)), cosine: 0.0 },
        Joined { lead: Lead::Arc(size(0.8)), cosine: 1.0 },
        Joined { lead: Lead::Arc(size(2.0)), cosine: 1.0 },
    ]
}

/// How the pocket of a row is run.
#[derive(Clone, Copy)]
struct Run {
    direction: Direction,
    between: Between,
    finish: Option<FinishStock>,
}

/// One row of the table run in `room`, held to every invariant.
fn held(job: &PocketJob<'_, usize>, room: &Room, asked: &Joined) {
    let row = format!("{} {:?} {:?} {:?} {:?}", room.name, job.clearing, job.entry, job.finish, job.leads);
    let path = job.toolpath().unwrap_or_else(|why| panic!("{row}: {why:?}"));
    let laps = laps(&path, &room.region);
    assert!(!laps.is_empty(), "{row}: no loop runs along a wall");
    for lap in &laps {
        let as_asked = |cosine: Option<f64>| cosine.is_some_and(|cosine| (cosine - asked.cosine).abs() < 1e-3);
        assert!(as_asked(lap.onto), "{row}: a wall is come onto by {:?}", lap.onto);
        assert!(as_asked(lap.off), "{row}: a wall is left by {:?}", lap.off);
    }
    for p in kit::samples(&path, &kit::FED) {
        let flat = p.flat();
        assert!(room.region.contains(flat), "{row}: the centre leaves the room at {flat:?}");
        let off = room.region.distance_to(flat).unwrap_or(f64::INFINITY);
        assert!(off >= RADIUS - tol::OFFSET.mm - tol::SAG_MIN.mm, "{row}: the centre {off} off a wall at {flat:?}");
    }
    if !matches!(job.entry, Entry::Plunge) {
        // an adaptive clearing tells free from solid by the cells of its sheet, no finer
        let within = if job.clearing == ClearBy::Adaptive { SHEET_CELL } else { kit::LAID_WITHIN };
        let plunge = kit::PlungeAsk { top: kit::heights().top(), radius: Length::mm(RADIUS), within };
        let plunged = kit::plunged_past(&path, &plunge);
        assert_eq!(plunged, None, "{row}: it goes straight down into material");
    }
    if job.clearing == ClearBy::Rings {
        let bare = PocketJob { leads: Leads::DIRECT, ..*job }.toolpath().expect("a pocket with no leads");
        assert_eq!(kit::levels_cut(&path), kit::levels_cut(&bare), "{row}: the levels cut differ");
        let led = cut_length(&path);
        let bare = cut_length(&bare);
        assert!((led - bare).abs() < 1e-3, "{row}: loops {led} long with leads, {bare} with none");
    }
}

/// The room `name` of the table cleared every way it has room for, by every lead of the table: every loop along a wall is
/// come onto and left by the leads asked, and no lead cuts into a wall.
fn led_in(name: &str) {
    let rooms = rooms();
    let room = rooms.iter().find(|room| room.name == name).expect("a room of the table");
    let layer = FinishStock::new(Length::mm(0.5)).expect("a layer");
    let runs = [
        Run { direction: Direction::Climb, between: Between::Lift, finish: None },
        Run { direction: Direction::Conventional, between: Between::StayDown, finish: None },
        Run { direction: Direction::Climb, between: Between::StayDown, finish: Some(layer) },
    ];
    for &clearing in room.clearings {
        let step = if clearing == ClearBy::Rings { 2.0 } else { 1.2 };
        for &entry in &room.entries {
            for asked in &leads() {
                for Run { direction, between, finish } in runs {
                    let job = PocketJob {
                        clearing,
                        entry,
                        direction,
                        between,
                        finish,
                        leads: Leads { lead_in: asked.lead, lead_out: asked.lead },
                        ..kit::pocket(
                            std::slice::from_ref(&room.region),
                            Stepover::new(Length::mm(step)).expect("a stepover"),
                        )
                    };
                    held(&job, room, asked);
                }
            }
        }
    }
}

#[test]
fn the_walls_of_a_square_are_led_onto_by_the_leads_asked() {
    led_in("square 40");
}

#[test]
fn the_walls_of_a_room_round_an_island_are_led_onto_by_the_leads_asked() {
    led_in("round an island");
}

#[test]
fn the_walls_of_two_rooms_with_a_neck_are_led_onto_by_the_leads_asked() {
    led_in("two rooms and a neck");
}

#[test]
fn the_walls_of_a_slot_one_loop_wide_are_led_onto_by_the_leads_asked() {
    led_in("a slot one loop wide");
}

#[test]
fn leads_with_no_room_beside_a_wall_are_refused_and_flat_areas_as_narrow_are_cleared_with_none() {
    let rooms = rooms();
    let slot = rooms.last().expect("the slot");
    let arc = Lead::Arc(LeadSize::new(Length::mm(3.0)).expect("a lead"));
    let leads = Leads { lead_in: arc, lead_out: arc };
    let stepover = Stepover::new(Length::mm(2.0)).expect("a stepover");
    let plain = kit::pocket(std::slice::from_ref(&slot.region), stepover);
    let refusal = PocketJob { leads, ..plain }.toolpath().expect_err("no room for an arc of 3 in 2 mm");
    assert_eq!(refusal.tone(), Tone::Refusal);
    assert_eq!(refusal.phrase().key.text(), "toolpath-pocket-lead-hits-wall");

    // the same slot as the floor of a recess: its walls are what stands over it
    let far = kit::square(80.0);
    let area =
        FlatArea { area: slot.region.clone(), over: vec![slot.region.outer.clone(), far], heights: kit::heights() };
    let flats = |leads| FlatsJob {
        areas: std::slice::from_ref(&area),
        tool: plain.tool,
        step_down: plain.step_down,
        stepover,
        keeps_off: Length::mm(0.0),
        entry: plain.entry,
        feeds: plain.feeds,
        direction: plain.direction,
        spindle: plain.spindle,
        between: plain.between,
        leads,
    };
    let bare = flats(Leads::DIRECT).toolpath().expect("the area cleared");
    assert_eq!(flats(leads).toolpath().expect("the area cleared"), bare, "a lead with no room is run");
    let short = Lead::Arc(LeadSize::new(Length::mm(0.8)).expect("a lead"));
    let led = flats(Leads { lead_in: short, lead_out: short }).toolpath().expect("the area cleared");
    assert!(led.moves().iter().any(|step| step.kind() == MoveKind::LeadOut), "a lead with room is not run");
}

#[test]
fn an_adaptive_clearing_goes_back_to_its_circle_round_an_island_without_a_lift() {
    let rooms = rooms();
    let round = rooms.iter().find(|room| !room.region.holes.is_empty()).expect("a room with an island");
    let load = Stepover::new(Length::mm(1.2)).expect("a load");
    let island = &round.region.holes[0];
    for &entry in &round.entries {
        let path = |between| {
            let plain = kit::pocket(std::slice::from_ref(&round.region), load);
            PocketJob { clearing: ClearBy::Adaptive, entry, between, ..plain }.toolpath().expect("an adaptive pocket")
        };
        let lifted = path(Between::Lift);
        let down = path(Between::StayDown);
        let levels = kit::levels_cut(&down).len();
        assert_eq!(levels, kit::levels_cut(&lifted).len(), "{entry:?}: levels");
        assert_eq!(kit::rises(&down) + levels - 1, kit::rises(&lifted), "{entry:?}: it lifts between levels");
        for p in kit::samples(&down, &kit::FED) {
            let off = island.distance_to(p.flat()).unwrap_or(f64::INFINITY);
            assert!(off >= RADIUS - tol::OFFSET.mm - tol::SAG_MIN.mm, "{entry:?}: {off} off the island at {p:?}");
        }
    }
}
