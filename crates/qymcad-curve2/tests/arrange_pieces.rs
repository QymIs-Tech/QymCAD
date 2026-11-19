//! `arrange::regions_laid` with its pieces kept at every meeting (`Pieces::AtMeetings`) against the joined ones
//! (`Pieces::Joined`), and `arrange::walked`: every walk round a face, as walked, and the region each made.

use qymcad_curve2::arrange::{Pieces, TaggedCurve, Walked, regions, regions_laid, walked};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Point2, Span2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, tagged};

/// The sides of the rectangle `span`, bottom first, counter-clockwise.
fn rectangle(span: Span2) -> Vec<Curve> {
    let (low, high) = (span.min, span.max);
    let corners = [low, p!(high.x, low.y), high, p!(low.x, high.y)];
    (0..4).map(|k| line!(corners[k] => corners[(k + 1) % 4])).collect()
}

/// The tags of the edges of every region, sorted, the regions in the order found.
fn edge_tags(curves: &[TaggedCurve<usize>], pieces: Pieces) -> Vec<Vec<usize>> {
    regions_laid(curves, tol::WELD, pieces)
        .list
        .iter()
        .map(|r| {
            let mut tags: Vec<usize> = r.outer.edges().iter().map(|e| e.tag).collect();
            tags.sort_unstable();
            tags
        })
        .collect()
}

#[test]
fn at_meetings_a_side_keeps_a_piece_on_each_side_of_a_line_that_meets_it() {
    // a square 2 x 2 and a line from the middle of its bottom up into it: the bottom side is two edges at meetings, one
    // joined
    let curves = tagged(
        [rectangle(Span2 { min: p!(-1.0, -1.0), max: p!(1.0, 1.0) }), vec![line!(p!(0.0, -1.0) => p!(0.0, 0.0))]]
            .concat(),
    );
    assert_eq!(edge_tags(&curves, Pieces::AtMeetings), vec![vec![0, 0, 1, 2, 3]]);
    assert_eq!(edge_tags(&curves, Pieces::Joined), vec![vec![0, 1, 2, 3]]);
}

#[test]
fn at_meetings_a_circle_met_at_two_places_keeps_its_two_arcs() {
    // two lines from outside ending on a circle of radius 1, at its left and its right: the disc is the two arcs
    let curves = tagged(vec![
        circle(Point2::ORIGIN, 1.0),
        line!(p!(-3.0, 0.0) => p!(-1.0, 0.0)),
        line!(p!(1.0, 0.0) => p!(3.0, 0.0)),
    ]);
    assert_eq!(edge_tags(&curves, Pieces::AtMeetings), vec![vec![0, 0]]);
    assert_eq!(edge_tags(&curves, Pieces::Joined), vec![vec![0]]);
}

#[test]
fn at_meetings_a_circle_touched_at_one_place_is_a_region_by_itself_and_comes_first() {
    // a rectangle from (-2, -1) to (2, 3) and a circle of radius 1 about the origin touching its bottom from inside: the
    // circle is a region alone, the rectangle another with its bottom cut where the circle touches it; joined, the
    // rectangle runs round the circle and leaves the disc out
    let curves = tagged(
        [rectangle(Span2 { min: p!(-2.0, -1.0), max: p!(2.0, 3.0) }), vec![circle(Point2::ORIGIN, 1.0)]].concat(),
    );
    let found = regions_laid(&curves, tol::WELD, Pieces::AtMeetings);
    assert!(found.left.is_empty() && found.refused.is_empty(), "{:?} {:?}", found.left, found.refused);
    let areas: Vec<f64> = found.list.iter().map(|r| r.outer.signed_area()).collect();
    assert_eq!(areas.len(), 2, "{areas:?}");
    assert!((areas[0] - core::f64::consts::PI).abs() < 1e-9, "the circle first, whole: {areas:?}");
    assert!(found.list[0].outer.as_circle().is_some());
    assert!((areas[1] - 16.0).abs() < 1e-9, "the rectangle whole: {areas:?}");
    assert_eq!(edge_tags(&curves, Pieces::AtMeetings), vec![vec![4], vec![0, 0, 1, 2, 3]]);
    let joined = regions_laid(&curves, tol::WELD, Pieces::Joined);
    let mut areas: Vec<f64> = joined.list.iter().map(|r| r.outer.signed_area()).collect();
    areas.sort_by(f64::total_cmp);
    assert!(
        (areas[1] - (16.0 - core::f64::consts::PI)).abs() < 1e-9,
        "joined, the rectangle leaves the disc out: {areas:?}"
    );
}

