//! What a sketch becomes: each contour picked is its own region, the contour less the contours directly inside it, so
//! the outer contour of a ring alone makes a tube and both contours make a disc, in one node; a prism holds the area of
//! its profile times its height on the side its sign gives, a length of zero is refused; crossing contours pushed by
//! one node name every face and edge apart.

use std::f64::consts::PI;

use qymcad_doc::{AnyId, Combine, ContourRec, Extent, FeatureKind, Id, LaidCurves, SketchRec, Value};
use qymcad_math::{Box3, Point2};
use qymcad_ops::{CircleBy, RectBy, Shape, Spot};

use crate::bench::{Bench, Want};
use crate::kit::{Came, Leg, WITHIN, contours_of, lines, made_node, make, prism};

/// A sketch on XY holding `shapes`, and its contours.
fn drawn(bench: &mut Bench, shapes: Vec<Shape>) -> Vec<Id<ContourRec>> {
    let sketch: Id<SketchRec> = bench.sketch();
    for shape in shapes {
        bench.draw(sketch, shape);
    }
    contours_of(bench, sketch)
}

/// A circle of `radius` about the origin.
fn circle(radius: f64) -> Shape {
    Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 0.0, y: 0.0 }), rim: Point2 { x: radius, y: 0.0 } })
}

/// A prism of `profiles` by `extent`, a body of its own.
fn a_body_of(profiles: Vec<Id<ContourRec>>, extent: Extent) -> FeatureKind {
    prism(profiles, extent, Combine::NewBody)
}

/// The volume `came` holds, none when refused.
fn volume(came: &Came) -> Option<f64> {
    match came {
        Came::Built(held) => Some(held.volume),
        Came::Refused(_) => None,
    }
}

#[test]
fn each_contour_of_a_ring_is_its_own_region_and_both_together_make_one_disc() {
    let height = 10.0;
    let tube = PI * (400.0 - 100.0) * height;
    let core = PI * 100.0 * height;
    let mut alone = Vec::new();
    for pick in 0..2 {
        let mut bench = Bench::new(&format!("ported-profile-ring-{pick}"));
        let contours = drawn(&mut bench, vec![circle(20.0), circle(10.0)]);
        assert_eq!(contours.len(), 2, "a ring of two circles is two contours");
        let came = make(&mut bench, a_body_of(vec![contours[pick]], Extent::Length { value: Value::literal(height) }));
        alone.push(volume(&came).unwrap_or(f64::NAN));
    }
    alone.sort_by(f64::total_cmp);
    assert!(
        alone.len() == 2
            && Want { mm3: core, within: WITHIN }.met_by(alone[0])
            && Want { mm3: tube, within: WITHIN }.met_by(alone[1]),
        "one contour at a time: {alone:?}, not the core {core} and the tube {tube}"
    );
    let mut bench = Bench::new("ported-profile-ring-both");
    let contours = drawn(&mut bench, vec![circle(20.0), circle(10.0)]);
    let came = make(&mut bench, a_body_of(contours, Extent::Length { value: Value::literal(height) }));
    let disc = tube + core;
    assert!(
        matches!(
            &came,
            Came::Built(held) if held.bodies == 1 && Want { mm3: disc, within: WITHIN }.met_by(held.volume)
        ),
        "both contours: {came:?}, not one disc of {disc}"
    );
}

