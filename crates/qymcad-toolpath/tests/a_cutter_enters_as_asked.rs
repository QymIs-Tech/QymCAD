//! THE WAYS INTO THE MATERIAL AND OUT OF IT ARE THOSE ASKED, over generated parts - a four-sided window or block
//! turned any way, its corners from 40 to 140 deg - every way down, every lead and every start: no fed move cuts into
//! the part, no way down but a plunge asked stands straight over solid stock, none is steeper than its slope, a lead
//! asked is run before the course at its level, a helix goes round its own radius, a course begins at the place of it
//! nearest the start asked; an inner corner relieved is opened to its vertex and no further, and one filleted in the
//! part to its fillet. The same over pockets.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};
use qymcad_toolpath::{
    Direction, Entry, EntrySlope, FinishStock, HelixEntry, InnerCorners, Lead, LeadSize, Leads, MoveKind, PocketJob,
    ProfileJob, Side, SidedChain, Start, Stepover, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The radius of the cutter of the kit, mm.
const RADIUS: f64 = 3.0;

/// A part with four straight sides: opposite ones alike, its corner at the origin.
#[derive(Clone, Copy, Debug)]
struct Part {
    wide: f64,
    tall: f64,
    /// The angle of the corner at the origin, deg.
    corner: f64,
    /// How far it is turned, deg.
    turned: f64,
}

impl Part {
    fn corners(self) -> [Point2; 4] {
        let way = |deg: f64| Angle::degrees(deg);
        let step = |deg: f64, long: f64| Vec2 { x: way(deg).cos() * long, y: way(deg).sin() * long };
        let (along, up) = (step(self.turned, self.wide), step(self.turned + self.corner, self.tall));
        let o = Point2::ORIGIN;
        [o, o + along, o + along + up, o + up]
    }

    fn chain(self) -> Contour<usize> {
        kit::polygon(&self.corners())
    }
}

/// A part whose corner is `sharpest` deg at the least, and its neighbour as dull at the most.
fn part(sharpest: f64) -> impl Strategy<Value = Part> {
    (40.0..90.0f64, 40.0..90.0f64, sharpest..180.0 - sharpest, 0.0..360.0f64)
        .prop_map(|(wide, tall, corner, turned)| Part { wide, tall, corner, turned })
}

fn slope(deg: f64) -> EntrySlope {
    EntrySlope::new(Angle::degrees(deg)).expect("a slope")
}

fn entry() -> impl Strategy<Value = Entry> {
    prop_oneof![
        Just(Entry::Plunge),
        (0.5..20.0f64).prop_map(|deg| Entry::Ramp(slope(deg))),
        (0.3..3.0f64, 0.5..20.0f64)
            .prop_map(|(r, deg)| Entry::Helix(HelixEntry::new(Length::mm(r), slope(deg)).expect("a helix"))),
    ]
}

fn lead() -> impl Strategy<Value = Lead> {
    let size = |mm| LeadSize::new(Length::mm(mm)).expect("a lead");
    prop_oneof![
        Just(Lead::Direct),
        (0.5..3.0f64).prop_map(move |mm| Lead::Straight(size(mm))),
        (0.5..3.0f64).prop_map(move |mm| Lead::Arc(size(mm))),
    ]
}

/// A contour asked: the part, the side, the way round, the ways in and out, where it begins as a share of the side
/// along X and Y of a box about the part.
#[derive(Clone, Copy, Debug)]
struct Asked {
    part: Part,
    side: Side,
    direction: Direction,
    entry: Entry,
    leads: Leads,
    /// How far along the first side it begins, `None`: where the strategy puts it.
    start: Option<f64>,
}

fn asked() -> impl Strategy<Value = Asked> {
    (
        part(60.0),
        prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        entry(),
        (lead(), lead()).prop_map(|(lead_in, lead_out)| Leads { lead_in, lead_out }),
        prop::option::of(0.45..0.55f64),
    )
        .prop_map(|(part, side, direction, entry, leads, start)| Asked {
            part,
            side,
            direction,
            entry,
            leads,
            start,
        })
}

/// The steepest fall the entry may take: the tangent of its slope; none for a plunge.
fn steepest(entry: Entry) -> f64 {
    match entry {
        Entry::Plunge => 0.0,
        Entry::Ramp(slope) => slope.angle().to_radians().tan(),
        Entry::Helix(helix) => helix.slope().angle().to_radians().tan(),
    }
}

/// How long the lead is.
fn length_of(lead: Lead) -> f64 {
    match lead {
        Lead::Direct => 0.0,
        Lead::Straight(size) => size.length().mm,
        Lead::Arc(size) => size.length().mm * core::f64::consts::FRAC_PI_2,
    }
}

/// The length of the moves of `kind` run one after another, each run by itself.
fn runs(path: &Toolpath, kind: MoveKind) -> Vec<f64> {
    let mut out = Vec::new();
    let mut on = false;
    for leg in path.legs() {
        let here = leg.step.kind() == kind;
        if here {
            let long = kit::seen_from_above(&leg).map_or(0.0, |curve| curve.length());
            if on { *out.last_mut().expect("a run begun") += long } else { out.push(long) }
        }
        on = here;
    }
    out
}

/// Where every run of cuts begins.
fn begins(path: &Toolpath) -> Vec<Point2> {
    let mut out = Vec::new();
    let mut on = false;
    for leg in path.legs() {
        let here = leg.step.kind() == MoveKind::Cut;
        if let (true, false, Start::At(from)) = (here, on, leg.start) {
            out.push(from.flat());
        }
        on = here;
    }
    out
}

/// The path entered as `entry` asks: straight down into the stock only where a plunge is asked, no steeper than its
/// slope, round its own radius by a helix.
fn gone_down_as_asked(path: &Toolpath, entry: Entry) -> Result<(), TestCaseError> {
    let steep = kit::steepest_ramp(path);
    if entry == Entry::Plunge {
        prop_assert!(steep <= 0.0, "a ramp of {steep} where a plunge is asked");
        return Ok(());
    }
    let solid = kit::plunged_into_solid(path, kit::heights().top(), Length::mm(RADIUS));
    prop_assert_eq!(solid, None, "straight down into the stock");
    prop_assert!(steep > 0.0, "no way down");
    if let Entry::Helix(helix) = entry {
        for leg in path.legs().filter(|leg| leg.step.kind() == MoveKind::Ramp) {
            let Some(Curve::Round(arc)) = kit::seen_from_above(&leg) else {
                return Err(TestCaseError::fail("a helix goes straight"));
            };
            prop_assert!((arc.radius - helix.radius().mm).abs() <= tol::WELD.mm, "round {}", arc.radius);
        }
    }
    Ok(())
}

fn cut_as_asked(asked: &Asked) -> Result<(), TestCaseError> {
    let chains = [asked.part.chain()];
    let laid = kit::sided(&chains, asked.side);
    let [from, to, ..] = asked.part.corners();
    let start = asked.start.map(|share| from + (to - from) * share);
    let job = ProfileJob { entry: asked.entry, start, ..kit::job(&laid, asked.direction, asked.leads) };
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    for q in kit::samples(&path, &kit::FED) {
        prop_assert!(kit::gap(&chains, q) >= RADIUS - tol::OFFSET.mm, "cuts into the part at {:?}", q);
    }
    gone_down_as_asked(&path, asked.entry)?;
    // thirty laps at most along a lead too short for its slope; a helix takes as many as it asks
    let lead = length_of(asked.leads.lead_in);
    let laps = if matches!(asked.entry, Entry::Ramp(_)) && lead > 0.0 { 2.0 / (60.0 * lead) } else { 0.0 };
    let steep = kit::steepest_ramp(&path);
    prop_assert!(steep <= 1.001 * steepest(asked.entry).max(laps), "{} down a millimetre", steep);
    for (kind, lead) in [(MoveKind::LeadIn, asked.leads.lead_in), (MoveKind::LeadOut, asked.leads.lead_out)] {
        let wanted = length_of(lead);
        let found = runs(&path, kind);
        let levels = if wanted > 0.0 { 4 } else { 0 };
        prop_assert_eq!(found.len(), levels, "{:?}", kind);
        prop_assert!(found.iter().all(|long| (long - wanted).abs() <= tol::WELD.mm), "{:?}: {:?}", kind, found);
    }
    if let Some(start) = start {
        let off = begins(&path).into_iter().map(|at| at.distance(start)).fold(0.0, f64::max);
        prop_assert!((off - RADIUS).abs() <= tol::WELD.mm, "begins {} from the start asked", off);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn a_contour_is_entered_and_left_as_asked(asked in asked()) {
        cut_as_asked(&asked)?;
    }

    #[test]
    fn a_pocket_is_entered_as_asked(
        part in part(60.0),
        entry in entry(),
        share in 0.3..1.0f64,
        finish in prop::option::of(0.1..1.0f64),
    ) {
        let region = Region { outer: part.chain(), holes: Vec::new() };
        let stepover = Stepover::new(Length::mm(RADIUS * share)).expect("a stepover");
        let finish = finish.map(|mm| FinishStock::new(Length::mm(mm)).expect("a finish"));
        let job = PocketJob { entry, finish, ..kit::pocket(std::slice::from_ref(&region), stepover) };
        let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        for q in kit::samples(&path, &kit::FED) {
            prop_assert!(region.contains(q.flat()), "out of the pocket at {:?}", q);
            let off = region.distance_to(q.flat()).expect("walls");
            prop_assert!(off >= RADIUS - tol::OFFSET.mm, "into a wall at {:?}", q);
        }
        gone_down_as_asked(&path, entry)?;
    }

    /// EVERY INNER CORNER IS OPENED TO ITS VERTEX: the cutter's edge touches it and goes no further, at every level,
    /// and away from the corners the path is the one with the fillets left.
    #[test]
    fn a_relieved_window_takes_a_square_part(part in part(40.0), finish in prop::option::of(0.1..1.0f64)) {
        let chains = [part.chain()];
        let laid = kit::sided(&chains, Side::Inside);
        let finish = finish.map(|mm| FinishStock::new(Length::mm(mm)).expect("a finish"));
        let plain = kit::job(&laid, Direction::Climb, kit::direct());
        let job = |corners| ProfileJob { corners, finish, ..plain }.toolpath();
        let opened = job(InnerCorners::Relieved).expect("a window");
        let left = job(InnerCorners::Rounded).expect("a window");
        let bottom = kit::heights().bottom();
        let near = |path: &Toolpath, corner: Point2| {
            let cuts = kit::samples(path, &[MoveKind::Cut]).into_iter();
            let deep = cuts.filter(|q| (q.z - bottom).abs() <= tol::WELD.mm);
            deep.map(|q| q.flat().distance(corner)).fold(f64::INFINITY, f64::min)
        };
        for corner in part.corners() {
            let found = near(&opened, corner);
            prop_assert!((found - RADIUS).abs() <= tol::WELD.mm, "the edge stands {} off the vertex", found - RADIUS);
            prop_assert!(near(&left, corner) > RADIUS + 0.05);
        }
        // the cutter leaves the walls only towards a vertex
        for q in kit::samples(&opened, &[MoveKind::Cut]) {
            let off = part.corners().into_iter().map(|c| q.flat().distance(c)).fold(f64::INFINITY, f64::min);
            prop_assert!(off >= RADIUS - tol::WELD.mm, "past a vertex at {:?}", q);
            prop_assert!(chains[0].contains(q.flat()), "out of the window at {:?}", q);
        }
    }

    #[test]
    fn a_relieved_pocket_takes_a_square_part(
        part in part(40.0),
        share in 0.3..1.0f64,
        finish in prop::option::of(0.1..1.0f64),
    ) {
        let region = Region { outer: part.chain(), holes: Vec::new() };
        let stepover = Stepover::new(Length::mm(RADIUS * share)).expect("a stepover");
        let plain = kit::pocket(std::slice::from_ref(&region), stepover);
        let finish = finish.map(|mm| FinishStock::new(Length::mm(mm)).expect("a finish"));
        let path = PocketJob { corners: InnerCorners::Relieved, finish, ..plain }.toolpath().expect("a pocket");
        for corner in part.corners() {
            let cuts = kit::samples(&path, &[MoveKind::Cut]).into_iter();
            let found = cuts.map(|q| q.flat().distance(corner)).fold(f64::INFINITY, f64::min);
            prop_assert!((found - RADIUS).abs() <= tol::WELD.mm, "the edge stands {} off the vertex", found - RADIUS);
        }
    }
}

/// A CORNER FILLETED IN THE PART IS OPENED TO ITS FILLET, not to the vertex the sides would meet at; a fillet the
/// cutter goes round is no corner, nor is a hole, an ellipse or the outside of a block.
#[test]
fn a_filleted_corner_is_opened_to_its_fillet_and_a_smooth_wall_is_left_alone() {
    let size = Vec2 { x: 40.0, y: 30.0 };
    let path = |chain: &Contour<usize>, side, corners| {
        let laid = kit::sided(std::slice::from_ref(chain), side);
        ProfileJob { corners, ..kit::job(&laid, Direction::Climb, kit::direct()) }.toolpath().expect("a contour")
    };
    let tight = kit::rounded_rectangle(size, 1.0);
    let opened = path(&tight, Side::Inside, InnerCorners::Relieved);
    assert_ne!(opened, path(&tight, Side::Inside, InnerCorners::Rounded));
    for q in kit::samples(&opened, &[MoveKind::Cut]) {
        let off = kit::gap(std::slice::from_ref(&tight), q);
        assert!(off >= 2.0, "the cutter runs through the fillet at {q:?}");
    }
    let vertex = Point2 { x: 19.0, y: 14.0 } + Vec2 { x: 1.0, y: 1.0 } * core::f64::consts::FRAC_1_SQRT_2;
    let near = kit::samples(&opened, &[MoveKind::Cut]).into_iter().map(|q| q.flat().distance(vertex));
    let near = near.fold(f64::INFINITY, f64::min);
    assert!((near - RADIUS).abs() <= tol::WELD.mm, "the edge stands {} off the fillet", near - RADIUS);
    for chain in [kit::rounded_rectangle(size, 5.0), kit::circle(Point2::ORIGIN, 12.0), kit::ellipse()] {
        let alike = |corners| path(&chain, Side::Inside, corners);
        assert_eq!(alike(InnerCorners::Relieved), alike(InnerCorners::Rounded));
    }
    let block = kit::square(30.0);
    let alike = |corners| path(&block, Side::Outside, corners);
    assert_eq!(alike(InnerCorners::Relieved), alike(InnerCorners::Rounded));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// THE PLACE ASKED IS OF THE LOOP IT STANDS BY: a plate with a window begun anywhere along its outline, its corners
    /// too, with leads its window has no room for at a corner, is cut, its outline begun at the place, the window where
    /// it begins by itself.
    #[test]
    fn a_place_asked_on_an_outline_leaves_the_window_to_begin_by_itself(share in 0.0..=1.0f64, size in 0.5..3.0f64) {
        let at = |x, y| Point2 { x, y };
        let outline = kit::polygon(&[at(0.0, 0.0), at(80.0, 0.0), at(80.0, 60.0), at(0.0, 60.0)]);
        let window = kit::polygon(&[at(20.0, 15.0), at(60.0, 15.0), at(60.0, 45.0), at(20.0, 45.0)]);
        let sided = |chain, side| SidedChain { chain, side };
        let chains = [sided(window, Side::Inside), sided(outline, Side::Outside)];
        let size = LeadSize::new(Length::mm(size)).expect("a lead");
        let leads = Leads { lead_in: Lead::Arc(size), lead_out: Lead::Arc(size) };
        let job = |start| ProfileJob { start, ..kit::job(&chains, Direction::Climb, leads) }.toolpath();
        let place = at(80.0 * share, 0.0);
        let path = job(Some(place)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        let begun = begins(&path);
        let alone = begins(&job(None).expect("a plate with a window"));
        for (index, at) in begun.iter().enumerate() {
            if index < begun.len() / 2 {
                prop_assert!(at.distance(alone[index]) <= tol::WELD.mm, "the window begins at {:?}", at);
            } else {
                prop_assert!((at.distance(place) - RADIUS).abs() <= tol::WELD.mm, "the outline begins at {:?}", at);
            }
        }
    }

    /// A LOOP BEGUN AT A CORNER THAT IS RELIEVED is left the way its wall runs there, not the way the cutter comes back
    /// out of the corner: the lead out has the room it has with the corner left round.
    #[test]
    fn a_loop_begun_at_a_relieved_corner_is_left_along_its_wall(size in 0.5..10.0f64, side in 30.0..60.0f64) {
        let chains = [kit::square(side)];
        let laid = kit::sided(&chains, Side::Inside);
        let lead_out = Lead::Straight(LeadSize::new(Length::mm(size)).expect("a lead"));
        let leads = Leads { lead_in: Lead::Direct, lead_out };
        let corner = chains[0].edges()[0].curve.at(0.0);
        let job = ProfileJob { start: Some(corner), ..kit::job(&laid, Direction::Climb, leads) };
        let path = |corners| ProfileJob { corners, ..job }.toolpath().expect("a window");
        let left = |path: &Toolpath| {
            let outs = path.legs().filter(|leg| leg.step.kind() == MoveKind::LeadOut).map(|leg| leg.step.to());
            outs.collect::<Vec<_>>()
        };
        prop_assert_eq!(left(&path(InnerCorners::Relieved)), left(&path(InnerCorners::Rounded)));
    }
}

/// THE FINISHING PASS IS LED ONTO THE WALL TOO: at the full depth it comes by its lead, the passes before having
/// cleared the way of it.
#[test]
fn the_last_pass_at_the_full_depth_is_led_onto_the_wall() {
    let chains = [kit::square(60.0)];
    let arc = Lead::Arc(LeadSize::new(Length::mm(3.0)).expect("a lead"));
    let leads = Leads { lead_in: arc, lead_out: Lead::Direct };
    for side in [Side::Outside, Side::Inside] {
        for entry in [Entry::Ramp(EntrySlope::DEFAULT), Entry::Plunge] {
            let laid = kit::sided(&chains, side);
            let finish = Some(FinishStock::new(Length::mm(0.5)).expect("a finish"));
            let path = ProfileJob { finish, entry, ..kit::job(&laid, Direction::Climb, leads) }.toolpath();
            let path = path.expect("a contour");
            let led = runs(&path, MoveKind::LeadIn);
            assert_eq!(led.len(), 5, "{side:?}: four passes by the steps and the last one: {led:?}");
            let arcs = path.legs().filter(|leg| leg.step.kind() == MoveKind::LeadIn);
            let round = arcs.filter(|leg| matches!(kit::seen_from_above(leg), Some(Curve::Round(_))));
            assert_eq!(round.count(), 5, "{side:?}: a pass comes onto the wall with no arc");
        }
    }
}
