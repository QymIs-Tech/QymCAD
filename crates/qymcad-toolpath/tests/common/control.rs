//! THE CONTROL MODEL the probes of compensation share: what a controller told a line runs its centre along, and the
//! laws a compensated span holds - on and off along a straight fed move, no rapid in it, no turn back, the centre laid
//! by the controller the one the program lays. The one job owned here: a controller as the contour and the pocket are
//! told it.

use qymcad_curve2::{Contour, Curve, LineJoints, Offset, OffsetSide, TaggedEdge};
use qymcad_math::{Length, Point3, Vec2, tol};
use qymcad_toolpath::{
    CompSide, CompSpan, Compensation, Lead, LeadSize, Leads, Leg, Motion, Move, MoveKind, Start, ToldStep, Toolpath,
};

use super::kit::{gap, mill_6, seen_from_above};

/// The shape of a lead.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LeadShape {
    /// A straight lead.
    Straight,
    /// An arc lead.
    Arc,
}

/// Leads in and out of `length` mm, of `shape`.
pub(crate) fn leads(length: f64, shape: LeadShape) -> Leads {
    let size = LeadSize::new(Length::mm(length)).expect("a lead");
    let lead = match shape {
        LeadShape::Straight => Lead::Straight(size),
        LeadShape::Arc => Lead::Arc(size),
    };
    Leads { lead_in: lead, lead_out: lead }
}

/// The radius of the 6 mm cutter of the kit, mm.
pub(crate) fn radius() -> f64 {
    mill_6().radius().mm
}

/// What a cutter runs of a span at one level, seen from above, with no move along Z alone in it.
pub(crate) struct Stretch {
    /// The level.
    pub(crate) level: f64,
    /// The moves, end to end.
    pub(crate) curves: Vec<Curve>,
}

/// THE STRETCHES OF `steps`, run from `from`, while compensation is wholly on: parted at every move along Z alone, the
/// first move, which it goes on along, and the last, which it goes off along, left out.
pub(crate) fn stretches(from: Point3, steps: &[Move]) -> Vec<Stretch> {
    let mut at = steps[0].to();
    assert!((at.z - from.z).abs() <= tol::SAME_POINT.mm, "compensation goes on along a level move");
    let mut out = vec![Stretch { level: at.z, curves: Vec::new() }];
    for step in &steps[1..steps.len() - 1] {
        let to = step.to();
        if to.flat().distance(at.flat()) <= tol::SAME_POINT.mm {
            out.push(Stretch { level: to.z, curves: Vec::new() });
        } else {
            assert!((to.z - at.z).abs() <= tol::SAME_POINT.mm, "a move of a span neither level nor along Z alone");
            let curve = seen_from_above(&Leg { start: Start::At(at), step }).expect("a fed move of a span");
            out.last_mut().expect("a stretch begun").curves.push(curve);
        }
        at = to;
    }
    out
}

/// The stretches of the centre `path` runs within `span`.
pub(crate) fn centre_stretches(path: &Toolpath, span: &CompSpan) -> Vec<Stretch> {
    stretches(path.moves()[span.first() - 1].to(), &path.moves()[span.first()..=span.last()])
}

/// The one chain of `curves`, end to end.
pub(crate) fn chain_of(curves: &[Curve]) -> Contour<usize> {
    let edges = curves.iter().enumerate().map(|piece| TaggedEdge { curve: piece.1.clone(), tag: piece.0 }).collect();
    Contour::new(edges).expect("the moves of a span run end to end")
}

