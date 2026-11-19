//! SVG read: the SVG library resolves the transforms and units and gives flat paths in CSS pixels, turned into
//! millimetres here, Y turned upwards.
//!
//! A curve of a path is a spline, the Bezier it is exactly - a quadratic raised to the cubic it is - so a letter or
//! a shape comes in as the curves it was drawn by. Laid out as segments, a page of text came in as thousands of
//! lines. Images and texts are counted, not dropped.

use qymcad_curve2::{BSpline, CubicBezier, Curve, Segment2};
use qymcad_math::{Point2, tol};
use qymcad_value::Limits;
use usvg::tiny_skia_path::PathSegment;

use crate::drawing::svg_depth::deeper_than;
use crate::drawing::{LeftOutWhy, Pen, ReadDrawing, Shown, named};
use crate::format::FormatId;
use crate::refusal::FileRefusal;
use crate::unit::{FileUnit, FileUnitSeen};

/// Millimetres in a CSS pixel. The library resolves the sheet's units and the viewBox into pixels of 1/96 inch, as
/// the SVG specification defines them; read as millimetres, every length grew 96/25.4 = 3.78 times (a 40 x 30
/// rectangle came in as 151.18 x 113.39). A sheet with no unit is in pixels by the same specification.
const MM_PER_PX: f64 = 25.4 / 96.0;

/// The tag of a compressed drawing.
const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b];

/// The curves of an SVG drawing.
pub(crate) fn read(bytes: &[u8], pen: &mut Pen) -> Result<ReadDrawing, FileRefusal> {
    let not_svg = FileRefusal::NotThisFormat { format: FormatId::Svg };
    // a compressed drawing is scanned as the library reads it - decompressed - and handed over decompressed
    let data = if bytes.starts_with(GZIP_MAGIC) {
        usvg::decompress_svgz(bytes).map_err(|_| not_svg.clone())?
    } else {
        bytes.to_vec()
    };
    if deeper_than(&data, Limits::MAX_DEPTH_SVG) {
        return Err(FileRefusal::TooDeep { format: FormatId::Svg, limit: Limits::MAX_DEPTH_SVG });
    }
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).map_err(|_| not_svg)?;
    let height = f64::from(tree.size().height());
    // the nodes in the order of the file, a group's before what follows it: the curves come into the sketch in the
    // order they are drawn, as the released reader laid them
    let mut open = vec![tree.root().children().iter()];
    while let Some(level) = open.last_mut() {
        let Some(node) = level.next() else {
            open.pop();
            continue;
        };
        match node {
            usvg::Node::Group(g) => open.push(g.children().iter()),
            usvg::Node::Path(p) => path(p, height, pen)?,
            usvg::Node::Image(_) => pen.count(named("image"), LeftOutWhy::NotRead),
            usvg::Node::Text(_) => pen.count(named("text"), LeftOutWhy::NotRead),
        }
    }
    Ok(ReadDrawing { unit: FileUnitSeen::Stated(FileUnit::Millimetre), shown: Shown::Placed })
}

/// The curves of one path.
fn path(p: &usvg::Path, height: f64, pen: &mut Pen) -> Result<(), FileRefusal> {
    let t = p.abs_transform();
    let map = |x: f32, y: f32| -> Point2 {
        let mut pt = usvg::tiny_skia_path::Point::from_xy(x, y);
        t.map_point(&mut pt);
        Point2 { x: f64::from(pt.x) * MM_PER_PX, y: (height - f64::from(pt.y)) * MM_PER_PX }
    };
    let mark = pen.mark();
    // the start of the current subpath, used by a close command
    let mut start = Point2::ORIGIN;
    let mut last = Point2::ORIGIN;
    for segment in p.data().segments() {
        match segment {
            PathSegment::MoveTo(pt) => {
                start = map(pt.x, pt.y);
                last = start;
            }
            PathSegment::LineTo(pt) => {
                let q = map(pt.x, pt.y);
                pen.push(Curve::Line(Segment2 { from: last, to: q }))?;
                last = q;
            }
            PathSegment::QuadTo(c, pt) => {
                let (c, e) = (map(c.x, c.y), map(pt.x, pt.y));
                let piece = CubicBezier {
                    start: last,
                    start_pull: last + (c - last) * (2.0 / 3.0),
                    end_pull: e + (c - e) * (2.0 / 3.0),
                    end: e,
                };
                bezier(piece, pen)?;
                last = e;
            }
            PathSegment::CubicTo(c1, c2, pt) => {
                let e = map(pt.x, pt.y);
                bezier(
                    CubicBezier { start: last, start_pull: map(c1.x, c1.y), end_pull: map(c2.x, c2.y), end: e },
                    pen,
                )?;
                last = e;
            }
            PathSegment::Close => {
                pen.push(Curve::Line(Segment2 { from: last, to: start }))?;
                last = start;
            }
        }
    }
    pen.keep_finite(mark, &named("path"));
    Ok(())
}

/// A cubic Bezier as a spline; one whose four points stand on one is no curve and is passed over.
fn bezier(piece: CubicBezier, pen: &mut Pen) -> Result<(), FileRefusal> {
    let points = [piece.start_pull, piece.end_pull, piece.end];
    if points.iter().any(|q| q.distance(piece.start) > tol::SAME_POINT.mm) {
        pen.push(Curve::Spline(BSpline::bezier(piece)))?;
    }
    Ok(())
}
