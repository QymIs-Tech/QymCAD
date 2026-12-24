//! The 3D area of the window: the only place a pointer and its keys over the view become typed events, and the place
//! the frame of the view is drawn.
//!
//! - [`viewport_frame`]: one frame of the area. It reads the pointer of the toolkit's frame, matches it against the
//!   mouse layout the settings name ([`qymcad_view::nav_table`], with the latches of [`GestureState`]) and answers
//!   [`ViewportEvent`]s: a [`CameraChange`] for every movement of the view, the [`Hover`] when what is under the
//!   pointer changes, a [`ClickAt`], a [`DragAt`] of a handle or of a part taken, a [`BoxDone`] with what a window or a
//!   crossing box took, the right-button menu. It never changes the document, the selection or the tool in hand: the
//!   frame of the program routes the events (a click to the tool in hand, else to the selection).
//! - [`Picker`]: THE question "what is under the pointer" for the click, the hover, the menu and the box alike,
//!   through the one picker ([`qymcad_pick::space::pick_space`], [`qymcad_pick::pick_sheet`]) with the tool's wish; a
//!   click on nothing gives [`Hit::Place`] when the wish takes a place of that kind; on a sheet that snaps
//!   ([`SheetSnap`]) a drawing tool takes the place the cursor snapped to ([`qymcad_pick::snap_sheet`]).
//! - [`face_at`]: the point of the face the view shows under a point of the screen, none off the faces.
//! - [`point_under`]: the point of the model a turn turns about, a pan grabs, a zoom holds and a middle click looks at.
//! - [`FrameCanvas`], [`PictureCanvas`]: the frame drawn through the renderer contract ([`qymcad_raster::Renderer`],
//!   the processor's raster or the graphics card) and shown as a texture of the toolkit; what of the overlays the
//!   picture holds and what the window paints over it is said by [`OverlaysDrawn`].
//! - [`BakedLetters`]: the captions of a picture drawn off the window, in the person's words.
//! - [`SceneMarks`], [`hit_overlays`], [`picked_overlays`], [`tool_overlays`], [`ToolHandles`]: THE PRODUCER of
//!   the overlays of the view: the datums, the base planes and the sketches shown, what the pointer is over, what is
//!   selected, the inputs, the ghost, the preview and the handles of the tool in hand. A colour is a meaning
//!   ([`qymcad_raster::OverlayRole`]); the handles are one value drawn and hit. The marks of a sketch are drawn over
//!   the bodies, as the pick takes them; a thing of a sketch under the pointer in the 3D view lights the whole sketch;
//!   the region of a contour under the pointer on a sheet is filled, every fill of a region under the lines.
//!
//! [`GestureState`]: qymcad_view::GestureState
//! [`CameraChange`]: qymcad_view::CameraChange
//! [`Hover`]: qymcad_pick::Hover
//! [`Hit::Place`]: qymcad_pick::Hit::Place

mod canvas;
mod cube;
mod event;
mod frame;
mod ghost;
mod handles;
mod letters;
mod marks;
mod navigate;
mod other;
mod paint;
mod read;
mod sheet_grid;
mod sheet_pick;
mod tool;
mod under;
mod view;

pub use canvas::{FrameCanvas, OverlaysDrawn, Painted, PictureCanvas, PictureTexture, ReadBack};
pub use cube::cube_in;
pub use event::{BoxDone, ClickAt, ClickCount, DragAt, DragPhase, MenuAt, ScreenMove, ViewportEvent};
pub use frame::{ViewportHand, ViewportMemory, viewport_frame};
pub use handles::{TOOL_HANDLES, ToolHandles};
pub use letters::BakedLetters;
pub use marks::{
    Argue, BasePlanes, HitLight, KeptSheaves, MarksAsk, MarksView, PointsJudged, SceneMarks, carried_centre_lines,
    edges_lit, faces_lit, hit_overlays, middle_marks, painted_whole, picked_overlays, shown_selected, snap_overlays,
};
pub use other::{OtherAsked, OtherStep};
pub use sheet_grid::drawn_step;
pub use sheet_pick::{BodyEdges, sheet_sketch};
pub use tool::{HeldLit, ToolLit, body_previewed, held_painted, held_picks, items_of, preview_outline, tool_overlays};
pub use under::{Picker, SheetSnap, Under, face_at, point_under};
pub use view::{Grips, MovingPicture, ViewLook, ViewportView};
