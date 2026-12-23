//! What is under the pointer: the one door that answers it for the hover, the click, the drag and the box alike.
//!
//! - [`Reach`] and [`ReachTable`]: how far from a thing the pointer still takes it, by the role of the thing and the
//!   person's [`PickPrecision`]. The only radii of the program; hit code names a role, never a number.
//! - [`Wants`]: what the tool in hand (or the arrow with nothing in hand) takes, declared by the tool as
//!   [`WantKind`]s. It also answers the selection's question [`Accepts`] for the hand-over of what was selected before
//!   the tool was taken.
//! - [`Hit`]: what was found, as data only. A quadrant of a circle or the middle of a line is a description
//!   ([`SketchHit::Quadrant`], [`SketchHit::Midpoint`]) the tool turns into a point inside its own edit; picking has no
//!   way to write the document. [`Hit::picked`] gives the selection's [`Picked`] where the hit is a record. A row of
//!   the tree ([`Hit::Row`]) and a click on empty ground ([`Hit::Place`], wished for as [`PlaceKind`]) are hits too, so
//!   a tool takes every pick through one type.
//! - [`pick_sheet`]: the hit on the sheet of a sketch, over a [`SheetScene`] (the shown items of the sketch, the
//!   sheet, the layouts drawn over it). [`Hover::on_sheet`] is the same call, so what lights is what a click takes.
//! - [`snap_sheet`]: where the cursor snaps while drawing, as [`Snapped`] with a named [`SnapKind`];
//!   [`Snapped::hit`] is the hit a drawing tool takes there, a crossing of two curves ([`SketchHit::Crossing`]) and a
//!   node of the grid ([`SketchHit::GridNode`]) among them.
//! - [`in_box_sheet`]: what a box drawn on the sheet takes, by its [`BoxRule`].
//! - [`HitLayout`]: handles, glyphs and dimension captions as one value the drawing paints and the pick hits, so a
//!   thing is taken where it is seen and a thing not shown is not taken. The builders: [`LinearDimension`],
//!   [`PointLineDimension`], [`EdgeDistanceDimension`], [`CurveDistanceDimension`] ([`DimensionLayout`]),
//!   [`RadialDimension`] ([`RadialLayout`]), [`AngleDimension`] ([`AngleLayout`]), [`ArcLengthDimension`]
//!   ([`ArcLengthLayout`]), each with the [`ArrowHead`]s of its arrows, [`SplineHandles`]
//!   ([`HandleLayout`]) and [`ConstraintBadges`] ([`BadgeLayout`]).
//! - [`centre_lines`]: the centre lines of the circles, drawn and snapped to from one list.
//! - [`space`]: the hit in the 3D view ([`space::pick_space`], [`Hover::in_space`]) and the box there
//!   ([`space::in_box`]), over the one scene.
//!
//! [`PickPrecision`]: qymcad_settings::PickPrecision
//! [`Accepts`]: qymcad_select::Accepts
//! [`Picked`]: qymcad_select::Picked

mod angle;
mod arc_length;
mod badges;
mod boxes;
mod dimension;
mod guides;
mod handles;
mod hit;
mod layout;
mod radial;
mod reach;
mod reference;
mod rims;
mod screen;
mod sheet;
mod snap;
mod touch;
mod wants;

pub mod space;

pub use angle::{AngleDimension, AngleLayout, AngleLines, AngleRays, AngleSide, AngleSides};
pub use arc_length::{ArcLengthDimension, ArcLengthLayout};
pub use badges::{
    BadgeAnchor, BadgeGlyph, BadgeLayout, BadgeRow, BadgeStanding, ConstraintBadges, PlacedBadge, ShowConstraints,
};
pub use boxes::{BoxRule, ScreenBox, in_box_sheet};
pub use dimension::{
    CaptionSize, CurveDistanceDimension, DimensionLayout, EdgeDistanceDimension, EdgeEndAt, LinearDimension,
    PointLineDimension, TextTurn,
};
pub use guides::{CentreLine, CentreWay, centre_lines, centre_lines_of};
pub use handles::{HandleLayout, SplineHandle, SplineHandles};
pub use hit::{AxisRef, EmptyPlace, Hit, Hover, PlaneRef, PointerAt, QuadrantSide, SheetAxis, SketchHit};
pub use layout::{
    DimensionOf, ElementId, ElementList, ElementRole, HandleKind, HitLayout, HitShape, LabelBox, LayoutElement,
    LayoutId, Showing,
};
pub use radial::{RadialDimension, RadialLayout};
pub use reach::{Px, Reach, ReachTable};
pub use reference::{ReferencePoint, SheetReference};
pub use screen::{ArrowHead, ScreenSegment};
pub use sheet::{
    PointRole, SheetContour, SheetCurve, SheetPoint, SheetScene, SheetSketch, SheetText, pick_over_sheet, pick_sheet,
};
pub use snap::{CrossedWith, Inference, SnapAsk, SnapKind, SnapSettings, Snapped, Ties, snap_sheet};
pub use wants::{PickScope, PlaceKind, SketchKind, WantKind, Wants};
