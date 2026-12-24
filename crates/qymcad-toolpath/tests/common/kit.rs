//! What the probes of the toolpath share: the shapes a profile is run round, the cutter and the settings of a plain
//! job, and the readings of a toolpath the invariants are checked by.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Arc2, Bulge, Closure, Contour, Curve, EllipseArc2, Segment2, Sweep, TaggedEdge};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Angle, Length, Point2, Point3, Vec2, ring_area, tol};
use qymcad_mesh::Triangle3;
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_toolpath::{
    ClearBy, ConeSize, Course, Direction, EndMill, Entry, EntrySlope, Feed, FeedTable, FlatEndMillSize, Heights,
    HeightsSpec, InnerCorners, Lead, LeadSize, Leads, Motion, MoveKind, PocketJob, ProfileJob, Side, SidedChain,
    SpindleTurn, Start, StepDown, Stepover, Surface, Toolpath,
};

/// How the triangles a work tries on four threads stand to those it tries on one.
#[derive(Clone, Copy)]
pub(crate) enum Tries {
    /// As many.
    Alike,
    /// More by a twentieth at most: levels are read ahead of the stock, and one come to with less of it is read again.
    Ahead,
}

/// `laid` over the part `triangles` is the same path on the thread of its caller and on four, by the triangles tried
/// under the cutter `tries` allows - and wanted no more in the middle of it, it is laid on neither.
pub(crate) fn same_on_threads<E: std::fmt::Debug>(
    triangles: &[Triangle3],
    tries: Tries,
    laid: impl Fn(&Surface, &dyn Fn() -> bool) -> Result<Toolpath, E>,
) {
    let pool = ThreadPool::start(ThreadCount::new(4)).expect("a pool");
    let threads = pool.budget();
    let surfaces = [None, Some(&threads)].map(|threads| Surface::of_on(triangles, threads).expect("a part"));
    let asked = std::cell::Cell::new(0_u32);
    let of = |surface: &Surface| {
        asked.set(0);
        counted(|| {
            laid(surface, &|| {
                asked.set(asked.get() + 1);
                false
            })
        })
    };
    let alone = of(&surfaces[0]);
    let alone_asked = asked.get();
    let abreast = of(&surfaces[1]);
    let touched = [&alone, &abreast].map(|one| one.work.of(WorkKind::TriangleTouched));
    assert!(alone.answer.is_ok(), "GUARD: no path: {:?}", alone.answer.err());
    assert_eq!(alone.answer.ok(), abreast.answer.ok(), "the threads change the path");
    let more = match tries {
        Tries::Alike => 0,
        Tries::Ahead => touched[0] / 20,
    };
    assert!((touched[0]..=touched[0] + more).contains(&touched[1]), "the threads change the work: {touched:?}");
    // alone it is asked as often each time; on many threads between the items the calling one works itself, fewer or
    // more of them as the others take: laid to its end there, it was asked no more often than it was wanted
    for (surface, most) in surfaces.iter().zip([alone_asked / 2, 2.min(alone_asked / 2)]) {
        asked.set(0);
        let stopped = || {
            asked.set(asked.get() + 1);
            asked.get() > most
        };
        let given_up = laid(surface, &stopped).is_err();
        let few = surface.threads().is_some() && asked.get() <= most;
        assert!(given_up || few, "a path wanted no more is laid to its end");
        assert!(asked.get() <= most + 1, "a path wanted no more goes on: asked {} times past {most}", asked.get());
    }
}

/// A shape a profile is run round, by name.
pub(crate) struct Shape {
    /// What the shape is, for the message of a failed probe.
    pub(crate) name: &'static str,
    /// The chain.
    pub(crate) chain: Contour<usize>,
}

/// The square of `side` about the origin, counter-clockwise.
pub(crate) fn square(side: f64) -> Contour<usize> {
    let h = 0.5 * side;
    let corners = [Point2 { x: -h, y: -h }, Point2 { x: h, y: -h }, Point2 { x: h, y: h }, Point2 { x: -h, y: h }];
    polygon(&corners)
}

/// The closed chain of straight sides through `corners`, in their order.
pub(crate) fn polygon(corners: &[Point2]) -> Contour<usize> {
    let vertices: Vec<Bulge> = corners.iter().map(|&at| Bulge { at, bulge: 0.0 }).collect();
    Contour::of_bulges(&vertices, Closure::Closed).expect("the sides of a polygon meet")
}

