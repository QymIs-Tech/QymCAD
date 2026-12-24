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

#[path = "kept_arrangement/parts.rs"]
mod parts;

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
fn a_square_moved_among_many_cuts_nothing_and_one_resized_cuts_its_own_group_alone() {
    let mut kept = KeptArrangement::default();
    let mut drawing = Drawing::new(50.0);
    let _first = kept.regions_laid(&drawing.curves(), tol::SKETCH_WELD, Pieces::Joined);
    for (what, side, wanted) in [("moved", 8.0, 0), ("resized", 9.0, 4)] {
        drawing.shapes[0] = square(Point2 { x: 1.0, y: 0.5 }, side, 0);
        let curves = drawing.curves();
        let counted = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined));
        let cut = counted.work.of(WorkKind::CurveArranged);
        assert_eq!(cut, wanted, "a square {what} among {} curves cut {cut} curves", curves.len());
        let tried = counted.work.of(WorkKind::PairTried);
        // the boxes the four sides meet and the curves round them: 40 here, against 429 a pass over every box tries
        assert!(tried <= 64, "a square {what} among {} curves tried {tried} pairs of boxes", curves.len());
    }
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
        if led == Led::All {
            assert_eq!(done.work.of(WorkKind::PairTried), 0, "{by:?}: gone whole, no group is looked for");
        }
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

/// How the drawing of [`a_drawing_gone_as_one_is_what_cutting_it_finds_and_is_not_cut`] goes in one step.
#[derive(Clone, Copy, Debug)]
enum Step {
    Shifted(qymcad_math::Vec2),
    Turned(f64),
    Scaled(f64),
}

impl Step {
    /// `curves` gone by the step, about a point off all of them.
    fn led(self, curves: &[TaggedCurve<u32>]) -> Vec<TaggedCurve<u32>> {
        let about = Point2 { x: -7.0, y: 31.0 };
        let gone = |curve: &Curve| match self {
            Step::Shifted(by) => Some(curve.mapped(qymcad_curve2::Map2::shift(by))),
            // a whole circle of a sketch has no seam that turns: it stands on its centre alone
            Step::Turned(degrees) => {
                let map = qymcad_curve2::Map2::turn(about, Angle::degrees(degrees));
                Some(match curve {
                    Curve::Round(arc) if arc.sweep == Sweep::Whole => {
                        Curve::Round(Arc2 { centre: map.point(arc.centre), ..*arc })
                    }
                    Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => curve.mapped(map),
                })
            }
            Step::Scaled(factor) => curve.scaled(about, factor),
        };
        curves.iter().filter_map(|c| Some(TaggedCurve { curve: gone(&c.curve)?, tag: c.tag })).collect()
    }
}

/// The most curves a turn of that drawing cuts beside those crossing each other: the boxes of two of its shapes meet
/// where the shapes are turned and do not where they stand level, and shapes of one group told apart before are cut.
const BOXES_MET: u64 = 8;

