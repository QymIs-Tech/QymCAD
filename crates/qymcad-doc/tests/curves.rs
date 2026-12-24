//! The doors of plane geometry the document owns: the frame of each base plane and the side across it, the curve each
//! stored curve of a sketch is, with the curves and the outline of a contour built from it, and the points a stored
//! curve stands on. Each is a table over every case, the answer checked by where the curve runs (its ends, its length,
//! its middle), so a body returning a fixed curve fails.

use std::collections::BTreeMap;

use core::f64::consts::{FRAC_1_SQRT_2, PI};

use qymcad_curve2::{Curve, Ends2, Segment2};
use qymcad_doc::{
    ArcPoints, ArriveTangent, AutoName, BasePlane, ContourAsked, ContourClosure, ContourRec, ContourUse, EllipseFrame,
    EllipseSpan, EllipseValues, EntityKind, EntityRec, EntityUse, FrameShift, GlyphLoop, GlyphOf, Id, IdAlloc,
    LaidCurves, LeaveTangent, LinePoints, LostWhy, Name, NameKind, RegionMark, SketchFrame, SketchPlane,
    SketchPointRec, SketchRec, SplineEnds, SplineNode, Store, StoreEdit, TextRec, Turning,
};
use qymcad_math::{Length, Point2, Point3, Unit3, Vec2};

#[path = "curves/regions_once.rs"]
mod regions_once;

#[path = "curves/laid_once.rs"]
mod laid_once;

/// What a base plane's frame must be: its axes and its normal, and the positive axis across it.
struct FrameRow {
    plane: BasePlane,
    x: Unit3,
    y: Unit3,
    normal: Unit3,
    across: Unit3,
}