/// The whole circle of `radius` about `centre`.
pub(crate) fn circle(centre: Point2, radius: f64) -> Contour<usize> {
    let curve = Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole });
    Contour::new(vec![TaggedEdge { curve, tag: 0 }]).expect("a circle is a contour")
}

/// The rectangle `size` (width along X, height along Y) about the origin with corners rounded by `r`,
/// counter-clockwise.
pub(crate) fn rounded_rectangle(size: Vec2, r: f64) -> Contour<usize> {
    let w = 0.5 * size.x;
    let h = 0.5 * size.y;
    let quarter = (core::f64::consts::PI / 8.0).tan();
    let vertices = [
        Bulge { at: Point2 { x: -w + r, y: -h }, bulge: 0.0 },
        Bulge { at: Point2 { x: w - r, y: -h }, bulge: quarter },
        Bulge { at: Point2 { x: w, y: -h + r }, bulge: 0.0 },
        Bulge { at: Point2 { x: w, y: h - r }, bulge: quarter },
        Bulge { at: Point2 { x: w - r, y: h }, bulge: 0.0 },
        Bulge { at: Point2 { x: -w + r, y: h }, bulge: quarter },
        Bulge { at: Point2 { x: -w, y: h - r }, bulge: 0.0 },
        Bulge { at: Point2 { x: -w, y: -h + r }, bulge: quarter },
    ];
    Contour::of_bulges(&vertices, Closure::Closed).expect("a rounded rectangle is a contour")
}

/// The slot `size` (length along X, width along Y) about the origin: two lines and two half circles,
/// counter-clockwise.
pub(crate) fn slot(size: Vec2) -> Contour<usize> {
    let r = 0.5 * size.y;
    let straight = 0.5 * size.x - r;
    let vertices = [
        Bulge { at: Point2 { x: -straight, y: -r }, bulge: 0.0 },
        Bulge { at: Point2 { x: straight, y: -r }, bulge: 1.0 },
        Bulge { at: Point2 { x: straight, y: r }, bulge: 0.0 },
        Bulge { at: Point2 { x: -straight, y: r }, bulge: 1.0 },
    ];
    Contour::of_bulges(&vertices, Closure::Closed).expect("a slot is a contour")
}

/// An open chain: a line, a quarter arc and a line, an L with a rounded corner.
pub(crate) fn open_ell() -> Contour<usize> {
    let quarter = (core::f64::consts::PI / 8.0).tan();
    let vertices = [
        Bulge { at: Point2 { x: -20.0, y: -10.0 }, bulge: 0.0 },
        Bulge { at: Point2 { x: 10.0, y: -10.0 }, bulge: quarter },
        Bulge { at: Point2 { x: 20.0, y: 0.0 }, bulge: 0.0 },
        Bulge { at: Point2 { x: 20.0, y: 20.0 }, bulge: 0.0 },
    ];
    Contour::of_bulges(&vertices, Closure::Open).expect("an open L is a contour")
}

/// A C of 42 x 40, counter-clockwise, its cavity of 20 x 16 opening to +X by a mouth 4 mm wide between lips 8 mm
/// thick: the outside of the 6 mm cutter closes the mouth and leaves the cavity a hole of its own, run the other way
/// round; inside, each lip leaves the cutter's centre a strip 2 mm wide.
pub(crate) fn c_shape() -> Contour<usize> {
    let corners = [
        Point2 { x: -20.0, y: -20.0 },
        Point2 { x: 22.0, y: -20.0 },
        Point2 { x: 22.0, y: -2.0 },
        Point2 { x: 14.0, y: -2.0 },
        Point2 { x: 14.0, y: -8.0 },
        Point2 { x: -6.0, y: -8.0 },
        Point2 { x: -6.0, y: 8.0 },
        Point2 { x: 14.0, y: 8.0 },
        Point2 { x: 14.0, y: 2.0 },
        Point2 { x: 22.0, y: 2.0 },
        Point2 { x: 22.0, y: 20.0 },
        Point2 { x: -20.0, y: 20.0 },
    ];
    polygon(&corners)
}

