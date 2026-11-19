//! THE REGIONS OF A DRAWING FOUND AGAIN AND AGAIN ARE THE REGIONS FOUND FROM NOTHING ([`KeptArrangement`]): a drawing
//! of separate squares, circles and arcs, a frame with islands in it from other groups, and a large circle far off,
//! edited step after step - a square moved, one added, one taken out, an island moved into another frame and out, the
//! large circle grown so the touch distance of the whole drawing changes, a square moved onto a neighbour so two groups
//! become one - each step laid out through one kept arrangement and from nothing, both ways of laying the pieces: the
//! two answers alike in every number, by their bits. A square moved among many cuts its own group alone.

use qymcad_curve2::arrange::{KeptArrangement, Pieces, TaggedCurve, regions_laid, tied};
use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_math::work::WorkKind;
use qymcad_math::{Angle, Point2, tol};

/// The four sides of the square of side `side` whose lower left corner is `at`, tagged from `tag`.
fn square(at: Point2, side: f64, tag: u32) -> Vec<TaggedCurve<u32>> {
    let corners = [
        at,
        Point2 { x: at.x + side, y: at.y },
        Point2 { x: at.x + side, y: at.y + side },
        Point2 { x: at.x, y: at.y + side },
    ];
    (0..4_u32)
        .map(|k| {
            let from = corners[usize::try_from(k).unwrap_or(0)];
            let to = corners[usize::try_from((k + 1) % 4).unwrap_or(0)];
            TaggedCurve { curve: Curve::Line(Segment2 { from, to }), tag: tag * 10 + k }
        })
        .collect()
}

/// A whole circle.
fn circle(centre: Point2, radius: f64, tag: u32) -> TaggedCurve<u32> {
    TaggedCurve {
        curve: Curve::Round(Arc2 { centre, radius, start: Angle::radians(0.0), sweep: Sweep::Whole }),
        tag: tag * 10,
    }
}

/// An arc of a quarter turn closed by its chord: a region of two curves.
fn bow(centre: Point2, tag: u32) -> Vec<TaggedCurve<u32>> {
    let radius = 4.0;
    let arc = Arc2 { centre, radius, start: Angle::radians(0.0), sweep: Sweep::Part(Angle::degrees(90.0)) };
    let from = Point2 { x: centre.x + radius, y: centre.y };
    let to = Point2 { x: centre.x, y: centre.y + radius };
    vec![
        TaggedCurve { curve: Curve::Round(arc), tag: tag * 10 },
        TaggedCurve { curve: Curve::Line(Segment2 { from: to, to: from }), tag: tag * 10 + 1 },
    ]
}

/// A kind of shape of the grid.
#[derive(Clone, Copy)]
enum Kind {
    Square,
    Circle,
    Bow,
}

/// The drawing of one step: the shapes in a grid, a frame round a corner of it, an island inside the frame, and a large
/// circle of `far` far off.
struct Drawing {
    shapes: Vec<Vec<TaggedCurve<u32>>>,
}

impl Drawing {
    fn new(far: f64) -> Drawing {
        let mut shapes = Vec::new();
        let kinds = [Kind::Square, Kind::Circle, Kind::Bow];
        for (k, kind) in (0..36_u32).zip(kinds.into_iter().cycle()) {
            let at = Point2 { x: 20.0 * f64::from(k % 6), y: 20.0 * f64::from(k / 6) };
            shapes.push(match kind {
                Kind::Square => square(at, 8.0, k),
                Kind::Circle => vec![circle(Point2 { x: at.x + 4.0, y: at.y + 4.0 }, 3.0, k)],
                Kind::Bow => bow(at, k),
            });
        }
        shapes.push(square(Point2 { x: -60.0, y: -60.0 }, 40.0, 100));
        shapes.push(square(Point2 { x: -50.0, y: -50.0 }, 6.0, 101));
        shapes.push(vec![circle(Point2 { x: 2_000.0, y: 2_000.0 }, far, 102)]);
        Drawing { shapes }
    }

