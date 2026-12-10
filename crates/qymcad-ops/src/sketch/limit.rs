//! The largest size a set of corners takes ([`corner_limit`]): what the field of a fillet or a chamfer is capped at
//! before the value is typed. The one job owned here; the answer is read off the write itself, run on a scratch copy
//! of the document, so the field's limit is exactly where Apply starts to refuse: a corner the size does not fit, two
//! corners that spend the same line from both ends (rounding every corner of a rectangle takes half its short side),
//! a size past the spec of the field.

use qymcad_doc::{DocView, ValueInput};

use super::corner::{Corner, corner, corners_where_many_end};
use super::sizes::corner_size;
use crate::scratch::on_scratch;
use crate::{CornerCut, CornerSet, CornerTool, Operation, SketchOp};

/// The largest size a corner set takes, in the units of the size its tool leads with: the radius, the chord or the
/// arc length of a rounding, the cut of an equal bevel, the first leg of a bevel (its second leg or its angle kept as
/// given).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerLimit {
    /// The largest value that cuts every corner of the set; any value above it is refused.
    pub most: f64,
}

/// The first size tried, in mm: the middle of the sizes a person types at a sketch's corners.
const FIRST_TRY: f64 = 1.0;

/// The smallest size looked for, in mm: under it a set takes nothing that could be drawn.
const SMALLEST: f64 = 1e-6;

/// How many halvings the search of the limit takes after the bracket is found: 60 halve any bracket below the
/// resolution of a double, so the answer is the last size that cuts to the last bit worth typing.
const HALVINGS: u32 = 60;

/// THE LARGEST SIZE the corners `cut` names take, its tool's leading size varied and every other value kept: `None`
/// where no size cuts them (two curves that make no corner, a set the other values of the tool already refuse).
/// Every size is judged by the write of the cut on a scratch copy of the document, the check and Apply's own.
#[must_use]
pub fn corner_limit(view: DocView<'_>, cut: &CornerCut) -> Option<CornerLimit> {
    if let CornerSet::Vertex(point) = cut.corners
        && let Some(sketch) = view.sketch(cut.sketch)
    {
        let many = corners_where_many_end(sketch, point);
        if !many.is_empty() {
            return tightest(view, cut, &many);
        }
    }
    searched(view, cut)
}

/// THE LIMIT OF A POINT WHERE MORE THAN TWO CURVES END: the tightest of the corners every two of them make there, each
/// bounded as the pair it is. The point alone names none of them, so the field asking a size there is bounded by the
/// one that refuses first (released: a point of two squares meeting is bounded by the tightest of its corners).
fn tightest(view: DocView<'_>, cut: &CornerCut, corners: &[Corner]) -> Option<CornerLimit> {
    let sketch = view.sketch(cut.sketch)?;
    let near = sketch.points.get(corners.first()?.point)?.at;
    corners
        .iter()
        .filter_map(|c| {
            let pair = CornerSet::Pair { first: c.first, second: c.second, near };
            searched(view, &CornerCut { sketch: cut.sketch, corners: pair, tool: cut.tool.clone() })
        })
        .min_by(|a, b| a.most.total_cmp(&b.most))
}

/// The largest size the corners `cut` names take, by the search of the write ([`corner_limit`]).
fn searched(view: DocView<'_>, cut: &CornerCut) -> Option<CornerLimit> {
    let fits = |size: f64| cuts(view, cut, size);
    let mut low = FIRST_TRY;
    while !fits(low) {
        low /= 2.0;
        if low < SMALLEST {
            return None;
        }
    }
    let mut high = low * 2.0;
    while fits(high) {
        low = high;
        high *= 2.0;
        if !high.is_finite() {
            return Some(CornerLimit { most: low });
        }
    }
    for _ in 0..HALVINGS {
        let middle = f64::midpoint(low, high);
        if middle <= low || middle >= high {
            break;
        }
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(CornerLimit { most: low })
}

/// Whether the corners of `cut` take its leading size at `size`: its tool judged, then its write run on a scratch copy.
fn cuts(view: DocView<'_>, cut: &CornerCut, size: f64) -> bool {
    let tool = leading(&cut.tool, ValueInput::Literal(size));
    let Ok(sized) = corner_size(&super::check::Unworked::of(view), &tool) else { return false };
    let asked = CornerCut { sketch: cut.sketch, corners: cut.corners.clone(), tool };
    let name = SketchOp::Corner(asked.clone()).name(&view);
    on_scratch(view, name, &mut |edit| corner(edit, &asked, sized).map(drop)).is_none()
}

/// The tool with its leading size given as `size`.
fn leading(tool: &CornerTool, size: ValueInput) -> CornerTool {
    match tool {
        CornerTool::Fillet { .. } => CornerTool::Fillet { radius: size },
        CornerTool::FilletChord { .. } => CornerTool::FilletChord { chord: size },
        CornerTool::FilletArc { .. } => CornerTool::FilletArc { length: size },
        CornerTool::ChamferEqual { .. } => CornerTool::ChamferEqual { cut: size },
        CornerTool::Chamfer { second, .. } => CornerTool::Chamfer { first: size, second: second.clone() },
        CornerTool::FilletTwo { second, .. } => CornerTool::FilletTwo { first: size, second: second.clone() },
        CornerTool::ChamferAngle { angle, .. } => CornerTool::ChamferAngle { leg: size, angle: angle.clone() },
    }
}