/// AN ISLAND IN A HOLE KEEPS ITS MATERIAL: three circles of R20, R10 and R5 about one centre, the outer ring and the
/// island in the middle taken (each by its nesting: the ring stands in nothing, the island in the hole of R10), laid
/// 10 up: the ring and the island stand, pi (400 - 100 + 25) 10, the hole between them empty.
#[test]
fn an_island_in_a_hole_keeps_its_material() {
    let height = 10.0;
    let mut bench = Bench::new("ported-profile-island");
    let contours = drawn(&mut bench, vec![circle(20.0), circle(10.0), circle(5.0)]);
    let nested = bench.doc(|doc| {
        let sketch = contours.first().and_then(|id| doc.sketch_of(AnyId::Contour(*id)))?;
        let held = doc.sketch(sketch)?;
        let parent_of = |id: Id<ContourRec>| held.contours.get(id).and_then(|c| c.parent);
        let outer = held.contours.iter().find(|c| c.parent.is_none()).map(|c| c.id);
        let island = held.contours.iter().find(|c| c.parent.and_then(parent_of).is_some()).map(|c| c.id);
        match (outer, island) {
            (Some(outer), Some(island)) => Some(vec![outer, island]),
            (_, _) => None,
        }
    });
    let profiles = nested.expect("the circles nest three deep");
    let came = make(&mut bench, a_body_of(profiles, Extent::Length { value: Value::literal(height) }));
    let want = PI * (400.0 - 100.0 + 25.0) * height;
    assert!(
        volume(&came).is_some_and(|got| Want { mm3: want, within: WITHIN }.met_by(got)),
        "the ring and its island came to {came:?}, not {want}"
    );
}

/// An extent of the table, the volume of a rectangle 30 x 20 on XY pushed by it and the heights its body spans, none
/// when refused.
struct Reach {
    name: &'static str,
    extent: Extent,
    holds: Option<Holds>,
}

/// The volume a prism holds and the heights it spans, mm.
#[derive(Clone, Copy, Debug)]
struct Holds {
    volume: f64,
    low: f64,
    high: f64,
}