/// The whole ellipse 30 x 20 about the origin, counter-clockwise: its tightest bend, 100 / 15 = 6.7 mm at the ends
/// of its long axis, is wider than the 3 mm the 6 mm cutter keeps inside.
pub(crate) fn ellipse() -> Contour<usize> {
    let curve = Curve::Oval(EllipseArc2 {
        centre: Point2 { x: 0.0, y: 0.0 },
        major: Vec2 { x: 15.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 10.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    Contour::new(vec![TaggedEdge { curve, tag: 0 }]).expect("an ellipse is a contour")
}

/// The four closed shapes every side and direction is run round, each wide enough inside for the 6 mm cutter.
pub(crate) fn shapes() -> Vec<Shape> {
    vec![
        Shape { name: "square 30", chain: square(30.0) },
        Shape { name: "circle r12", chain: circle(Point2 { x: 0.0, y: 0.0 }, 12.0) },
        Shape { name: "rounded rectangle 40 x 30 r5", chain: rounded_rectangle(Vec2 { x: 40.0, y: 30.0 }, 5.0) },
        Shape { name: "slot 40 x 16", chain: slot(Vec2 { x: 40.0, y: 16.0 }) },
    ]
}

/// A flat end mill of 6 mm, two flutes, 20 mm of flute.
pub(crate) fn mill_6() -> EndMill {
    EndMill::new(FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) })
        .expect("a 6 mm end mill")
}

/// The 6 mm end mill with its corner rounded by `corner`; the flat one for none.
pub(crate) fn mill_rounded(corner: f64) -> EndMill {
    if corner > 0.0 { mill_6().with_corner(Length::mm(corner)).expect("a corner within the radius") } else { mill_6() }
}

/// Clearance 10, retract 3, top 0, bottom -7.
pub(crate) fn heights() -> Heights {
    Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -7.0 }).expect("heights in order")
}

/// A step down of 2 mm: four passes over 7 mm, the last of 1 mm.
pub(crate) fn step_2() -> StepDown {
    StepDown::new(Length::mm(2.0)).expect("a step down")
}

/// 800 mm/min along the cut, 200 down.
pub(crate) fn feeds() -> FeedTable {
    FeedTable { cut: Feed::new(800.0).expect("a feed"), plunge: Feed::new(200.0).expect("a feed") }
}

/// The leads a probe is run with, by name.
pub(crate) struct NamedLeads {
    /// What the leads are, for the message of a failed probe.
    pub(crate) name: &'static str,
    /// The leads.
    pub(crate) leads: Leads,
}

/// No lead, straight leads of 2 mm and arc leads of 1.5 mm.
pub(crate) fn every_lead() -> Vec<NamedLeads> {
    let straight = Lead::Straight(LeadSize::new(Length::mm(2.0)).expect("a lead"));
    let arc = Lead::Arc(LeadSize::new(Length::mm(1.5)).expect("a lead"));
    vec![
        NamedLeads { name: "direct", leads: Leads { lead_in: Lead::Direct, lead_out: Lead::Direct } },
        NamedLeads { name: "straight 2", leads: Leads { lead_in: straight, lead_out: straight } },
        NamedLeads { name: "arc 1.5", leads: Leads { lead_in: arc, lead_out: arc } },
    ]
}

/// The leads of a cutter run on its chain: none.
pub(crate) fn direct() -> Leads {
    Leads::DIRECT
}

/// Every one of `chains` cut on `side`.
pub(crate) fn sided(chains: &[Contour<usize>], side: Side) -> Vec<SidedChain<usize>> {
    chains.iter().map(|chain| SidedChain { chain: chain.clone(), side }).collect()
}

/// The plain job over `chains`: the 6 mm cutter, the heights above, 2 mm a pass, no stock, the spindle clockwise; a
/// probe of the other spindle sets it on the job.
pub(crate) fn job(chains: &[SidedChain<usize>], direction: Direction, leads: Leads) -> ProfileJob<'_, usize> {
    ProfileJob {
        chains,
        tool: mill_6(),
        heights: heights(),
        step_down: step_2(),
        stock_to_leave: Length::mm(0.0),
        finish: None,
        feeds: feeds(),
        leads,
        tabs: None,
        entry: Entry::Ramp(EntrySlope::DEFAULT),
        start: None,
        corners: InnerCorners::Rounded,
        direction,
        spindle: SpindleTurn::Clockwise,
        compensation: qymcad_toolpath::Compensation::InComputer,
        between: qymcad_toolpath::Between::Lift,
        aside: None,
    }
}