/// THE CONTROL MODEL: where a controller runs the centre of a cutter told `line` on `side` - each move offset by the
/// radius to that side, met with its neighbours: trimmed where a concave joint crosses, joined by an arc where a
/// convex one opens. A controller looks one move ahead and one behind: it never trims the run against a far piece of
/// itself, as a lead out coming back over the place of the lead in does, so each move is offset with its two
/// neighbours and only its own pieces kept.
pub(crate) fn offset_by_controller(line: &[Curve], side: CompSide) -> Vec<Contour<usize>> {
    let side = match side {
        CompSide::Left => OffsetSide::Left,
        CompSide::Right => OffsetSide::Right,
    };
    let by = Offset { distance: Length::mm(radius()), side };
    let mut kept = Vec::new();
    for at in 0..line.len() {
        let first = at.saturating_sub(1);
        let window = &line[first..(at + 2).min(line.len())];
        let own = at - first;
        let offset = chain_of(window).offset_joined(by, LineJoints::Rounded).expect("the controller offsets a move");
        for edge in offset.iter().flat_map(Contour::edges).filter(|edge| edge.tag == own) {
            kept.push(Contour::new(vec![edge.clone()]).expect("a piece of the centre"));
        }
    }
    kept
}

/// The farthest any of nine places along each of `curves` stands from the nearest of `chains`, seen from above.
pub(crate) fn farthest(curves: &[Curve], chains: &[Contour<usize>]) -> f64 {
    let places = curves.iter().flat_map(|curve| (0..=8).map(move |k| curve.at(f64::from(k) / 8.0)));
    places.map(|at| gap(chains, Point3::at(at, 0.0))).fold(0.0, f64::max)
}

/// Whether `step` is a straight fed move.
pub(crate) fn straight(step: &Move) -> bool {
    matches!(step.motion(), Motion::Line { .. })
}

/// Whether the step told is a straight fed move.
pub(crate) fn straight_told(step: &ToldStep<'_>) -> bool {
    match step {
        ToldStep::Move(step) => straight(step),
        ToldStep::On(_) | ToldStep::Off => false,
    }
}

/// THE SPANS OF `path` HOLD THEIR LAW: in order and apart, each going on and off along a straight fed move of the
/// centre and holding no rapid; and what the program tells turns compensation on and off in turn, once a span, each
/// time along a straight fed move.
pub(crate) fn spans_hold(path: &Toolpath) {
    let moves = path.moves();
    let mut after = 0;
    for span in path.spans() {
        assert!(span.first() >= after && span.first() < span.last(), "the spans are in order and apart: {span:?}");
        assert!(straight(&moves[span.first()]), "on along a straight fed move: {:?}", moves[span.first()]);
        assert!(straight(&moves[span.last()]), "off along a straight fed move: {:?}", moves[span.last()]);
        let within = &moves[span.first()..=span.last()];
        assert!(within.iter().all(|step| step.kind() != MoveKind::Rapid), "a rapid compensated in {span:?}");
        after = span.last() + 1;
    }
    let told = path.told();
    let mut on = false;
    let mut turned_on = 0;
    for pair in told.windows(2) {
        let [step, next] = pair else { continue };
        match step {
            ToldStep::On(_) => {
                assert!(!on, "compensation goes on while it is on");
                assert!(straight_told(next), "on before {next:?}");
                on = true;
                turned_on += 1;
            }
            ToldStep::Off => {
                assert!(on, "compensation goes off while it is off");
                assert!(straight_told(next), "off before {next:?}");
                on = false;
            }
            ToldStep::Move(step) => assert!(!on || step.kind() != MoveKind::Rapid, "a rapid told compensated"),
        }
    }
    assert!(matches!(told.last(), Some(ToldStep::Move(_)) | None), "the program ends on a move");
    assert!(!on, "compensation is left on at the end");
    assert_eq!(turned_on, path.spans().len(), "compensation goes on once a span");
}

/// The program of `path` is its centre: every span told by its own moves, the moves told one by one as laid.
pub(crate) fn told_the_centre(path: &Toolpath) {
    assert!(path.spans().iter().all(|span| span.told().is_empty()), "a line told in place of the centre");
    let told: Vec<&Move> = path
        .told()
        .into_iter()
        .filter_map(|step| match step {
            ToldStep::Move(step) => Some(step),
            ToldStep::On(_) | ToldStep::Off => None,
        })
        .collect();
    let laid: Vec<&Move> = path.moves().iter().collect();
    assert_eq!(told, laid, "the moves told are not the centre");
}