/// A LENGTH PUSHES ALONG THE NORMAL OF THE SKETCH ON THE SIDE OF ITS SIGN: 10 up from the sketch, two sides 4 up and 6
/// down, -5 down below it; a length of 0 is refused.
#[test]
fn a_prism_holds_its_area_times_its_height_on_the_side_of_its_sign_and_a_length_of_zero_is_refused() {
    let rows = [
        Reach {
            name: "a length of 10",
            extent: Extent::Length { value: Value::literal(10.0) },
            holds: Some(Holds { volume: 6000.0, low: 0.0, high: 10.0 }),
        },
        Reach {
            name: "two sides of 4 and 6",
            extent: Extent::TwoSides { first: Value::literal(4.0), second: Value::literal(6.0) },
            holds: Some(Holds { volume: 6000.0, low: -6.0, high: 4.0 }),
        },
        Reach { name: "a length of 0", extent: Extent::Length { value: Value::literal(0.0) }, holds: None },
        Reach {
            name: "a length of -5",
            extent: Extent::Length { value: Value::literal(-5.0) },
            holds: Some(Holds { volume: 3000.0, low: -5.0, high: 0.0 }),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-profile-reach-{}", row.name));
        let rect = Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 30.0, y: 20.0 },
        });
        let contours = drawn(&mut bench, vec![rect]);
        let got = volume(&make(&mut bench, a_body_of(contours, row.extent)));
        let span = bench.part_body(bench.part()).and_then(|b| match b.built.mesh().bounds() {
            Box3::Spanned(span) => Some(span),
            Box3::Empty => None,
        });
        let same = match row.holds {
            Some(want) => {
                got.is_some_and(|v| Want { mm3: want.volume, within: WITHIN }.met_by(v))
                    && span.is_some_and(|s| (s.min.z - want.low).abs() < 1e-6 && (s.max.z - want.high).abs() < 1e-6)
            }
            None => got.is_none(),
        };
        if !same {
            faults.push(format!("{}: {got:?} spanning {span:?}, wanted {:?}", row.name, row.holds));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A line laid against a circle and what the circle encloses after it.
struct OnRim {
    name: &'static str,
    from: Point2,
    to: Point2,
    areas: Vec<f64>,
}

/// A LINE STARTING ON A CIRCLE CUTS IT ONLY WHERE IT CROSSES IT: a circle of 10 and a line from its rim outwards, or
/// from its rim to its centre, leave the one disc of pi 100; a diameter from rim to rim leaves two halves of pi 50.
#[test]
fn a_line_starting_on_a_circle_cuts_it_only_where_it_crosses_it() {
    let disc = PI * 100.0;
    let rows = [
        OnRim {
            name: "from the rim outwards",
            from: Point2 { x: 10.0, y: 0.0 },
            to: Point2 { x: 30.0, y: 5.0 },
            areas: vec![disc],
        },
        OnRim {
            name: "from the rim to the centre",
            from: Point2 { x: 10.0, y: 0.0 },
            to: Point2 { x: 0.0, y: 0.0 },
            areas: vec![disc],
        },
        OnRim {
            name: "a diameter",
            from: Point2 { x: -10.0, y: 0.0 },
            to: Point2 { x: 10.0, y: 0.0 },
            areas: vec![disc / 2.0, disc / 2.0],
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-line-on-rim-{}", row.name.replace(' ', "-")));
        let sketch = bench.sketch();
        let centre = Spot::At(Point2::ORIGIN);
        bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre, rim: Point2 { x: 10.0, y: 0.0 } }));
        bench.draw(sketch, Shape::Line(qymcad_ops::LineBy { from: Spot::At(row.from), to: Spot::At(row.to) }));
        let held = bench.sketch_held(sketch);
        let mut areas = crate::kit::closed_areas(&held);
        areas.sort_by(f64::total_cmp);
        let fits =
            areas.len() == row.areas.len() && areas.iter().zip(&row.areas).all(|(a, w)| (a - w).abs() <= 0.02 * w);
        if !fits {
            faults.push(format!("{}: closed contours of {areas:?}, not {:?}", row.name, row.areas));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The upper half of an ellipse 10 by 4 about the origin, from its right end round to its left.
fn upper_half() -> Shape {
    Shape::EllipseArc(qymcad_ops::EllipseArcBy {
        ellipse: qymcad_ops::EllipseBy {
            centre: Spot::At(Point2::ORIGIN),
            major: Point2 { x: 10.0, y: 0.0 },
            through: Point2 { x: 0.0, y: 4.0 },
        },
        start: Point2 { x: 10.0, y: 0.0 },
        end: Point2 { x: -10.0, y: 0.0 },
    })
}

/// AN ARC OF AN ELLIPSE ALONE IS ONE OPEN CONTOUR AND A WHOLE ELLIPSE ONE REGION: the upper half of an ellipse 10 by 4
/// is one open chain of the sketch; a whole ellipse of the same is one closed contour of pi 40.
#[test]
fn an_arc_of_an_ellipse_alone_is_one_open_contour_and_a_whole_ellipse_one_region() {
    let mut bench = Bench::new("ported-ellipse-arc-chain");
    let sketch = bench.sketch();
    bench.draw(sketch, upper_half());
    let open: Vec<qymcad_doc::ContourClosure> = bench.sketch_held(sketch).contours.iter().map(|c| c.closure).collect();
    let arc = bench.sketch_held(sketch);
    let off_the_upper_half = arc
        .entities
        .iter()
        .filter_map(|e| arc.curve(e))
        .flat_map(|c| c.polyline(qymcad_math::Length::mm(1e-3)))
        .filter(|p| p.y < -1e-9 || (p.x * p.x / 100.0 + p.y * p.y / 16.0 - 1.0).abs() > 1e-6)
        .count();
    let whole = bench.sketch();
    let centre = Spot::At(Point2::ORIGIN);
    bench.draw(
        whole,
        Shape::Ellipse(qymcad_ops::EllipseBy {
            centre,
            major: Point2 { x: 10.0, y: 0.0 },
            through: Point2 { x: 0.0, y: 4.0 },
        }),
    );
    let held = bench.sketch_held(whole);
    let areas = crate::kit::closed_areas(&held);
    let want = PI * 40.0;
    assert_eq!(open, vec![qymcad_doc::ContourClosure::Open], "the arc of an ellipse alone is not one open contour");
    assert_eq!(off_the_upper_half, 0, "the chain of the arc leaves the upper half of its ellipse");
    assert!(
        areas.len() == 1 && (areas[0] - want).abs() < 0.005 * want,
        "a whole ellipse is not one region of {want:.3}: {areas:?}"
    );
}

/// THE ENDS OF AN ARC OF AN ELLIPSE STAY ON IT WHEN ITS AXIS IS DRAGGED: the upper half of an ellipse 10 by 4, the end
/// of its major semi-axis dragged out to 14: the ellipse grows along X, and each end of the arc stands on it still -
/// the squares of its shares along the two semi-axes sum to one.
#[test]
fn the_ends_of_an_arc_of_an_ellipse_stay_on_it_when_its_axis_is_dragged() {
    let mut bench = Bench::new("ported-ellipse-arc-drag");
    let sketch = bench.sketch();
    bench.draw(sketch, upper_half());
    let held = bench.sketch_held(sketch);
    let arc = held.entities.iter().find(|e| matches!(e.kind, qymcad_doc::EntityKind::Ellipse { span: Some(_), .. }));
    let Some(qymcad_doc::EntityKind::Ellipse { frame, span: Some(span), .. }) = arc.map(|e| e.kind.clone()) else {
        panic!("the arc of an ellipse drawn")
    };
    bench.run(&qymcad_ops::OpRequest::Sketch(qymcad_ops::SketchOp::DragPoints(qymcad_ops::DragPoints {
        sketch,
        grip: vec![frame.major],
        to: Point2 { x: 14.0, y: 0.0 },
    })));
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id).expect("a point of the ellipse");
    let centre = at(frame.centre);
    let major = at(frame.major) - centre;
    let minor = at(frame.minor) - centre;
    assert!(major.length() > 10.5, "the ellipse did not grow: its major semi-axis is {:.3}", major.length());
    for end in [span.from, span.to] {
        let d = at(end) - centre;
        let s = d.dot(major) / major.dot(major);
        let t = d.dot(minor) / minor.dot(minor);
        assert!((s * s + t * t - 1.0).abs() < 1e-6, "an end of the arc left the ellipse: {:.6}", s * s + t * t);
    }
}

/// A PROFILE WITH A GAP OF TWO TENTHS OF A MICRON AT A CORNER CLOSES: a square of 10 drawn as four lines, the last
/// coming back to (0.0002, 0) beside the corner at the origin, its own point there: the sketch holds one closed
/// contour.
#[test]
fn a_profile_with_a_gap_of_two_tenths_of_a_micron_at_a_corner_closes() {
    let mut bench = Bench::new("ported-micro-gap");
    let sketch = bench.sketch();
    let at = |x: f64, y: f64| Point2 { x, y };
    let legs = [
        Leg { from: at(0.0, 0.0), to: at(10.0, 0.0) },
        Leg { from: at(10.0, 0.0), to: at(10.0, 10.0) },
        Leg { from: at(10.0, 10.0), to: at(0.0, 10.0) },
        Leg { from: at(0.0, 10.0), to: at(0.0002, 0.0) },
    ];
    let _lines = lines(&mut bench, sketch, &legs);
    let closed =
        bench.sketch_held(sketch).contours.iter().filter(|c| c.closure == qymcad_doc::ContourClosure::Closed).count();
    assert_eq!(closed, 1, "a profile with a gap of 2e-4 at a corner does not close");
}

/// TWO PROFILES OVERLAPPING MERGE INTO ONE CLEAN BODY: a rectangle 30 x 10 and one 10 x 30 from the same corner - three
/// regions, two arms and the square they share - pushed up 10 together are an L of 500 mm^2 by 10, 5 000 mm^3.
#[test]
fn two_profiles_overlapping_merge_into_one_clean_body() {
    let mut bench = Bench::new("ported-overlap-merge");
    let rect =
        |x: f64, y: f64| Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x, y } });
    let contours = drawn(&mut bench, vec![rect(30.0, 10.0), rect(10.0, 30.0)]);
    assert_eq!(contours.len(), 3, "GUARD: the two rectangles are not three regions");
    let came = make(&mut bench, a_body_of(contours, Extent::Length { value: Value::literal(10.0) }));
    // the six sides of the L and its two caps: a seam left between the regions would be a face more
    assert!(
        matches!(&came, Came::Built(held) if held.bodies == 1 && held.faces == 8 && (held.volume - 5_000.0).abs() < 5.0),
        "two arms pushed up: {came:?}, not one L of 8 faces and 5 000"
    );
}