/// The plain pocket of `regions`: the 6 mm cutter, the heights above, 2 mm a pass, its rings `stepover` apart, climb,
/// no stock, down a ramp.
pub(crate) fn pocket(regions: &[Region<usize>], stepover: Stepover) -> PocketJob<'_, usize> {
    PocketJob {
        regions,
        tool: mill_6(),
        heights: heights(),
        step_down: step_2(),
        stepover,
        clearing: ClearBy::Rings,
        stock_to_leave: Length::mm(0.0),
        finish: None,
        entry: Entry::Ramp(EntrySlope::DEFAULT),
        corners: InnerCorners::Rounded,
        feeds: feeds(),
        direction: Direction::Climb,
        spindle: SpindleTurn::Clockwise,
        between: qymcad_toolpath::Between::Lift,
        leads: direct(),
        compensation: qymcad_toolpath::Compensation::InComputer,
    }
}

/// The places of the tip along every move of `kinds`, half a millimetre at most apart.
pub(crate) fn samples(path: &Toolpath, kinds: &[MoveKind]) -> Vec<Point3> {
    tips(path, kinds, 0.5)
}

/// The places of the tip along every move of the kinds, `apart` at most, both ends among them.
pub(crate) fn tips(path: &Toolpath, kinds: &[MoveKind], apart: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    for leg in path.legs().filter(|leg| kinds.contains(&leg.step.kind())) {
        let Some(course) = leg.course() else { continue };
        let mut far = 0.0;
        while far < course.length() - tol::SAME_POINT.mm {
            out.push(course.at(far / course.length()));
            far += apart;
        }
        out.push(course.to());
    }
    out
}

/// Every kind of move, the rapids too.
pub(crate) const EVERY: [MoveKind; 7] = [
    MoveKind::Rapid,
    MoveKind::Cut,
    MoveKind::Plunge,
    MoveKind::Ramp,
    MoveKind::LeadIn,
    MoveKind::LeadOut,
    MoveKind::Retract,
];

/// Every kind of move run along what is cut: neither down to it nor off it.
pub(crate) const ALONG: [MoveKind; 4] = [MoveKind::Cut, MoveKind::Ramp, MoveKind::LeadIn, MoveKind::LeadOut];

/// Every kind of fed move.
pub(crate) const FED: [MoveKind; 6] =
    [MoveKind::Cut, MoveKind::Plunge, MoveKind::Ramp, MoveKind::LeadIn, MoveKind::LeadOut, MoveKind::Retract];

/// How far `p` stands from the nearest of `chains`, seen from above.
pub(crate) fn gap(chains: &[Contour<usize>], p: Point3) -> f64 {
    gap_2(chains, p.flat())
}

/// How far `q` stands from the nearest of `chains`.
fn gap_2(chains: &[Contour<usize>], q: Point2) -> f64 {
    chains.iter().filter_map(|chain| chain.distance_to(q)).fold(f64::INFINITY, f64::min)
}

/// A hand of a cut: the side of its motion the wall stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hand {
    /// The wall on the left of the motion.
    Left,
    /// The wall on the right of the motion.
    Right,
}

/// The hand the wall stands on: climb with the spindle clockwise keeps the wall on the right of the motion, and
/// either the other direction or the other spindle turns it over.
pub(crate) fn wanted(direction: Direction, spindle: SpindleTurn) -> Hand {
    match (direction, spindle) {
        (Direction::Climb, SpindleTurn::Clockwise) | (Direction::Conventional, SpindleTurn::CounterClockwise) => {
            Hand::Right
        }
        (Direction::Conventional, SpindleTurn::Clockwise) | (Direction::Climb, SpindleTurn::CounterClockwise) => {
            Hand::Left
        }
    }
}

/// The hand of every cut of `path`: a probe 0.01 mm to the left of the middle of the cut stands nearer the chains
/// than the cut where the wall is on the left.
pub(crate) fn hands(path: &Toolpath, chains: &[Contour<usize>]) -> Vec<Hand> {
    let mut out = Vec::new();
    for leg in path.legs() {
        if leg.step.kind() != MoveKind::Cut {
            continue;
        }
        let Some(curve) = seen_from_above(&leg) else { continue };
        let Some(way) = curve.tangent(0.5) else { continue };
        let middle = curve.at(0.5);
        let probe = middle + way.left().get() * 0.01;
        out.push(if gap_2(chains, probe) < gap_2(chains, middle) { Hand::Left } else { Hand::Right });
    }
    out
}