/// A DRAWING GONE AS ONE IS WHAT CUTTING IT FINDS, BIT FOR BIT, AND IS NOT CUT: squares, circles, bows, a frame round
/// an island and a flower of splines, shifted and turned step after step; two shapes crossing each other among them are
/// cut again at every step and no other curve is, and a drawing scaled is cut whole. The same told by other tags.
#[test]
fn a_drawing_gone_as_one_is_what_cutting_it_finds_and_is_not_cut() {
    let steps = [
        Step::Shifted(qymcad_math::Vec2 { x: 0.37, y: -1.21 }),
        Step::Turned(17.3),
        Step::Turned(180.0),
        Step::Shifted(qymcad_math::Vec2 { x: 1234.5, y: 77.7 }),
        Step::Turned(-90.0),
        Step::Scaled(25.4),
        Step::Turned(200.0),
    ];
    let mut apart = Drawing::new(50.0).curves();
    apart.extend(flower(Point2 { x: 400.0, y: 0.0 }, Lobes { n: 40, tag: 900 }));
    let mut crossing = apart.clone();
    crossing.extend(square(Point2 { x: 700.0, y: 0.0 }, 20.0, 800));
    crossing.push(circle(Point2 { x: 700.0, y: 0.0 }, 5.0, 801));
    for (what, mut curves, cut_again) in [("apart", apart, 0), ("two crossing", crossing, 5)] {
        let mut kept = KeptArrangement::default();
        let _first = kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
        for step in steps {
            curves = step.led(&curves);
            let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined));
            let fresh = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
            assert_eq!(format!("{:?}", done.answer), format!("{fresh:?}"), "{what}, {step:?}");
            let cut = done.work.of(WorkKind::CurveArranged);
            let most = match step {
                Step::Scaled(_) => u64::try_from(curves.len()).unwrap_or(u64::MAX),
                Step::Shifted(_) => cut_again,
                Step::Turned(_) => cut_again + BOXES_MET,
            };
            assert!((cut_again..=most).contains(&cut), "{what}, {step:?}: {cut} curves cut, {most} at most");
        }
        let mut named = kept.tagged(&|tag| tag + 100_000);
        let renamed: Vec<TaggedCurve<u32>> =
            curves.iter().map(|c| TaggedCurve { curve: c.curve.clone(), tag: c.tag + 100_000 }).collect();
        let done = qymcad_math::work::counted(|| named.regions_laid(&renamed, tol::SKETCH_WELD, Pieces::Joined));
        let fresh = regions_laid(&renamed, tol::SKETCH_WELD, Pieces::Joined);
        assert_eq!(format!("{:?}", done.answer), format!("{fresh:?}"), "{what}, told by other tags");
        assert_eq!(done.work.of(WorkKind::CurveArranged), 0, "{what}, told by other tags: nothing is cut");
    }
}

/// WHAT ENDS A LOOP CLOSES WITH IS A LENGTH, NOT A SHARE OF THE DRAWING: a square whose last corner is 0.0008 mm open
/// bounds a region, and the same square at twice the size bounds none.
#[test]
fn a_square_open_by_less_than_the_weld_is_no_region_at_twice_the_size() {
    let mut curves = square(Point2 { x: 0.0, y: 0.0 }, 10.0, 1);
    if let Some(TaggedCurve { curve: Curve::Line(last), .. }) = curves.last_mut() {
        last.to.y += 0.0008;
    }
    let mut kept = KeptArrangement::default();
    let closed = kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
    let twice = Step::Scaled(2.0).led(&curves);
    let open = kept.regions_laid(&twice, tol::SKETCH_WELD, Pieces::Joined);
    assert_eq!((closed.list.len(), open.list.len()), (1, 0));
}

/// THE FIRST FRAME OF A DRAG CUTS NOTHING EITHER: a memory that never laid the drawing out, told the regions it began
/// from, carries them; a drawing with one square of it left behind is laid out, and an exact asking forgets them.
#[test]
fn a_drawing_begun_from_its_regions_is_carried_from_the_first_step() {
    let began = Drawing::new(50.0).curves();
    let regions = regions_laid(&began, tol::SKETCH_WELD, Pieces::Joined);
    let by = qymcad_math::Vec2 { x: -3.3, y: 12.75 };
    let gone = |from: usize| -> Vec<TaggedCurve<u32>> {
        let (stay, go) = began.split_at(from);
        let shift = qymcad_curve2::Map2::shift(by);
        let led = go.iter().map(|c| TaggedCurve { curve: c.curve.mapped(shift), tag: c.tag });
        stay.iter().cloned().chain(led).collect()
    };
    let mut kept = KeptArrangement::default();
    assert!(!kept.follows(), "a new memory follows nothing");
    kept.follow_from(&began, &regions, tol::SKETCH_WELD, Pieces::Joined);
    let whole = gone(0);
    let done = qymcad_math::work::counted(|| kept.regions_followed(&whole, tol::SKETCH_WELD, Pieces::Joined));
    assert!(kept.carried(), "the whole drawing gone is carried");
    assert_eq!(done.work.of(WorkKind::CurveArranged), 0, "the first step cut curves");
    assert_eq!(told(&done.answer), told(&regions_laid(&whole, tol::SKETCH_WELD, Pieces::Joined)), "the first step");
    let parted = gone(4);
    let after = kept.regions_followed(&parted, tol::SKETCH_WELD, Pieces::Joined);
    assert_eq!(told(&after), told(&regions_laid(&parted, tol::SKETCH_WELD, Pieces::Joined)), "a square left behind");
    let _exact = kept.regions_laid(&parted, tol::SKETCH_WELD, Pieces::Joined);
    assert!(!kept.follows(), "an exact asking is followed by nothing");
}

