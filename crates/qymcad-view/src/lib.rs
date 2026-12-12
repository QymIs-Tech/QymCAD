//! The camera, the sheet and everything that moves them.
//!
//! - [`Camera`] owns all the projection math of the 3D view: [`Camera::project`], [`Camera::ray`],
//!   [`Camera::facing_triangle`] (the one back-face rule, which the graphics card mirrors in its culling),
//!   [`Camera::depth_ndc`] (the reversed depth), [`Camera::near`] (where a ray of the pick starts and where the raster
//!   and the card clip) and [`Camera::uniforms`], the numbers the graphics card projects with, made from the same math.
//!   Pick, the CPU raster, the graphics card and the highlight fills read these, so they cannot disagree.
//! - [`Sheet`] is the flat view of a sketch: sheet points to the screen and back, and [`Sheet::camera`], the camera
//!   that sees it square on, so the one renderer and the 3D pick draw and read the flat view too.
//! - [`ViewState`] holds what is shown ([`View`]), the views put aside, the turn in progress and the gesture state;
//!   [`ViewState::apply`] is THE door for a [`CameraChange`], and [`ViewState::tick`] spreads a turn over time.
//! - [`StandardView`] and [`orbit_of`] are the named table of standard views; the home view is one of its corners.
//! - [`viewcube_zones`] are the 26 zones of the view cube, each mapped to its standard view, and
//!   [`viewcube_zone_at`] finds the zone under the pointer from the same polygons the cube is drawn with.
//! - [`nav_table`] is the table of mouse layouts (gesture -> action), [`nav_action`] reads a frame's pointer against
//!   it, and [`GestureState`] holds the pivot, the grip and the latches of a gesture in progress.
//!
//! Screen coordinates are this crate's own [`ScreenPoint`], `f64` logical points with y down; the window converts
//! them at its edge. No egui, no document: the scene's extent and the point under the pointer come in as values.

mod arrow;
mod camera;
mod cube;
mod gesture;
mod gpu;
mod moves;
mod nav;
mod screen;
mod sheet;
mod standard;
mod state;

pub use arrow::{ArrowAt, ScreenArrow};
pub use camera::{Basis, Camera, Facing, Lens, Orbit, Projected, Projection, Ray, SceneExtent, scene_extent};
pub use cube::{Caption, CubeLayout, ViewCubeZone, ZoneKind, viewcube_zone_at, viewcube_zones};
pub use gesture::{
    Began, Drag, GestureState, GestureZoom, Over, PointerInput, nav_action, sheet_action, sheet_rows, zoom_steps,
};
pub use gpu::{CameraUniforms, GpuDepth, GpuLens, GpuVec4};
pub use nav::{
    BareClick, Button, ButtonSet, Gesture, Latch, MiddleClick, ModSet, Modifier, NavAction, NavRow, NavTable, Press,
    Sideways, Start, Wheel, nav_table,
};
pub use screen::{Depth, Scale, ScreenPoint, ScreenRect, ScreenVec};
pub use sheet::{Sheet, SheetTurn};
pub use standard::{CubeEdge, Octant, StandardView, orbit_of, orbit_towards};
pub use state::{
    Applied, CameraChange, FirstFraming, KeepReason, KeptView, OrbitCentre, Repaint, SHEET_MARGIN, SHEET_OPEN_SCALE,
    SPACE_MARGIN, TURN_TIME, Turning, View, ViewArea, ViewState, ZoomHold, ZoomPlaces, ZoomSteps, projection_of,
    zoom_anchor,
};