/// The curve a fed move of `leg` draws seen from above.
pub(crate) fn seen_from_above(leg: &qymcad_toolpath::Leg<'_>) -> Option<Curve> {
    Some(match leg.course()? {
        Course::Straight { from, to } => Curve::Line(Segment2 { from: from.flat(), to: to.flat() }),
        Course::Round(helix) => Curve::Round(helix.round()),
    })
}

/// A cut made already: where it runs seen from above, and how deep.
struct Made {
    along: Curve,
    z: f64,
}

/// How near an offset and the lines along an arc are laid.
pub(crate) const LAID_WITHIN: Length = Length::mm(tol::OFFSET.mm + tol::SAG_MIN.mm);

/// Whether a cutter of `radius` standing at `to` touches only what the cuts `made` took away as deep: its middle and
/// twelve places of its rim each stand within the radius of one of them, to within what an offset is laid by.
fn stands_clear(made: &[Made], to: Point3, radius: Length) -> bool {
    stands_clear_within(made, to, &PlungeAsk { top: 0.0, radius, within: LAID_WITHIN })
}

/// What a straight way down is weighed by.
pub(crate) struct PlungeAsk {
    /// The top of the material.
    pub(crate) top: f64,
    /// The radius of the cutter.
    pub(crate) radius: Length,
    /// How far past the radius of a cut made its floor is still taken for cut.
    pub(crate) within: Length,
}

/// [`stands_clear`] for the radius and the slack of `ask`.
fn stands_clear_within(made: &[Made], to: Point3, ask: &PlungeAsk) -> bool {
    let PlungeAsk { radius, within, .. } = ask;
    let radius = radius.mm;
    let at = to.flat();
    let rim = (0..12_u32).map(|k| {
        let turn = Angle::degrees(30.0 * f64::from(k));
        Point2 { x: at.x + radius * turn.cos(), y: at.y + radius * turn.sin() }
    });
    // only a cut two radii off reaches any of these places
    let reach = 2.0 * radius + within.mm;
    let as_deep = made.iter().filter(|one| one.z <= to.z + tol::SAME_POINT.mm);
    let near: Vec<&Made> = as_deep.filter(|one| one.along.nearest(at).point.distance(at) <= reach).collect();
    let cut = |p: Point2| near.iter().any(|one| one.along.nearest(p).point.distance(p) <= radius + within.mm);
    std::iter::once(at).chain(rim).all(cut)
}

/// The first place a cutter of `radius` goes straight down into material: a plunge ending under `top` where no cut
/// before it passed as deep, its foot for a ramp. `None`: every way into the solid is a ramp.
pub(crate) fn plunged_into_solid(path: &Toolpath, top: f64, radius: Length) -> Option<Point3> {
    plunged_past(path, &PlungeAsk { top, radius, within: LAID_WITHIN })
}

/// [`plunged_into_solid`] with the slack of `ask`.
pub(crate) fn plunged_past(path: &Toolpath, ask: &PlungeAsk) -> Option<Point3> {
    let mut made: Vec<Made> = Vec::new();
    for leg in path.legs() {
        let to = leg.step.to();
        match leg.step.kind() {
            MoveKind::Cut | MoveKind::LeadIn | MoveKind::LeadOut => {
                made.extend(seen_from_above(&leg).map(|along| Made { along, z: to.z }));
            }
            MoveKind::Ramp => {
                let foot = Curve::Line(Segment2 { from: to.flat(), to: to.flat() });
                made.push(Made { along: foot, z: to.z });
            }
            MoveKind::Plunge if to.z < ask.top - tol::SAME_POINT.mm => {
                if !stands_clear_within(&made, to, ask) {
                    return Some(to);
                }
            }
            MoveKind::Plunge | MoveKind::Rapid | MoveKind::Retract => {}
        }
    }
    None
}