/// A CURVE LEFT OUT FOR STANDING PAST THE RANGE IS LEFT OUT WHERE IT STANDS NOW: a drawing led whole past the range and
/// back is told every step as a layout from nothing tells it.
#[test]
fn a_drawing_led_past_the_range_and_back_is_told_as_it_stands() {
    let mut curves = square(Point2 { x: 0.0, y: 0.0 }, 10.0, 1);
    curves.extend(square(Point2 { x: 50.0, y: 0.0 }, 10.0, 2));
    let far = tol::MAX_COORD.mm;
    let mut kept = KeptArrangement::default();
    let _first = kept.regions_followed(&curves, tol::SKETCH_WELD, Pieces::Joined);
    for (step, whole) in [(far - 30.0, 1), (100.0, 0), (-100.0, 1), (30.0 - far, 2)] {
        for curve in &mut curves {
            curve.curve = curve.curve.mapped(qymcad_curve2::Map2::shift(qymcad_math::Vec2 { x: step, y: 0.0 }));
        }
        let followed = kept.regions_followed(&curves, tol::SKETCH_WELD, Pieces::Joined);
        let fresh = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
        assert_eq!(fresh.list.len(), whole, "GUARD: led by {step}, {whole} squares stand in the range");
        assert_eq!(told(&followed), told(&fresh), "led by {step}");
        assert_eq!(followed.left, fresh.left, "led by {step}");
    }
}

/// A SPLINE MET ONLY AT ITS ENDS IS MEASURED ONCE by its arrangement, and once more where a meeting falls a hair off
/// its end: the piece cut from it, run either way, remembers the length it was measured at; and it is laid once for all
/// its meetings. Reported behaviour: a drawing of 3 236 splines measured each of them eight times
/// over.
#[test]
fn a_spline_met_only_at_its_ends_is_not_measured_for_every_piece_of_it() {
    for (n, splines) in [(24_u32, 24_u64), (96, 96)] {
        let drawing = flower(Point2::ORIGIN, Lobes { n, tag: 1 });
        for pieces in [Pieces::Joined, Pieces::AtMeetings] {
            // what a curve remembers goes with its copies, so each asking has curves of its own
            let fresh: Vec<_> = drawing
                .iter()
                .map(|c| TaggedCurve { curve: c.curve.mapped(qymcad_curve2::Map2::IDENTITY), tag: c.tag })
                .collect();
            let laid = qymcad_math::work::counted(|| regions_laid(&fresh, tol::SKETCH_WELD, pieces));
            assert_eq!(laid.answer.list.len(), 1, "GUARD: the flower bounds one region");
            let measured = laid.work.of(WorkKind::LengthMeasured);
            assert!(measured <= 2 * splines, "{n} splines, {pieces:?}: {measured} lengths measured");
            let points = laid.work.of(WorkKind::CurveLaid);
            assert!(points <= splines, "{n} splines, {pieces:?}: laid {points} times for their meetings");
        }
    }
}