#[test]
fn every_base_plane_has_its_frame_xy_along_z_xz_along_minus_y_yz_along_x_and_its_positive_axis_across() {
    let rows = [
        FrameRow { plane: BasePlane::Xy, x: Unit3::X, y: Unit3::Y, normal: Unit3::Z, across: Unit3::Z },
        FrameRow { plane: BasePlane::Xz, x: Unit3::X, y: Unit3::Z, normal: Unit3::Y.reversed(), across: Unit3::Y },
        FrameRow { plane: BasePlane::Yz, x: Unit3::Y, y: Unit3::Z, normal: Unit3::X, across: Unit3::X },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let frame = row.plane.frame();
        let near = |a: Unit3, b: Unit3| (a.get() - b.get()).length() < 1e-12;
        let lifted = frame.lift(Point2 { x: 2.0, y: 3.0 });
        let want = Point3::ORIGIN + row.x.get() * 2.0 + row.y.get() * 3.0;
        if frame.origin.distance(Point3::ORIGIN) > 1e-12
            || !near(frame.x, row.x)
            || !near(frame.y, row.y)
            || !near(frame.normal(), row.normal)
            || !near(row.plane.across(), row.across)
            || lifted.distance(want) > 1e-12
        {
            faults.push(format!("{:?}: {frame:?}", row.plane));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A sketch on XY being built: its points and curves, ids from one allocator.
struct Drafting {
    ids: IdAlloc,
    points: Store<SketchPointRec>,
    entities: Store<EntityRec>,
}

impl Drafting {
    fn new() -> Drafting {
        Drafting { ids: IdAlloc::past(1, None), points: Store::default(), entities: Store::default() }
    }

    fn point(&mut self, at: Point2) -> Id<SketchPointRec> {
        let id = self.ids.fresh();
        StoreEdit::over(&mut self.points).insert(SketchPointRec::drawn(id, at)).expect("a point");
        id
    }

    /// An id no point holds.
    fn missing(&mut self) -> Id<SketchPointRec> {
        self.ids.fresh()
    }

    fn curve(&mut self, kind: EntityKind, usage: EntityUse) -> Id<EntityRec> {
        let id = self.ids.fresh();
        StoreEdit::over(&mut self.entities).insert(EntityRec { id, kind, usage }).expect("a curve");
        id
    }

    fn line(&mut self, run: Segment2) -> Id<EntityRec> {
        let start = self.point(run.from);
        let end = self.point(run.to);
        self.curve(EntityKind::Line(LinePoints { start, end }), EntityUse::Geometry)
    }

    fn sketch(mut self, contours: Vec<ContourRec>) -> SketchRec {
        let frame = SketchFrame {
            anchor: self.point(Point2::ORIGIN),
            origin: self.point(Point2::ORIGIN),
            x_guide: self.point(Point2 { x: 1.0, y: 0.0 }),
            y_guide: self.point(Point2 { x: 0.0, y: 1.0 }),
            shift: FrameShift::Projected,
            seat: qymcad_math::SeatRule::PositiveAxes,
        };
        let mut held = Store::default();
        for contour in contours {
            StoreEdit::over(&mut held).insert(contour).expect("a contour");
        }
        SketchRec {
            id: self.ids.fresh(),
            name: Name::Auto(AutoName { kind: NameKind::Sketch, ordinal: 1 }),
            plane: SketchPlane::World(BasePlane::Xy),
            frame,
            source: None,
            points: self.points,
            entities: self.entities,
            constraints: Store::default(),
            figures: Store::default(),
            patterns: Store::default(),
            texts: Store::default(),
            notes: Store::default(),
            projections: Store::default(),
            offsets: Store::default(),
            contours: held,
            remembered: qymcad_doc::RememberedRegions::default(),
        }
    }
}

/// Where a curve must run: its ends (`None` for a closed one), its length when it is known in closed form, and the
/// point at the middle of its parameter.
#[derive(Clone, Copy, Debug)]
struct Runs {
    ends: Option<Ends2>,
    length: Option<f64>,
    middle: Point2,
}

/// One stored curve and the curve the door must make of it (`None`: no curve).
struct CurveRow {
    what: &'static str,
    kind: fn(&mut Drafting) -> EntityKind,
    want: Option<Runs>,
}

fn arc(d: &mut Drafting, turning: Turning) -> EntityKind {
    let centre = d.point(Point2 { x: 0.0, y: 0.0 });
    let start = d.point(Point2 { x: 10.0, y: 0.0 });
    let end = d.point(Point2 { x: 0.0, y: 10.0 });
    EntityKind::Arc(ArcPoints { centre, start, end, turning })
}

fn ellipse(d: &mut Drafting, span: Option<Turning>) -> EntityKind {
    let centre = d.point(Point2 { x: 0.0, y: 0.0 });
    let major = d.point(Point2 { x: 20.0, y: 0.0 });
    let minor = d.point(Point2 { x: 0.0, y: 10.0 });
    let span = span.map(|turning| EllipseSpan { from: major, to: minor, turning });
    let values = Box::new(EllipseValues { width: None, height: None, turn: None });
    EntityKind::Ellipse { frame: EllipseFrame { centre, major, minor }, span, values }
}

fn node(point: Id<SketchPointRec>) -> SplineNode {
    SplineNode { point, arrive: ArriveTangent::Automatic, leave: LeaveTangent::AsArrived }
}

fn curve_rows() -> Vec<CurveRow> {
    let h = 10.0 * FRAC_1_SQRT_2;
    let mut rows = vec![
        CurveRow {
            what: "a line",
            kind: |d| {
                let start = d.point(Point2 { x: 0.0, y: 0.0 });
                let end = d.point(Point2 { x: 30.0, y: 40.0 });
                EntityKind::Line(LinePoints { start, end })
            },
            want: Some(Runs {
                ends: Some(Ends2 { start: Point2 { x: 0.0, y: 0.0 }, end: Point2 { x: 30.0, y: 40.0 } }),
                length: Some(50.0),
                middle: Point2 { x: 15.0, y: 20.0 },
            }),
        },
        CurveRow {
            what: "an arc counter-clockwise, a quarter",
            kind: |d| arc(d, Turning::CounterClockwise),
            want: Some(Runs {
                ends: Some(Ends2 { start: Point2 { x: 10.0, y: 0.0 }, end: Point2 { x: 0.0, y: 10.0 } }),
                length: Some(5.0 * PI),
                middle: Point2 { x: h, y: h },
            }),
        },
        CurveRow {
            what: "an arc clockwise, three quarters",
            kind: |d| arc(d, Turning::Clockwise),
            want: Some(Runs {
                ends: Some(Ends2 { start: Point2 { x: 10.0, y: 0.0 }, end: Point2 { x: 0.0, y: 10.0 } }),
                length: Some(15.0 * PI),
                middle: Point2 { x: -h, y: -h },
            }),
        },
        CurveRow {
            what: "a circle",
            kind: |d| EntityKind::Circle { centre: d.point(Point2 { x: 5.0, y: 5.0 }), radius: Length::mm(3.0) },
            want: Some(Runs { ends: None, length: Some(6.0 * PI), middle: Point2 { x: 2.0, y: 5.0 } }),
        },
        CurveRow {
            what: "a whole ellipse",
            kind: |d| ellipse(d, None),
            want: Some(Runs { ends: None, length: None, middle: Point2 { x: -20.0, y: 0.0 } }),
        },
        CurveRow {
            what: "an arc of an ellipse from the major end to the minor end",
            kind: |d| ellipse(d, Some(Turning::CounterClockwise)),
            want: Some(Runs {
                ends: Some(Ends2 { start: Point2 { x: 20.0, y: 0.0 }, end: Point2 { x: 0.0, y: 10.0 } }),
                length: None,
                middle: Point2 { x: 20.0 * FRAC_1_SQRT_2, y: 10.0 * FRAC_1_SQRT_2 },
            }),
        },
        CurveRow {
            what: "a spline through three nodes, symmetric about x = 10",
            kind: |d| {
                let nodes = vec![
                    node(d.point(Point2 { x: 0.0, y: 0.0 })),
                    node(d.point(Point2 { x: 10.0, y: 10.0 })),
                    node(d.point(Point2 { x: 20.0, y: 0.0 })),
                ];
                EntityKind::Spline { nodes, ends: SplineEnds::Open }
            },
            want: Some(Runs {
                ends: Some(Ends2 { start: Point2 { x: 0.0, y: 0.0 }, end: Point2 { x: 20.0, y: 0.0 } }),
                length: None,
                middle: Point2 { x: 10.0, y: 10.0 },
            }),
        },
    ];
    rows.extend(degenerate_rows());
    rows
}

/// The rows whose points make no curve: each is read as none.
fn degenerate_rows() -> Vec<CurveRow> {
    vec![
        CurveRow {
            what: "a line of no length",
            kind: |d| {
                let start = d.point(Point2 { x: 4.0, y: 4.0 });
                let end = d.point(Point2 { x: 4.0, y: 4.0 });
                EntityKind::Line(LinePoints { start, end })
            },
            want: None,
        },
        CurveRow {
            what: "a line to a point the sketch does not hold",
            kind: |d| {
                let start = d.point(Point2 { x: 0.0, y: 0.0 });
                let end = d.missing();
                EntityKind::Line(LinePoints { start, end })
            },
            want: None,
        },
        CurveRow {
            what: "a circle of no radius",
            kind: |d| EntityKind::Circle { centre: d.point(Point2 { x: 1.0, y: 1.0 }), radius: Length::mm(0.0) },
            want: None,
        },
        CurveRow {
            what: "an arc whose start stands on its centre",
            kind: |d| {
                let centre = d.point(Point2 { x: 0.0, y: 0.0 });
                let start = d.point(Point2 { x: 0.0, y: 0.0 });
                let end = d.point(Point2 { x: 0.0, y: 10.0 });
                EntityKind::Arc(ArcPoints { centre, start, end, turning: Turning::CounterClockwise })
            },
            want: None,
        },
    ]
}

#[test]
fn every_kind_of_stored_curve_is_read_as_the_curve_its_points_make() {
    let mut faults = Vec::new();
    for row in curve_rows() {
        let mut d = Drafting::new();
        let kind = (row.kind)(&mut d);
        let id = d.curve(kind, EntityUse::Geometry);
        let sketch = d.sketch(Vec::new());
        let entity = sketch.entities.get(id).expect("the curve");
        let got = sketch.curve(entity);
        let near = |a: Point2, b: Point2| a.distance(b) < 1e-9;
        let fine = match (&got, row.want) {
            (None, None) => true,
            (Some(curve), Some(want)) => {
                let range = curve.range();
                let ends = match (curve.ends(), want.ends) {
                    (Some(a), Some(b)) => near(a.start, b.start) && near(a.end, b.end),
                    (None, None) => true,
                    (Some(_), None) | (None, Some(_)) => false,
                };
                let length = want.length.is_none_or(|l| (curve.length() - l).abs() < 1e-9);
                ends && length && near(curve.at(f64::midpoint(range.from, range.to)), want.middle)
            }
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !fine {
            faults.push(format!("{}: {got:?}", row.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A square of 10 mm with its four sides and a line cutting off its top right corner, a line standing apart, and a
/// construction line across everything.
struct Crossed {
    sketch: SketchRec,
    sides: Vec<Id<EntityRec>>,
    cut: Id<EntityRec>,
    apart: Id<EntityRec>,
    aid: Id<EntityRec>,
}

/// The contours of [`Crossed`]: the region bounded by the sides and the cut, the four sides alone, the line apart.
struct CrossedContours<'a> {
    cut_square: &'a ContourRec,
    bare_square: &'a ContourRec,
    apart: &'a ContourRec,
}

fn crossed() -> Crossed {
    let mut d = Drafting::new();
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
    ];
    let sides: Vec<Id<EntityRec>> =
        (0..4).map(|i| d.line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] })).collect();
    let cut = d.line(Segment2 { from: Point2 { x: 5.0, y: 12.0 }, to: Point2 { x: 12.0, y: 5.0 } });
    let apart = d.line(Segment2 { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } });
    let start = d.point(Point2 { x: -5.0, y: 2.0 });
    let end = d.point(Point2 { x: 15.0, y: 2.0 });
    let aid = d.curve(EntityKind::Line(LinePoints { start, end }), EntityUse::Construction);
    let mut ids = IdAlloc::past(10_000, None);
    let mut contour = |boundary: Vec<Id<EntityRec>>, closure: ContourClosure| ContourRec {
        place: None,
        id: ids.fresh(),
        boundary,
        parent: None,
        closure,
        glyph: None,
        mark: None,
    };
    let mut with_cut = sides.clone();
    with_cut.push(cut);
    let contours = vec![
        contour(with_cut, ContourClosure::Closed),
        contour(sides.clone(), ContourClosure::Closed),
        contour(vec![apart, apart], ContourClosure::Open),
    ];
    Crossed { sketch: d.sketch(contours), sides, cut, apart, aid }
}

impl Crossed {
    fn contours(&self) -> CrossedContours<'_> {
        let all: Vec<&ContourRec> = self.sketch.contours.iter().collect();
        let [cut_square, bare_square, apart] = all.as_slice() else { panic!("three contours") };
        CrossedContours { cut_square, bare_square, apart }
    }
}

#[test]
fn the_curves_of_a_sketch_and_of_a_contour_are_the_stored_curves_and_a_laid_curve_stands_in_for_its_own() {
    let made = crossed();
    let sketch = &made.sketch;
    let contours = made.contours();
    let geometry = sketch.geometry_curves(LaidCurves::Nothing);
    let tags: Vec<Id<EntityRec>> = geometry.iter().map(|c| c.tag).collect();
    assert_eq!(tags.len(), 6, "the four sides, the cut and the line apart; the construction aid is left out");
    assert!(!tags.contains(&made.aid));
    for one in geometry.iter() {
        let entity = sketch.entities.get(one.tag).expect("a stored curve");
        assert_eq!(Some(&one.curve), sketch.curve(entity).as_ref(), "each read through the one door");
    }
    let of_square: Vec<Id<EntityRec>> =
        sketch.contour_curves(contours.bare_square, LaidCurves::Nothing).iter().map(|c| c.tag).collect();
    assert_eq!(of_square, made.sides, "the curves of the boundary, in order");
    let of_apart: Vec<Id<EntityRec>> =
        sketch.contour_curves(contours.apart, LaidCurves::Nothing).iter().map(|c| c.tag).collect();
    assert_eq!(of_apart, vec![made.apart], "a curve named twice is read once");
    let moved = Curve::Line(Segment2 { from: Point2 { x: 20.0, y: 7.0 }, to: Point2 { x: 30.0, y: 7.0 } });
    let mut laid: BTreeMap<Id<EntityRec>, Curve> = BTreeMap::new();
    laid.insert(made.apart, moved.clone());
    let read = sketch.contour_curves(contours.apart, LaidCurves::Over(&laid));
    assert_eq!(read.first().map(|c| &c.curve), Some(&moved), "a laid curve is read in place of its points");
    let side = sketch.entities.get(made.sides[0]).expect("a side");
    assert_eq!(
        sketch.curve_as_laid(side, LaidCurves::Over(&laid)),
        sketch.curve(side),
        "a curve not laid keeps its points"
    );
}

#[test]
fn the_outline_of_a_closed_contour_is_its_region_cut_by_the_curves_crossing_it_and_an_open_one_its_chain() {
    let made = crossed();
    let sketch = &made.sketch;
    let contours = made.contours();
    let outline = sketch.contour_outline(contours.cut_square, LaidCurves::Nothing).expect("the square less its corner");
    assert!((outline.signed_area().abs() - 95.5).abs() < 1e-9, "100 mm^2 less the corner of 3 x 3 / 2 mm^2");
    let right = made.sides[1];
    let kept: f64 = outline.edges().iter().filter(|e| e.tag == right).map(|e| e.curve.length()).sum();
    assert!((kept - 7.0).abs() < 1e-9, "the right side is cut where the cut meets it: {kept}");
    assert!(outline.edges().iter().any(|e| e.tag == made.cut), "the cut bounds it");
    assert!(
        sketch.contour_outline(contours.bare_square, LaidCurves::Nothing).is_none(),
        "the four sides alone bound no region once the corner is cut off"
    );
    let chain = sketch.contour_outline(contours.apart, LaidCurves::Nothing).expect("the open contour is one chain");
    assert_eq!(chain.edges().len(), 1);
    let mut laid: BTreeMap<Id<EntityRec>, Curve> = BTreeMap::new();
    laid.insert(made.cut, Curve::Line(Segment2 { from: Point2 { x: 20.0, y: 20.0 }, to: Point2 { x: 30.0, y: 30.0 } }));
    assert!(
        sketch.contour_outline(contours.cut_square, LaidCurves::Over(&laid)).is_none(),
        "the cut laid away from the square no longer bounds the region"
    );
}

#[test]
fn a_contour_of_schema_two_left_a_circle_touching_its_edge_out_of_its_loop_and_kept_its_disc() {
    let mut d = Drafting::new();
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
    ];
    let sides: Vec<Id<EntityRec>> =
        (0..4).map(|i| d.line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] })).collect();
    let centre = d.point(Point2 { x: 5.0, y: 2.0 });
    let circle = d.curve(EntityKind::Circle { centre, radius: Length::mm(2.0) }, EntityUse::Geometry);
    let mut ids = IdAlloc::past(10_000, None);
    let plate = ContourRec {
        place: None,
        id: ids.fresh(),
        boundary: sides.clone(),
        parent: None,
        closure: ContourClosure::Closed,
        glyph: None,
        mark: None,
    };
    let sketch = d.sketch(vec![plate]);
    let contour = sketch.contours.iter().next().expect("the plate");
    let outline = sketch.contour_outline(contour, LaidCurves::Nothing).expect("the plate is a region");
    assert!(
        (outline.signed_area() - 100.0).abs() < 1e-9,
        "the plate keeps the disc touching its edge: {} mm^2",
        outline.signed_area()
    );
    assert!(outline.edges().iter().all(|e| e.tag != circle), "the circle is no edge of the plate's loop");
    let bottom: f64 = outline.edges().iter().filter(|e| e.tag == sides[0]).map(|e| e.curve.length()).sum();
    assert!((bottom - 10.0).abs() < 1e-9, "the bottom runs whole past the point the circle touches: {bottom}");
}