/// The corners of the slanted bar of the report, round it: a quadrilateral over the upper right corner of the
/// rectangle 44 x 48.
const BAR: [Point2; 4] = [
    Point2 { x: 31.165_893_844_147_107, y: 52.190_502_392_427_88 },
    Point2 { x: 49.976_843_278_492_72, y: 35.809_497_607_572_12 },
    Point2 { x: 49.976_843_278_492_72, y: 28.137_318_850_826_51 },
    Point2 { x: 23.880_419_604_494_435, y: 50.862_681_149_173_49 },
];

/// The names held by more than one of `names`, with how many hold each.
fn twins(names: impl Iterator<Item = qymcad_doc::NameId>) -> Vec<String> {
    let mut count = std::collections::BTreeMap::new();
    for name in names {
        *count.entry(name).or_insert(0_usize) += 1;
    }
    count.into_iter().filter(|(_, held)| *held > 1).map(|(name, held)| format!("{name:?} x{held}")).collect()
}

/// THE EDGES OF CROSSING CONTOURS PUSHED BY ONE NODE HAVE NAMES OF THEIR OWN: the rectangle 44 x 48 and the slanted bar
/// over its corner, the large part of the rectangle, its corner beyond the bar and the piece of the bar outside it
/// picked - three islands meeting only at points - and pushed up 10 by one node: every face, every edge and every line
/// drawn of the body under a name no other holds. Reported behaviour: the cursor on an edge of the
/// bar lit a diagonal edge elsewhere - 36 edges under 15 names, twelve names held by two or three edges.
#[test]
fn the_edges_of_crossing_contours_pushed_by_one_node_have_names_of_their_own() {
    let mut bench = Bench::new("ported-crossing-names");
    let sketch = bench.sketch();
    let rectangle = RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 44.0, y: 48.0 } };
    bench.draw(sketch, Shape::Rect(rectangle));
    let legs: Vec<Leg> = (0..4).map(|k| Leg { from: BAR[k], to: BAR[(k + 1) % 4] }).collect();
    let _bar = lines(&mut bench, sketch, &legs);
    let held = bench.sketch_held(sketch);
    let area =
        |c: &ContourRec| held.contour_outline(c, LaidCurves::Nothing).map_or(f64::MAX, |o| o.signed_area().abs());
    let holds =
        |c: &ContourRec, at: Point2| held.contour_outline(c, LaidCurves::Nothing).is_some_and(|o| o.contains(at));
    // the region a point is in is the smallest closed contour holding it
    let region_at = |at: Point2| {
        held.contours.iter().filter(|c| holds(c, at)).min_by(|a, b| area(a).total_cmp(&area(b))).map(|c| c.id)
    };
    let picks = [Point2 { x: 10.0, y: 10.0 }, Point2 { x: 43.0, y: 46.0 }, Point2 { x: 47.0, y: 33.0 }];
    let profiles: Vec<Id<ContourRec>> =
        picks.iter().map(|at| region_at(*at).unwrap_or_else(|| panic!("GUARD: no region holds {at:?}"))).collect();
    let node = made_node(&mut bench, a_body_of(profiles, Extent::Length { value: Value::literal(10.0) }));
    bench.settle();
    let body = bench.body(node);
    let edges = body.built.edges().len();
    assert!(edges > 12, "GUARD: the islands pushed up have {edges} edges, no more than a block");
    let faces = twins(body.built.faces().iter().map(|f| f.name));
    let named = twins(body.built.edges().iter().map(|e| e.name));
    let drawn = twins(body.lines.iter().map(|line| line.name));
    assert!(faces.is_empty(), "faces under one name: {faces:?}");
    assert!(named.is_empty(), "{edges} edges, and names held by more than one: {named:?}");
    assert!(drawn.is_empty(), "lines drawn under one name: {drawn:?}");
}
