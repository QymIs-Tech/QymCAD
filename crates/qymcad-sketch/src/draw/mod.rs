//! The drawing tools of a sketch: point, line (a chain, laying ties as it goes), rectangle (two corners,
//! centre, three points), circle (centre and radius, two points, three points, tangent to two curves), arc
//! (centre-start-end, three points, tangent from an end), polygon (inscribed, circumscribed, by a side), slot,
//! ellipse, spline, text and note, the construction switch, the snaps every drawing tool shares (endpoint, on a
//! curve, centre, axes, origin, midpoint, grid, crossings, quadrants, tangent touch, the grey edges of a face
//! projected on the fly), and the box of the sizes of a shape laid or reopened.
//!
//! The one job owned here: the tools that lay new geometry and edit its sizes, each a spec plus hooks that build a
//! [`qymcad_ops::SketchOp`] request, or a value set on what the shape keeps.

mod arc_place;
mod contracts;
mod figures;
mod frame;
mod kind;
mod point;
mod rect;
mod round;
mod sizes;
mod snap;
mod spline;
mod text;

use std::sync::Arc;

use qymcad_tool::Tool;

use self::figures::{EllipseRule, PolygonRule, SlotRule};
use self::frame::{DrawKinds, Drawer};
use self::kind::ConstructionTool;
use self::point::{LineRule, PointRule};
use self::rect::RectRule;
use self::round::{ArcRule, CircleRule};
use self::spline::SplineRule;
use self::text::TextRule;
use crate::ToolGroup;
use qymcad_tool::kit::KitFault;

/// The drawing tools and their contracts.
///
/// # Errors
///
/// The first name of the group that is no code or article: every name is a literal of this crate, so the fault is
/// the program's, said when the workbench is listed.
pub(crate) fn tools() -> Result<ToolGroup, KitFault> {
    let kinds = DrawKinds::new()?;
    let tools: Vec<Arc<dyn Tool>> = vec![
        Arc::new(Drawer::new(PointRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(LineRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(RectRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(CircleRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(ArcRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(PolygonRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(SlotRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(EllipseRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(SplineRule::new(kinds.clone())?)),
        Arc::new(Drawer::new(TextRule::new(kinds)?)),
        Arc::new(ConstructionTool::new()?),
    ];
    Ok(ToolGroup { tools, contracts: contracts::contracts()?, ..ToolGroup::default() })
}