    fn curves(&self) -> Vec<TaggedCurve<u32>> {
        self.shapes.iter().flatten().cloned().collect()
    }
}

/// `curves` in another order fixed for every step: every seventh, so the curves of a shape stand apart in the list and
/// the groups are interleaved.
fn spread(curves: &[TaggedCurve<u32>]) -> Vec<TaggedCurve<u32>> {
    let n = curves.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|k| (k * 7) % n.max(1));
    order.into_iter().filter_map(|k| curves.get(k).cloned()).collect()
}

/// What differs between the regions of `curves` through `kept` and from nothing, both ways of laying the pieces, the
/// curves in their order and spread ([`spread`]), each through a kept arrangement of its own.
fn differs(kept: &mut [KeptArrangement<u32>; 4], curves: &[TaggedCurve<u32>], step: &str) -> Vec<String> {
    let mut out = Vec::new();
    let spread = spread(curves);
    let asked = [
        (Pieces::Joined, curves),
        (Pieces::AtMeetings, curves),
        (Pieces::Joined, spread.as_slice()),
        (Pieces::AtMeetings, spread.as_slice()),
    ];
    for (memory, (pieces, curves)) in kept.iter_mut().zip(asked) {
        let through = format!("{:?}", memory.regions_laid(curves, tol::SKETCH_WELD, pieces));
        let afresh = format!("{:?}", regions_laid(curves, tol::SKETCH_WELD, pieces));
        if through != afresh {
            out.push(format!("{step}, {pieces:?}: the kept arrangement answered otherwise than one from nothing"));
        }
    }
    out
}

#[test]
fn the_regions_found_again_and_again_are_the_regions_found_from_nothing() {
    let mut kept = [
        KeptArrangement::default(),
        KeptArrangement::default(),
        KeptArrangement::default(),
        KeptArrangement::default(),
    ];
    let mut drawing = Drawing::new(50.0);
    let mut wrong = differs(&mut kept, &drawing.curves(), "the first");
    drawing.shapes[0] = square(Point2 { x: 1.0, y: 0.5 }, 8.0, 0);
    wrong.extend(differs(&mut kept, &drawing.curves(), "a square moved"));
    drawing.shapes.push(square(Point2 { x: 200.0, y: 0.0 }, 8.0, 200));
    wrong.extend(differs(&mut kept, &drawing.curves(), "a square added"));
    drawing.shapes.remove(3);
    wrong.extend(differs(&mut kept, &drawing.curves(), "a shape taken out"));
    let island = drawing.shapes.len() - 2;
    drawing.shapes[island] = square(Point2 { x: 41.0, y: 41.0 }, 6.0, 101);
    drawing.shapes.push(square(Point2 { x: 38.0, y: 38.0 }, 12.0, 300));
    wrong.extend(differs(&mut kept, &drawing.curves(), "an island moved into another frame"));
    drawing.shapes[island] = square(Point2 { x: -50.0, y: -50.0 }, 6.0, 101);
    wrong.extend(differs(&mut kept, &drawing.curves(), "the island moved back"));
    let far = drawing.shapes.len() - 2;
    drawing.shapes[far] = vec![circle(Point2 { x: 2_000.0, y: 2_000.0 }, 900.0, 102)];
    wrong.extend(differs(&mut kept, &drawing.curves(), "the large circle grown"));
    drawing.shapes[1] = vec![circle(Point2 { x: 6.0, y: 4.0 }, 3.0, 1)];
    wrong.extend(differs(&mut kept, &drawing.curves(), "a circle moved onto a square"));
    wrong.extend(differs(&mut kept, &drawing.curves(), "the same again"));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_square_moved_among_many_cuts_its_own_group_alone() {
    let mut kept = KeptArrangement::default();
    let mut drawing = Drawing::new(50.0);
    let _first = kept.regions_laid(&drawing.curves(), tol::SKETCH_WELD, Pieces::Joined);
    drawing.shapes[0] = square(Point2 { x: 1.0, y: 0.5 }, 8.0, 0);
    let curves = drawing.curves();
    let counted = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined));
    let cut = counted.work.of(WorkKind::CurveArranged);
    assert_eq!(cut, 4, "a square moved among {} curves cut {cut} curves", curves.len());
    let tried = counted.work.of(WorkKind::PairTried);
    // the boxes the four sides meet and the curves round them: 40 here, against 429 a pass over every box tries
    assert!(tried <= 64, "a square moved among {} curves tried {tried} pairs of boxes", curves.len());
}