/// The two pieces a chord at x = 4 mm cuts off a circle of radius 10 mm about `centre`, both contours cut from the
/// circle and the chord, each marked where the polyline of its loop stands from the middle of the circle (`(6.27, 0)`
/// and 79.3 mm^2 for the small piece, `(-2.11, 0)` and 234.9 mm^2 for the large one, to two places): the marks are near
/// their pieces, not on them.
fn chord_pieces(centre: Point2) -> SketchRec {
    let mut d = Drafting::new();
    let middle = d.point(centre);
    let circle = d.curve(EntityKind::Circle { centre: middle, radius: Length::mm(10.0) }, EntityUse::Geometry);
    let chord = d.line(Segment2 {
        from: Point2 { x: centre.x + 4.0, y: centre.y - 15.0 },
        to: Point2 { x: centre.x + 4.0, y: centre.y + 15.0 },
    });
    let mut ids = IdAlloc::past(10_000, None);
    let mut piece = |x: f64, area: f64| ContourRec {
        place: None,
        id: ids.fresh(),
        boundary: vec![circle, chord],
        parent: None,
        closure: ContourClosure::Closed,
        glyph: None,
        mark: Some(RegionMark { offset: Vec2 { x, y: 0.0 }, area }),
    };
    let small = piece(6.27, 79.3);
    let large = piece(-2.11, 234.9);
    d.sketch(vec![large, small])
}