#[test]
fn walked_gives_every_walk_as_walked_and_the_region_it_made() {
    // the square with the line hanging in: the walk inside goes out along the line and back and made the region, the
    // walk outside made none
    let curves = tagged(
        [rectangle(Span2 { min: p!(-1.0, -1.0), max: p!(1.0, 1.0) }), vec![line!(p!(0.0, -1.0) => p!(0.0, 0.0))]]
            .concat(),
    );
    let Walked { regions, walks } = walked(&curves, tol::WELD, Pieces::AtMeetings);
    assert_eq!(regions.list.len(), 1);
    assert_eq!(walks.len(), 2, "{walks:#?}");
    let inner = walks.iter().find(|w| w.region == Some(0)).expect("the walk of the region");
    assert_eq!(inner.steps.iter().filter(|s| s.tag == 4).count(), 2, "the hanging line walked out and back: {inner:?}");
    assert_eq!(inner.steps.len(), 7);
    let outside = walks.iter().find(|w| w.region.is_none()).expect("the walk outside");
    assert!(outside.steps.iter().all(|s| s.tag != 4 && s.ends.is_some()));
    for w in &walks {
        let qymcad_math::Box2::Spanned(span) = w.bounds else { panic!("a walk with no box: {w:?}") };
        assert!((span.min.x + 1.0).abs() < 1e-9 && (span.max.y - 1.0).abs() < 1e-9, "{span:?}");
    }
    // a circle left alone is a walk of its own, its one step whole
    let lone = tagged(vec![circle(p!(5.0, 5.0), 1.0)]);
    let Walked { regions, walks } = walked(&lone, tol::WELD, Pieces::AtMeetings);
    assert_eq!(regions.list.len(), 1);
    assert_eq!(walks.len(), 1);
    assert_eq!(walks[0].region, Some(0));
    assert!(walks[0].steps.len() == 1 && walks[0].steps[0].ends.is_none(), "{:?}", walks[0]);
}

#[test]
fn at_meetings_a_touch_just_below_the_seam_of_a_circle_starts_its_last_piece() {
    // a circle of radius 5 about (44, 62) and an upright segment along x = 49 - 1.8e-13 from y = -9.3e-8 up to 67 (the
    // numbers of `samples/vacuumCleaner.qcad`): the segment touches the circle where its own point stands 7e-15 below
    // the +X axis of the circle, so the touch is the last place of the circle, as the sketch read it; a segment
    // ending on the circle at its top makes the disc two pieces, and the disc is walked from the top first
    let centre = p!(44.0, 62.0);
    let curves = tagged(vec![
        circle(centre, 5.0),
        line!(p!(48.999_999_999_999_82, -9.328_356_592_502_655e-8) => p!(48.999_999_999_999_82, 67.000_000_093_283_6)),
        line!(p!(44.0, 67.0) => p!(44.0, 70.0)),
    ]);
    let found = regions_laid(&curves, tol::WELD, Pieces::AtMeetings);
    let disc = found.list.iter().find(|r| r.outer.edges().iter().all(|e| e.tag == 0)).expect("the disc");
    let start = disc.outer.edges()[0].curve.ends().expect("an arc has ends").start;
    assert!(start.distance(p!(44.0, 67.0)) < 1e-9, "the disc starts at the top: {start:?}");
}

/// The tags of the edges round every region in the order walked, the regions in the order found.
fn rounds(curves: &[TaggedCurve<usize>]) -> Vec<Vec<usize>> {
    regions_laid(curves, tol::WELD, Pieces::AtMeetings)
        .list
        .iter()
        .map(|region| region.outer.edges().iter().map(|e| e.tag).collect())
        .collect()
}