/// THE CURVES THAT STAND ARE NEITHER MET NOR MEASURED AGAIN: a line led over a flower of splines, step after step, cuts
/// the group of them all, and only what the line meets is worked out - whatever the count of the splines; the regions
/// are, bit for bit, those found from nothing. Reported behaviour: the end of one line dragged over an imported
/// drawing had every spline of its group met with its neighbours, cut and measured on every frame.
#[test]
fn a_line_led_over_a_group_of_splines_works_out_what_it_meets_alone() {
    /// The most splines the line meets, both of its ends' sides together.
    const MET: u64 = 6;
    for (n, all) in [(40_u32, 41_u64), (160, 161)] {
        for pieces in [Pieces::Joined, Pieces::AtMeetings] {
            let mut curves = flower(Point2::ORIGIN, Lobes { n, tag: 1 });
            let line = curves.len();
            let laid_to =
                |y: f64| Curve::Line(Segment2 { from: Point2 { x: -20.0, y: -1.3 }, to: Point2 { x: 20.0, y } });
            curves.push(TaggedCurve { curve: laid_to(0.7), tag: 9 });
            let mut kept = KeptArrangement::default();
            let first = kept.regions_laid(&curves, tol::SKETCH_WELD, pieces);
            assert!(first.list.len() >= 2, "GUARD: the line parts the flower");
            for step in 1..=5_u32 {
                curves[line].curve = laid_to(f64::from(step).mul_add(0.31, 0.7));
                let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, pieces));
                assert_eq!(done.work.of(WorkKind::CurveArranged), all, "GUARD: the group is cut whole at step {step}");
                for (kind, most) in [
                    (WorkKind::LengthMeasured, 6 * MET),
                    (WorkKind::AreaMeasured, 6 * MET),
                    (WorkKind::CurveLaid, 6 * MET),
                    (WorkKind::StartSettled, 40 * MET),
                ] {
                    let did = done.work.of(kind);
                    assert!(did <= most, "{n} splines, {pieces:?}, step {step}: {kind:?} {did} times, over {most}");
                }
                // curves of their own, so that nothing remembered is taken for what is found
                let fresh: Vec<_> = curves
                    .iter()
                    .map(|c| TaggedCurve { curve: c.curve.mapped(qymcad_curve2::Map2::IDENTITY), tag: c.tag })
                    .collect();
                let new = regions_laid(&fresh, tol::SKETCH_WELD, pieces);
                assert_eq!(format!("{:?}", done.answer), format!("{new:?}"), "{n} splines, {pieces:?}, step {step}");
            }
        }
    }
}

/// THE LONGEST CURVE STRETCHED LAYS THE GROUPS OF THE OTHERS AGAIN AT A FEW LENGTHS ALONE: a spline drawn out to twice
/// its length in 24 steps past every other curve of the drawing, whose touch distance it gives, tries the pairs round
/// itself on every step but one, and what is found is what a layout from nothing finds. Reported behaviour: one node of
/// a drawing of 3 236 splines dragged took 0.2 s a frame.
#[test]
fn the_longest_curve_stretched_lays_the_others_again_at_few_of_its_lengths() {
    let mut kept = KeptArrangement::default();
    let shapes = Drawing::new(1.0).curves();
    let (mut every, mut anew) = (0, 0);
    for k in 0..=24_u32 {
        let reach = 30.0 + 1.25 * f64::from(k);
        let start = Point2 { x: 300.0, y: 0.0 };
        let on = |x: f64, y: f64| Point2 { x: start.x + x * reach, y: start.y + y };
        let long = CubicBezier { start, start_pull: on(0.3, 2.0), end_pull: on(0.7, -2.0), end: on(1.0, 0.0) };
        let mut curves = shapes.clone();
        curves.push(TaggedCurve { curve: Curve::Spline(BSpline::bezier(long)), tag: 9000 });
        let done = qymcad_math::work::counted(|| kept.regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined));
        let fresh = regions_laid(&curves, tol::SKETCH_WELD, Pieces::Joined);
        assert_eq!(format!("{:?}", done.answer), format!("{fresh:?}"), "{reach} mm long");
        let tried = done.work.of(WorkKind::PairTried);
        if k == 0 {
            every = tried;
        } else if 2 * tried > every {
            anew += 1;
        }
    }
    assert!(anew <= 1, "the groups were laid again at {anew} of 24 lengths");
}