/// The curves of a drawing before a step and after it.
#[derive(Clone, Copy)]
struct Steps<'s> {
    was: &'s [TaggedCurve<u32>],
    now: &'s [TaggedCurve<u32>],
}

/// Whether a step may answer that every group was joined again: only where a curve the arrangement leaves out stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// The places of the groups that changed are answered.
    Given,
    /// No answer, a curve of no finite number among them.
    Withheld,
}

/// What is wrong with the places `changed` answers for the step `steps`: an answer missing where one is due, or a place
/// [`tied`] gives for the curves that moved, before and after, left out of it.
fn holds_tied(changed: Option<Vec<usize>>, steps: Steps<'_>, due: Answer) -> Option<String> {
    let Steps { was, now } = steps;
    let Some(changed) = changed else {
        return (due == Answer::Given).then(|| "no answer, where one was due".to_owned());
    };
    let moved: Vec<usize> =
        now.iter().zip(was).enumerate().filter(|(_, (a, b))| a.curve != b.curve).map(|(k, _)| k).collect();
    let before = tied(was, &moved, tol::SKETCH_WELD);
    let needed = tied(now, &before, tol::SKETCH_WELD);
    let missing: Vec<usize> = needed.iter().copied().filter(|k| !changed.contains(k)).collect();
    (!missing.is_empty()).then(|| format!("the places {missing:?} tied to what moved are left out of {changed:?}"))
}

#[test]
fn the_groups_changed_hold_every_curve_tied_to_what_moved() {
    let mut kept = KeptArrangement::default();
    let mut drawing = Drawing::new(50.0);
    let mut wrong = Vec::new();
    let mut was = drawing.curves();
    let _first = kept.changed_groups(&was, tol::SKETCH_WELD);
    let mut step = |drawing: &Drawing, name: &str, due: Answer| {
        let now = drawing.curves();
        let _before = kept.changed_groups(&was, tol::SKETCH_WELD);
        let changed = kept.changed_groups(&now, tol::SKETCH_WELD);
        if let Some(fault) = holds_tied(changed, Steps { was: &was, now: &now }, due) {
            wrong.push(format!("{name}: {fault}"));
        }
        was = now;
    };
    // a square laid over its neighbour, then taken off it: the neighbour it leaves is tied to it before
    drawing.shapes[0] = square(Point2 { x: 6.0, y: 0.0 }, 8.0, 0);
    step(&drawing, "a square laid over a neighbour", Answer::Given);
    drawing.shapes[0] = square(Point2 { x: 0.0, y: 0.0 }, 8.0, 0);
    step(&drawing, "the square taken off it", Answer::Given);
    // a curve of no finite number in one drawing, then back where it stood two drawings before
    drawing.shapes[0] = square(Point2 { x: 6.0, y: 0.0 }, 8.0, 0);
    step(&drawing, "the square laid over again", Answer::Given);
    drawing.shapes[2] = square(Point2 { x: f64::NAN, y: 0.0 }, 8.0, 2);
    step(&drawing, "a square of no finite number", Answer::Withheld);
    drawing.shapes[2] = bow(Point2 { x: 40.0, y: 0.0 }, 2);
    drawing.shapes[0] = square(Point2 { x: 0.0, y: 0.0 }, 8.0, 0);
    step(&drawing, "the square taken off once more", Answer::Withheld);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