/// A WALK BEGUN INSIDE A PIECE OF A SPLINE IS READ FROM THE EDGE AFTER IT, as the sketch read it: the sketch laid a
/// spline as the segments of its points and began the walk at the first of them, which stands inside the walk when the
/// walk runs the spline against its way. A spline from (0, 0) over (5, 3) to (10, 0) closed below by two lines: the
/// region runs the spline back, and the sketch read it from the line after it - the lines, then the spline.
#[test]
fn at_meetings_a_walk_running_a_spline_back_is_read_from_the_edge_after_it() {
    let nodes = vec![p!(0.0, 0.0), p!(5.0, 3.0), p!(10.0, 0.0)];
    let spline = qymcad_curve2::BSpline::through(&qymcad_curve2::SplineThrough {
        nodes,
        handles: Vec::new(),
        closure: qymcad_curve2::Closure::Open,
    })
    .expect("a spline");
    let curves = tagged(vec![
        Curve::Spline(spline),
        line!(p!(5.0, -5.0) => p!(10.0, 0.0)),
        line!(p!(0.0, 0.0) => p!(5.0, -5.0)),
    ]);
    assert_eq!(rounds(&curves), vec![vec![2, 1, 0]]);
}

/// A line along the bottom of the rectangle of a case: where it ends, and whether every piece of it lies on the bottom.
struct Along {
    to: f64,
    covered: bool,
}

#[test]
fn a_curve_drawn_on_top_of_another_is_covered_and_one_running_past_it_is_not() {
    // a rectangle 30 x 10 and a line along its bottom from 0 to 10: every piece of the line lies on the bottom, so it
    // bounds nothing by itself and is no chain; a line from 0 to 40 runs on past the corner and lays a piece of its own
    let rows = [Along { to: 10.0, covered: true }, Along { to: 40.0, covered: false }];
    let mut faults = Vec::new();
    for row in rows {
        let mut curves = rectangle(Span2 { min: p!(0.0, 0.0), max: p!(30.0, 10.0) });
        curves.push(line!(p!(0.0, 0.0) => p!(row.to, 0.0)));
        let found = regions(&tagged(curves), tol::SKETCH_WELD);
        if found.covered.contains(&4) != row.covered {
            faults.push(format!("a line from 0 to {}: covered {:?}", row.to, found.covered));
        }
        if found.list.len() != 1 {
            faults.push(format!("a line from 0 to {}: {} regions, not the rectangle", row.to, found.list.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A TRIANGLE POKING OUT OF A SQUARE BY ITS TIP AT A TWENTIETH OF A MILLIMETRE IS STILL WALKED ROUND: a square of sides
/// 0.053 mm and a triangle 0.016 mm across whose tip stands 1.6 um past a side - two regions (the triangle within the
/// square, 1.26e-4 mm^2, and the rest of the square), one outline round both, the tip thinner than the weld no region.
/// Reported behaviour (a generated scene): the walks round the node of the tip ran into each other, and the outline
/// and the triangle were lost.
#[test]
fn a_triangle_poking_out_of_a_square_at_a_twentieth_of_a_millimetre_keeps_its_faces() {
    let corner = |x: f64, y: f64| p!(x, y);
    let tip = corner(0.012_701_261_201_174_223, -0.021_602_918_230_268_25);
    let right = corner(0.028_964_988_512_549_084, -0.015_996_782_473_145_215);
    let top = corner(0.015_978_068_874_128_8, -0.004_715_049_339_833_314);
    let square = [
        corner(-0.004_202_133_575_580_646, 0.025_407_060_776_330_138),
        corner(0.015_171_036_234_348_248, -0.023_468_130_015_206_586),
        corner(0.064_046_227_025_884_97, -0.004_094_960_205_277_694),
        corner(0.044_673_057_215_956_09, 0.044_780_230_586_259_04),
    ];
    let mut curves = vec![line!(tip => right), line!(right => top), line!(top => tip)];
    curves.extend((0..4).map(|k| line!(square[k] => square[(k + 1) % 4])));
    let found = regions(&tagged(curves), tol::SKETCH_WELD);
    let mut areas: Vec<f64> = found.list.iter().map(|r| r.outer.signed_area()).collect();
    areas.sort_by(f64::total_cmp);
    let mut faults = Vec::new();
    if areas.len() != 2 || areas.first().is_none_or(|a| (a - 1.26e-4).abs() > 1e-6) {
        faults.push(format!("regions of {areas:?}, not the triangle within and the rest of the square"));
    }
    if found.outlines.len() != 1 {
        faults.push(format!("{} outlines, not one round both", found.outlines.len()));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