/// The first place a cutter of `radius` meets material on a way onto a cut longer than `stepover`: only the last
/// stepover of such a way may take any, all before it goes over the floor cut already.
pub(crate) fn crossed_the_solid(path: &Toolpath, stepover: Stepover, radius: Length) -> Option<Point3> {
    let mut made: Vec<Made> = Vec::new();
    for leg in path.legs() {
        let to = leg.step.to();
        if leg.step.kind() == MoveKind::Cut {
            made.extend(seen_from_above(&leg).map(|along| Made { along, z: to.z }));
            continue;
        }
        let Start::At(from) = leg.start else { continue };
        if leg.step.kind() != MoveKind::LeadIn || from.distance(to) <= stepover.length().mm + 2.0 * tol::OFFSET.mm {
            continue;
        }
        let Some(way) = seen_from_above(&leg) else { continue };
        let places = (0..=16).map(|k| Point3::at(way.at(f64::from(k) / 16.0), to.z));
        let met = places.into_iter().find(|p| !stands_clear(&made, *p, radius));
        if met.is_some() {
            return met;
        }
    }
    None
}

/// How many times the cutter rises from the floor of a level and comes back to it with no ramp: a way up where the
/// floor was no way on.
pub(crate) fn rises_for_nothing(path: &Toolpath) -> usize {
    let kinds: Vec<MoveKind> = path.moves().iter().map(qymcad_toolpath::Move::kind).collect();
    let came_down = |pair: &&[MoveKind]| pair[0] == MoveKind::Plunge && pair[1] != MoveKind::Ramp;
    kinds.windows(2).filter(came_down).count()
}

/// The steepest ramp of `path`: how far down a millimetre along it goes; zero with no ramp.
pub(crate) fn steepest_ramp(path: &Toolpath) -> f64 {
    let ramps = path.legs().filter(|leg| leg.step.kind() == MoveKind::Ramp);
    let slopes = ramps.filter_map(|leg| {
        let Start::At(from) = leg.start else { return None };
        Some((from.z - leg.step.to().z) / seen_from_above(&leg)?.length())
    });
    slopes.fold(0.0, f64::max)
}

/// The slope an end mill goes down by: the tangent of 3 deg, and the rounding of it.
pub(crate) const GENTLE: f64 = 0.0525;

/// How many plunges the toolpath makes.
pub(crate) fn plunges(path: &Toolpath) -> usize {
    path.moves().iter().filter(|step| step.kind() == MoveKind::Plunge).count()
}

/// The signed area of the first pass of cuts, seen from above: positive when the cutter ran it counter-clockwise.
pub(crate) fn first_pass_area(path: &Toolpath) -> f64 {
    let mut ring: Vec<Point2> = Vec::new();
    let mut began = false;
    for leg in path.legs() {
        match leg.step.kind() {
            MoveKind::Plunge if began => break,
            MoveKind::Plunge => began = true,
            MoveKind::Cut => {
                let Start::At(from) = leg.start else { continue };
                ring.push(from.flat());
                if let Motion::Arc { .. } = leg.step.motion() {
                    let laid = leg.laid(tol::SAG_MIN).expect("a move from where the one before ended");
                    ring.extend(laid.into_iter().skip(1).map(Point3::flat));
                    ring.pop();
                }
            }
            MoveKind::Rapid | MoveKind::Ramp | MoveKind::LeadIn | MoveKind::LeadOut | MoveKind::Retract => {}
        }
    }
    ring_area(&ring)
}

/// A sharp cone of 6 mm of the whole angle `degrees`, two flutes; one with a flat point is this one with its `tip`.
pub(crate) fn cone(degrees: f64) -> ConeSize {
    ConeSize { diameter: Length::mm(6.0), included: Angle::degrees(degrees), tip: Length::mm(0.0), flutes: 2 }
}

/// How much deeper the point of `cone` stands for every mm wider: one over the tangent of half its angle.
pub(crate) fn rise(cone: ConeSize) -> f64 {
    1.0 / (cone.included.to_radians() / 2.0).tan()
}

/// How many times the cutter rises to the retract plane or over it along `path`.
pub(crate) fn rises(path: &Toolpath) -> usize {
    path.moves().iter().filter(|step| step.kind() == MoveKind::Retract).count()
}

/// The levels the cutter cuts at along `path`, in thousandths of a mm, each once.
pub(crate) fn levels_cut(path: &Toolpath) -> Vec<i64> {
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