/// THE CONTROLLER OF `path` LAYS ITS CENTRE: in every span the line told rises and goes down as often as the centre, to
/// the same levels, and between two such moves the line told, offset by the radius to the side told, runs where the
/// centre runs - each within an offset of the other; and the start-up ends square to the line, the radius off it.
pub(crate) fn the_controller_lays_the_centre(path: &Toolpath) {
    assert!(!path.spans().is_empty(), "no span told to the controller");
    let within = tol::OFFSET.mm;
    for span in path.spans() {
        assert!(!span.told().is_empty(), "the centre told in place of the line of the part: {span:?}");
        let told = stretches(path.moves()[span.first() - 1].to(), span.told());
        let centre = centre_stretches(path, span);
        assert_eq!(told.len(), centre.len(), "the line told rises otherwise than the centre in {span:?}");
        for (told, centre) in told.iter().zip(&centre) {
            let level = centre.level;
            assert!((told.level - level).abs() <= tol::SAME_POINT.mm, "told the level {} for {level}", told.level);
            let by_controller = offset_by_controller(&told.curves, span.side());
            let run: Vec<Curve> =
                by_controller.iter().flat_map(Contour::edges).map(|edge| edge.curve.clone()).collect();
            let off = farthest(&centre.curves, &by_controller);
            assert!(off <= within, "the centre laid at {level} stands {off} off the controller's in {span:?}");
            let off = farthest(&run, &[chain_of(&centre.curves)]);
            assert!(off <= within, "the controller's centre at {level} stands {off} off the one laid in {span:?}");
        }
        let started = span.told()[0].to().flat().distance(path.moves()[span.first()].to().flat());
        assert!((started - radius()).abs() <= within, "the start-up ends {started} off the line, not the radius");
    }
}

/// Where a span goes on and off, and on which side: a span with the line it tells left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpanAt {
    /// The place of the move it goes on along.
    pub(crate) first: usize,
    /// The place of the move it goes off along.
    pub(crate) last: usize,
    /// The side told.
    pub(crate) side: CompSide,
}

/// Where every span of `path` goes on and off, and on which side.
pub(crate) fn places(path: &Toolpath) -> Vec<SpanAt> {
    path.spans().iter().map(|span| SpanAt { first: span.first(), last: span.last(), side: span.side() }).collect()
}

/// The ways that tell the controller anything.
pub(crate) const TOLD: &[Compensation] = &[Compensation::InControl, Compensation::Wear, Compensation::InverseWear];

/// THE MOVES OF EVERY SPAN OF `path` GO FORWARD, those of the centre and those told in their place: no straight move
/// turns back on the one before it - a controller offsets a reversed move to the other side of it - and no two moves
/// along Z alone stand in a row - a controller looks one move ahead in the plane. `what` names the case.
pub(crate) fn spans_go_forward(path: &Toolpath, what: &str) {
    for span in path.spans() {
        let from = path.moves()[span.first() - 1].to();
        go_forward(from, &path.moves()[span.first()..=span.last()], &format!("{what}, the centre of {span:?}"));
        go_forward(from, span.told(), &format!("{what}, the line told of {span:?}"));
    }
}

/// The moves `steps`, run from `from`, go forward as [`spans_go_forward`] asks. `what` names the case.
fn go_forward(from: Point3, steps: &[Move], what: &str) {
    let mut at = from;
    let mut way_before: Option<Vec2> = None;
    let mut still_before = false;
    for step in steps {
        let to = step.to();
        let flat = Vec2 { x: to.x - at.x, y: to.y - at.y };
        let still = flat.length() <= tol::SAME_POINT.mm;
        assert!(!(still && still_before), "{what}: two moves along Z alone in a row, the second to {to:?}");
        if !still && straight(step) {
            let way = flat * (1.0 / flat.length());
            if let Some(before) = way_before {
                assert!(before.dot(way) > -0.9, "{what}: the motion turns back at {at:?}");
            }
            way_before = Some(way);
        } else if !still {
            way_before = None;
        }
        still_before = still;
        at = to;
    }
}
