//! THE CAPTION OF A DIMENSION STANDS CLEAR OF ITS LINE, ON THE FAR SIDE FROM THE GEOMETRY: a line level, upright and at
//! a slant, each given its length by the dimension tool with the caption led off it; the box of the caption crosses
//! neither its line nor its shelf, and a dimension led above a level line has its caption above its line, one led below below
//! it.
//!
//! Reported behaviour: the text of a length stood under its line whatever side of the geometry the line was on.

use qymcad_harness::{Driver, ToolUse, Typed};
use qymcad_math::Point2;
use qymcad_pick::{ElementRole, HitShape, LabelBox, ScreenSegment};
use qymcad_tool::{Aim, code};
use qymcad_view::ScreenPoint;

use super::chain;
use super::kit::empty_sketch;
use super::sweep::inside;

/// A line given its length with the caption led to `label`.
struct Sized {
    name: &'static str,
    from: Point2,
    to: Point2,
    label: Point2,
}

/// What the view lays of the one dimension of the open sketch: the lines of it and the box of its caption.
struct LaidDim {
    lines: Vec<ScreenSegment>,
    caption: Option<LabelBox>,
}

/// The line of `sized` drawn and given its length by the dimension tool, the caption led to its place.
fn sized_line(driver: &mut Driver, sized: &Sized) -> LaidDim {
    chain(driver, &[sized.from, sized.to]);
    let middle = Point2 { x: f64::midpoint(sized.from.x, sized.to.x), y: f64::midpoint(sized.from.y, sized.to.y) };
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    let length = sized.from.distance(sized.to);
    let used = ToolUse::of(
        tool,
        vec![Aim::Sheet(middle), Aim::Sheet(sized.label)],
        vec![Typed::number(code!("value"), length)],
    );
    driver.use_tool(&used).expect("the dimension laid");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let mut laid = LaidDim { lines: Vec::new(), caption: None };
    for element in driver.harness().laid_over() {
        if !matches!(element.role, ElementRole::Dimension(_)) {
            continue;
        }
        match element.shape {
            HitShape::Segment(segment) => laid.lines.push(segment),
            HitShape::Label(label) => laid.caption = Some(label),
            HitShape::Dot(_) | HitShape::Polyline(_) | HitShape::Box(_) => {}
        }
    }
    laid
}

/// Whether some place along `segment` stands inside the box `label`.
fn crosses(label: &LabelBox, segment: &ScreenSegment) -> bool {
    (0..=40).any(|k| {
        let t = f64::from(k) / 40.0;
        let p = ScreenPoint {
            x: segment.from.x + (segment.to.x - segment.from.x) * t,
            y: segment.from.y + (segment.to.y - segment.from.y) * t,
        };
        inside(label, p)
    })
}

#[test]
fn the_caption_of_a_linear_dimension_crosses_none_of_its_lines() {
    let rows = [
        Sized {
            name: "level",
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 40.0, y: 0.0 },
            label: Point2 { x: 20.0, y: 10.0 },
        },
        Sized {
            name: "upright",
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 0.0, y: 30.0 },
            label: Point2 { x: 10.0, y: 15.0 },
        },
        Sized {
            name: "slant",
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 30.0, y: 30.0 },
            label: Point2 { x: 8.0, y: 22.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = empty_sketch(&format!("dim-clear-{}", row.name));
        let laid = sized_line(&mut driver, &row);
        driver.quit();
        let Some(caption) = laid.caption else {
            faults.push(format!("{}: no caption laid", row.name));
            continue;
        };
        if laid.lines.is_empty() {
            faults.push(format!("{}: no line of the dimension laid", row.name));
        }
        if laid.lines.iter().any(|line| crosses(&caption, line)) {
            faults.push(format!("{}: the caption at {:?} crosses a line of its dimension", row.name, caption.centre));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The longest line of a dimension: the line it measures along, not an arrow or a line out to the geometry.
fn dimension_line(lines: &[ScreenSegment]) -> Option<ScreenSegment> {
    let length = |s: &ScreenSegment| s.from.distance(s.to);
    lines.iter().copied().max_by(|a, b| length(a).total_cmp(&length(b)))
}

#[test]
fn the_caption_of_a_level_dimension_stands_on_the_far_side_of_its_line_from_the_geometry() {
    let rows = [
        Sized {
            name: "led above",
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 40.0, y: 0.0 },
            label: Point2 { x: 20.0, y: 10.0 },
        },
        Sized {
            name: "led below",
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 40.0, y: 0.0 },
            label: Point2 { x: 20.0, y: -10.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = empty_sketch(&format!("dim-side-{}", row.name));
        let laid = sized_line(&mut driver, &row);
        driver.quit();
        let Some(caption) = laid.caption else {
            faults.push(format!("{}: no caption laid", row.name));
            continue;
        };
        let Some(line) = dimension_line(&laid.lines) else {
            faults.push(format!("{}: no line of the dimension laid", row.name));
            continue;
        };
        // the screen's y runs down: above is less
        let line_y = f64::midpoint(line.from.y, line.to.y);
        let above = caption.centre.y < line_y;
        if above != (row.label.y > 0.0) {
            faults.push(format!(
                "{}: the caption at y {:.1} against its line at {line_y:.1}",
                row.name, caption.centre.y
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
