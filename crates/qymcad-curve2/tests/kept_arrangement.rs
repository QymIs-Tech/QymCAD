//! THE REGIONS OF A DRAWING FOUND AGAIN AND AGAIN ARE THE REGIONS FOUND FROM NOTHING ([`KeptArrangement`]): a drawing
//! of separate squares, circles and arcs, a frame with islands in it from other groups, and a large circle far off,
//! edited step after step - a square moved, one added, one taken out, an island moved into another frame and out, the
//! large circle grown so the touch distance of the whole drawing changes, a square moved onto a neighbour so two groups
//! become one - each step laid out through one kept arrangement and from nothing, both ways of laying the pieces: the
//! two answers alike in every number, by their bits. A square moved among many cuts its own group alone.

use qymcad_curve2::arrange::{KeptArrangement, Pieces, TaggedCurve, regions_laid, tied};
use qymcad_curve2::{Arc2, BSpline, CubicBezier, Curve, Segment2, Sweep};
use qymcad_math::work::WorkKind;
use qymcad_math::{Angle, Point2, tol};
use qymcad_threads::{ThreadCount, ThreadPool};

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

/// The lobes of a flower: how many, and the thousand their tags are of.
#[derive(Clone, Copy)]
struct Lobes {
    n: u32,
    tag: u32,
}

/// A closed outline of `lobes.n` splines following on end to end round `centre`, each a lobe of it.
fn flower(centre: Point2, lobes: Lobes) -> Vec<TaggedCurve<u32>> {
    let Lobes { n, tag } = lobes;
    let at = |turn: f64, radius: f64| centre + qymcad_math::Vec2::at_heading(Angle::degrees(360.0 * turn)) * radius;
    (0..n)
        .map(|k| {
            let share = |part: f64| (f64::from(k) + part) / f64::from(n);
            let piece = CubicBezier {
                start: at(share(0.0), 10.0),
                start_pull: at(share(0.2), 13.0),
                end_pull: at(share(0.8), 13.0),
                end: if k + 1 == n { at(0.0, 10.0) } else { at(share(1.0), 10.0) },
            };
            TaggedCurve { curve: Curve::Spline(BSpline::bezier(piece)), tag: tag * 1000 + k }
        })
        .collect()
}

/// THE THREADS CHANGE NOTHING OF WHAT IS FOUND: a drawing of many small groups and one group of 400 splines following
/// on, laid out on one thread and on eight, whole and after a flower of it moved, alike in every number.
#[test]
fn the_regions_found_on_many_threads_are_the_regions_found_on_one() {
    let pool = ThreadPool::start(ThreadCount::new(8)).expect("a pool");
    for pieces in [Pieces::Joined, Pieces::AtMeetings] {
        let mut alone = KeptArrangement::default();
        let mut spread = KeptArrangement::default();
        spread.spread_on(&pool.budget());
        for moved in [0.0, 3.0] {
            let mut curves = Drawing::new(50.0).curves();
            curves.extend(flower(Point2 { x: 300.0 + moved, y: 0.0 }, Lobes { n: 400, tag: 9 }));
            curves.extend(flower(Point2 { x: 400.0, y: 0.0 }, Lobes { n: 30, tag: 10 }));
            let one = alone.regions_laid(&curves, tol::SKETCH_WELD, pieces);
            let many = spread.regions_laid(&curves, tol::SKETCH_WELD, pieces);
            assert!(one.list.len() > 38, "the flowers bound regions beside the shapes: {}", one.list.len());
            assert_eq!(format!("{one:?}"), format!("{many:?}"), "{pieces:?}, moved by {moved}");
        }
    }
    let _closed = pool.close(std::time::Duration::from_secs(20));
}

/// The regions of `found`: the tags of the walls of each and its area and the middle of the box of its outer loop.
fn told(found: &qymcad_curve2::arrange::Regions<u32>) -> Vec<String> {
    let tags = |wall: &qymcad_curve2::Contour<u32>| wall.edges().iter().map(|e| e.tag).collect::<Vec<_>>();
    found
        .list
        .iter()
        .map(|r| {
            let qymcad_math::Box2::Spanned(span) = r.outer.bounds() else { return "empty".to_owned() };
            let middle = span.min.lerp(span.max, 0.5);
            let holes: Vec<_> = r.holes.iter().map(tags).collect();
            format!("{:?} {holes:?} {:.6} at {:.6} {:.6}", tags(&r.outer), r.area(), middle.x + 0.0, middle.y + 0.0)
        })
        .collect()
}

/// A GROUP GONE WHOLE IS CARRIED AND NOT CUT, and stands where a cut finds it: the drawing and a flower of splines led
/// step after step - everything, the flower alone, the flower into the frame and out of it - cuts nothing new where it
/// only went, and bounds the regions a layout from nothing bounds; a curve of the flower bent is cut again. What was
/// carried answers no exact asking: laid out exactly after it the drawing is, bit for bit, the one from nothing.
#[test]
fn a_group_gone_whole_is_carried_to_where_a_cut_finds_it() {
    /// What a step takes with it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Led {
        All,
        Flower,
    }
    let map = |by: qymcad_math::Vec2| qymcad_curve2::Map2::shift(by);
    let mut curves = Drawing::new(50.0).curves();
    let flower_from = curves.len();
    curves.extend(flower(Point2 { x: 400.0, y: 0.0 }, Lobes { n: 40, tag: 9 }));
    let mut kept = KeptArrangement::default();
    let _first = kept.regions_followed(&curves, tol::SKETCH_WELD, Pieces::Joined);
    assert!(!kept.carried(), "the first pass cuts everything");
    let steps = [
        (Led::All, qymcad_math::Vec2 { x: 0.37, y: -1.21 }),
        (Led::All, qymcad_math::Vec2 { x: 1234.5, y: 77.7 }),
        (Led::Flower, qymcad_math::Vec2 { x: 3.0, y: 2.0 }),
        (Led::Flower, qymcad_math::Vec2 { x: 0.0, y: 95.0 }),
        (Led::All, qymcad_math::Vec2 { x: -1234.5, y: -77.7 }),
    ];
    for (led, by) in steps {
        for (k, curve) in curves.iter_mut().enumerate() {
            if led == Led::All || k >= flower_from {
                curve.curve = curve.curve.mapped(map(by));
            }
        }
        let done = qymcad_math::work::counted(|| kept.regions_followed(&curves, tol::SKETCH_WELD, Pieces::Joined));
        let fresh = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
        assert!(kept.carried(), "{led:?} by {by:?} is carried");
        assert_eq!(done.work.of(WorkKind::CurveArranged), 0, "{led:?} by {by:?} cut nothing");
        assert_eq!(told(&done.answer), told(&fresh), "{led:?} by {by:?}");
    }
    // an exact asking takes nothing carried
    let exact = kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    let fresh = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    assert_eq!(format!("{exact:?}"), format!("{fresh:?}"), "an exact asking is cut");
    // the flower grown is no flower gone
    let grown = curves[flower_from..]
        .iter()
        .filter_map(|c| Some(TaggedCurve { curve: c.curve.scaled(Point2 { x: 403.0, y: 97.0 }, 1.001)?, tag: c.tag }));
    let grown: Vec<TaggedCurve<u32>> = curves[..flower_from].iter().cloned().chain(grown).collect();
    let after = kept.regions_followed(&grown, tol::SKETCH_WELD, Pieces::Joined);
    assert!(!kept.carried(), "a flower grown is cut");
    assert_eq!(told(&after), told(&regions_laid(&grown, tol::SKETCH_WELD, Pieces::Joined)), "grown");
}
