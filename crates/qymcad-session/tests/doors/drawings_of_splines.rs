//! THE DRAWINGS OF SPLINES A PERSON CUTS A STAMP FROM (`private/samples/dxf`): each brought in stands on the zero of
//! its sketch, every closed curve of it bounds a contour, an outline drawn twice bounds one, and it is extruded whole
//! by its contours, the solid holding the area within the outermost of them, its height up. Reported behaviour: such a
//! drawing landed over a metre off, its closed contours came out bent, an outline drawn twice was no profile, and the
//! extrusion of it failed or hung.

use std::collections::BTreeSet;

use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Pieces;
use qymcad_doc::{Combine, Extent, LaidCurves, SketchRec, Value};
use qymcad_math::Box2;
use qymcad_rebuild::BodyKey;
use qymcad_session::ImportFrom;

use crate::bench::{Bench, sample, samples_folder};

/// The height extruded, mm.
const HEIGHT: f64 = 2.0;
/// How far the solid may stand from the area times the height, as a share: the area is measured along the curves laid
/// for the check.
const SHARE: f64 = 1e-3;

/// The area within the outermost contours of `sketch`, mm^2: every contour taken, those inside fill the holes of the
/// ones round them.
fn closed_area(sketch: &SketchRec) -> f64 {
    let outermost = sketch.contours.iter().filter(|c| c.parent.is_none());
    let outlines = outermost.filter_map(|c| sketch.contour_outline(c, LaidCurves::Nothing));
    outlines.map(|outline| outline.signed_area().abs()).sum()
}

/// How many closed curves of `sketch` no contour is bounded by, the ones drawn again on top of another left out.
fn loops_bounding_nothing(sketch: &SketchRec) -> usize {
    let arranged = sketch.arranged(LaidCurves::Nothing, Pieces::Joined);
    let bounding: BTreeSet<_> = sketch.contours.iter().flat_map(|c| c.boundary.iter().copied()).collect();
    let again: BTreeSet<usize> = arranged.regions.covered.iter().copied().collect();
    let loops = arranged.curves.iter().enumerate().filter(|(place, c)| c.curve.is_closed() && !again.contains(place));
    loops.filter(|(_, c)| !bounding.contains(&c.tag)).count()
}

/// How many contours of `sketch` have the outline of another: the same area, in the same box.
fn contours_on_one_place(sketch: &SketchRec) -> usize {
    let outlines: Vec<_> =
        sketch.contours.iter().filter_map(|c| sketch.contour_outline(c, LaidCurves::Nothing)).collect();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-2;
    let same = |a: &Contour<_>, b: &Contour<_>| match (a.bounds(), b.bounds()) {
        (Box2::Spanned(one), Box2::Spanned(other)) => {
            one.min.distance(other.min) < 1e-1
                && one.max.distance(other.max) < 1e-1
                && near(a.length(), b.length())
                && near(a.signed_area().abs(), b.signed_area().abs())
        }
        _ => false,
    };
    outlines.iter().enumerate().filter(|(k, one)| outlines.iter().take(*k).any(|other| same(other, one))).count()
}

#[test]
fn every_drawing_of_splines_lands_on_the_zero_and_is_extruded_whole() {
    if sample("dxf/7.dxf").is_none() {
        return;
    }
    let files = std::fs::read_dir(samples_folder().join("dxf")).expect("the folder of the drawings");
    let mut faults = Vec::new();
    for (n, file) in files.filter_map(Result::ok).map(|entry| entry.path()).enumerate() {
        let name = file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("drawing-of-splines-{n}"));
        let _asked = crate::import_sources::drawn_on_xy(&mut bench, ImportFrom::File(file));
        let sketch = bench.doc(|doc| doc.sketches().iter().find(|s| s.source.is_some()).cloned()).expect("a sketch");
        let Box2::Spanned(stands) = Box2::of_points(sketch.points.iter().map(|p| p.at)) else { continue };
        let middle = stands.min.lerp(stands.max, 0.5);
        let size = stands.max.distance(stands.min);
        if middle.distance(qymcad_math::Point2::ORIGIN) > size {
            faults.push(format!("{name}: {size:.1} mm wide, it stands at {middle:?}"));
        }
        if sketch.contours.is_empty() {
            faults.push(format!("{name}: no closed contour"));
            continue;
        }
        let unbounded = loops_bounding_nothing(&sketch);
        if unbounded > 0 {
            faults.push(format!("{name}: {unbounded} closed curves bound no contour"));
        }
        let twins = contours_on_one_place(&sketch);
        if twins > 0 {
            faults.push(format!("{name}: {twins} contours stand on the place of another"));
        }
        let part = bench.new_part(qymcad_math::Placement::IDENTITY);
        bench.enter(part);
        let up = Extent::Length { value: Value::literal(HEIGHT) };
        let node = bench.prism(sketch.id, up, Combine::NewBody);
        bench.settle();
        let bodies: Vec<BodyKey> = bench.derived().bodies().keys().copied().filter(|key| key.node == node).collect();
        let volume: f64 = bodies.into_iter().map(|key| bench.exact_volume(key)).sum();
        let want = closed_area(&sketch) * HEIGHT;
        if (volume - want).abs() > SHARE * want {
            let state = bench.state(node);
            faults.push(format!(
                "{name}: {} contours, {volume:.2} mm^3, not {want:.2}; {state:?}",
                sketch.contours.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