/// The region a contour reads: its area and the centre of its area.
#[derive(Debug)]
struct Piece {
    area: f64,
    centre: Point2,
}

/// The region `contour` of `sketch` reads.
fn read_piece(sketch: &SketchRec, contour: &ContourRec) -> Option<Piece> {
    let outline = sketch.contour_outline(contour, LaidCurves::Nothing)?;
    Some(Piece { area: outline.signed_area().abs(), centre: outline.centroid()? })
}

/// A sketch of [`chord_pieces`] as one way of holding it gives it: built, or written and read back.
struct Held {
    what: &'static str,
    sketch: SketchRec,
}

#[test]
fn each_region_one_set_of_curves_bounds_is_read_by_the_contour_marked_nearest_it_wherever_the_curves_stand() {
    let small = 100.0 * 0.4_f64.acos() - 4.0 * 84.0_f64.sqrt();
    let large = PI * 100.0 - small;
    let mut wrong = Vec::new();
    for centre in [Point2::ORIGIN, Point2 { x: 100.0, y: 0.0 }, Point2 { x: -40.0, y: 250.0 }] {
        let built = chord_pieces(centre);
        let text = ron::to_string(&built).expect("the sketch is written");
        let read: SketchRec = ron::from_str(&text).expect("the sketch is read back");
        let held = [Held { what: "as built", sketch: built }, Held { what: "written and read back", sketch: read }];
        for Held { what, sketch } in &held {
            for contour in sketch.contours.iter() {
                let Some(mark) = contour.mark else {
                    wrong.push(format!("{what} about {centre:?}: {:?} lost its mark", contour.id));
                    continue;
                };
                let right = mark.offset.x > 4.0;
                let want = if right { small } else { large };
                match read_piece(sketch, contour) {
                    Some(got) if (got.area - want).abs() < 1e-6 && (got.centre.x - centre.x > 4.0) == right => {}
                    got => wrong.push(format!(
                        "{what} about {centre:?}: the contour marked {mark:?} reads {got:?}, not {want:.3} mm^2"
                    )),
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_contour_written_without_a_mark_reads_with_none() {
    let sketch = chord_pieces(Point2::ORIGIN);
    let mut bare = sketch.contours.iter().next().cloned().expect("a piece");
    bare.mark = None;
    let written = ron::to_string(&bare).expect("the contour is written");
    let unmarked = written.replace(",mark:None", "");
    assert_ne!(unmarked, written, "the mark is written under its name: {written}");
    let old: ContourRec = ron::from_str(&unmarked).expect("a contour written without a mark is read");
    assert_eq!(old, bare, "and has none");
}

/// A stored curve and the points it must say it stands on, in order.
struct Standing {
    kind: EntityKind,
    points: Vec<Id<SketchPointRec>>,
}

/// One kind of stored curve for [`EntityKind::points`].
struct PointsRow {
    what: &'static str,
    make: fn(&mut Drafting) -> Standing,
}

#[test]
fn every_kind_of_stored_curve_names_each_point_it_stands_on_once_in_order() {
    let rows = [
        PointsRow {
            what: "a line: its ends",
            make: |d| {
                let start = d.point(Point2 { x: 0.0, y: 0.0 });
                let end = d.point(Point2 { x: 1.0, y: 0.0 });
                Standing { kind: EntityKind::Line(LinePoints { start, end }), points: vec![start, end] }
            },
        },
        PointsRow {
            what: "an arc: its centre and its ends",
            make: |d| {
                let kind = arc(d, Turning::Clockwise);
                let EntityKind::Arc(a) = &kind else { panic!("an arc") };
                let points = vec![a.centre, a.start, a.end];
                Standing { kind, points }
            },
        },
        PointsRow {
            what: "a circle: its centre",
            make: |d| {
                let centre = d.point(Point2 { x: 5.0, y: 5.0 });
                Standing { kind: EntityKind::Circle { centre, radius: Length::mm(3.0) }, points: vec![centre] }
            },
        },
        PointsRow {
            what: "a whole ellipse: its centre and the ends of its axes",
            make: |d| {
                let kind = ellipse(d, None);
                let EntityKind::Ellipse { frame, .. } = &kind else { panic!("an ellipse") };
                let points = vec![frame.centre, frame.major, frame.minor];
                Standing { kind, points }
            },
        },
        PointsRow {
            what: "an arc of an ellipse: the ends of its span besides",
            make: |d| {
                let kind = ellipse(d, Some(Turning::CounterClockwise));
                let EntityKind::Ellipse { frame, span: Some(span), .. } = &kind else { panic!("an arc of an ellipse") };
                let points = vec![frame.centre, frame.major, frame.minor, span.from, span.to];
                Standing { kind, points }
            },
        },
        PointsRow {
            what: "a spline: its nodes",
            make: |d| {
                let points = vec![
                    d.point(Point2 { x: 0.0, y: 0.0 }),
                    d.point(Point2 { x: 1.0, y: 1.0 }),
                    d.point(Point2 { x: 2.0, y: 0.0 }),
                ];
                let nodes = points.iter().map(|at| node(*at)).collect();
                Standing { kind: EntityKind::Spline { nodes, ends: SplineEnds::Closed }, points }
            },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut d = Drafting::new();
        let standing = (row.make)(&mut d);
        let got = standing.kind.points();
        if got != standing.points {
            faults.push(format!("{}: {got:?}, want {:?}", row.what, standing.points));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// One case of [`SketchRec::contour_use`]: a sketch made from [`crossed`] and changed, the contour asked of, and what
/// it must answer asked for a region and for a run.
struct UseRow {
    what: &'static str,
    change: fn(&mut Crossed) -> Id<ContourRec>,
    region: ContourUse,
    run: ContourUse,
}

/// The contour of the four sides of [`crossed`].
fn bare(made: &mut Crossed) -> Id<ContourRec> {
    made.contours().bare_square.id
}

/// A text of one loop, used as `usage`, written into the sketch of `made` with a contour of its loop number `outline`.
fn letter(made: &mut Crossed, usage: EntityUse, outline: u32) -> Id<ContourRec> {
    let mut ids = IdAlloc::past(20_000, None);
    let text = TextRec {
        id: ids.fresh(),
        at: Point2::ORIGIN,
        height: qymcad_doc::Value::literal(5.0),
        turn: qymcad_math::Angle::ZERO,
        text: "I".to_owned(),
        usage,
        outlines: vec![GlyphLoop { character: 0, curves: Vec::new() }],
        font: None,
    };
    let glyph = GlyphOf { text: text.id, outline };
    StoreEdit::over(&mut made.sketch.texts).insert(text).expect("a text");
    let contour = ContourRec {
        place: None,
        id: ids.fresh(),
        boundary: Vec::new(),
        parent: None,
        closure: ContourClosure::Closed,
        glyph: Some(glyph),
        mark: None,
    };
    let id = contour.id;
    StoreEdit::over(&mut made.sketch.contours).insert(contour).expect("a contour");
    id
}

/// A side of the bare square of `made` changed by `change`.
fn side_changed(made: &mut Crossed, change: fn(&mut StoreEdit<'_, EntityRec>, Id<EntityRec>)) -> Id<ContourRec> {
    let side = made.sides[1];
    change(&mut StoreEdit::over(&mut made.sketch.entities), side);
    bare(made)
}

const USABLE: ContourUse = ContourUse::Usable;

const fn lost(why: LostWhy) -> ContourUse {
    ContourUse::Lost { why }
}

fn use_rows() -> Vec<UseRow> {
    vec![
        UseRow { what: "a closed contour of curves", change: bare, region: USABLE, run: USABLE },
        UseRow {
            what: "an open contour",
            change: |made| made.contours().apart.id,
            region: lost(LostWhy::Opens),
            run: USABLE,
        },
        UseRow {
            what: "a contour waiting for its region",
            change: |made| {
                let id = bare(made);
                let mut contours = StoreEdit::over(&mut made.sketch.contours);
                let was = contours.get(id).cloned().expect("the square");
                *contours.get_mut(id).expect("the square") = was.waiting();
                id
            },
            region: lost(LostWhy::Waits),
            run: lost(LostWhy::Waits),
        },
        UseRow {
            what: "a side turned into a construction aid",
            change: |made| {
                side_changed(made, |entities, side| {
                    entities.get_mut(side).expect("a side").usage = EntityUse::Construction;
                })
            },
            region: lost(LostWhy::NotDrawn),
            run: lost(LostWhy::NotDrawn),
        },
        UseRow {
            what: "a side deleted",
            change: |made| side_changed(made, |entities, side| drop(entities.remove(side))),
            region: lost(LostWhy::NotDrawn),
            run: lost(LostWhy::NotDrawn),
        },
        UseRow {
            what: "the contour deleted",
            change: |made| {
                let id = bare(made);
                drop(StoreEdit::over(&mut made.sketch.contours).remove(id));
                id
            },
            region: ContourUse::Gone,
            run: ContourUse::Gone,
        },
        UseRow {
            what: "a letter of a text of geometry",
            change: |made| letter(made, EntityUse::Geometry, 0),
            region: USABLE,
            run: USABLE,
        },
        UseRow {
            what: "a letter of a text turned into a construction aid",
            change: |made| letter(made, EntityUse::Construction, 0),
            region: lost(LostWhy::Letter),
            run: lost(LostWhy::Letter),
        },
        UseRow {
            what: "a letter its text holds no loop for",
            change: |made| letter(made, EntityUse::Geometry, 3),
            region: lost(LostWhy::Letter),
            run: lost(LostWhy::Letter),
        },
        UseRow {
            what: "a letter whose text is gone",
            change: |made| {
                let id = letter(made, EntityUse::Geometry, 0);
                let texts: Vec<Id<TextRec>> = made.sketch.texts.iter().map(|t| t.id).collect();
                for text in texts {
                    drop(StoreEdit::over(&mut made.sketch.texts).remove(text));
                }
                id
            },
            region: lost(LostWhy::Letter),
            run: lost(LostWhy::Letter),
        },
    ]
}

/// WHAT BECAME OF A CONTOUR, over every kind of contour and every change of its sketch, asked for a region and for a
/// run: the one rule the rebuild, the tools, the checks and the view read ([`SketchRec::contour_use`]); and the
/// contours a tool offers are those it calls usable ([`SketchRec::usable_contours`]).
#[test]
fn what_became_of_a_contour_is_said_for_every_change_of_its_sketch_asked_for_a_region_and_for_a_run() {
    let mut faults = Vec::new();
    for row in use_rows() {
        let mut made = crossed();
        let id = (row.change)(&mut made);
        for asked in [ContourAsked::Region, ContourAsked::Run] {
            let want = match asked {
                ContourAsked::Region => row.region,
                ContourAsked::Run => row.run,
            };
            let got = made.sketch.contour_use(id, asked);
            if got != want {
                faults.push(format!("{} asked {asked:?}: {got:?}, wanted {want:?}", row.what));
            }
            let offered = made.sketch.usable_contours(asked).any(|c| c.id == id);
            if offered != (want == ContourUse::Usable) {
                faults.push(format!("{} asked {asked:?}: offered {offered}", row.what));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
