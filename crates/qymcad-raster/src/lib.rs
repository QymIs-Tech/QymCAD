//! The picture of the 3D view on the processor, and the contract every renderer draws through.
//!
//! - [`Renderer`]: THE door that draws a frame of the 3D view, `draw(&FrameInput) -> DrawResult` and
//!   `read_back(size) -> Option<Picture>`. The CPU renderer here and the graphics card's renderer both implement it
//!   and take the same [`FrameInput`]: the scene, the camera, the overlays, the palette, the floor, the light and
//!   the ghosts, the edges, the pixels, the lettering of captions.
//! - [`CpuRenderer`]: the frame drawn on the processor. It reads the scene through the blocks the card takes
//!   ([`qymcad_scene::gpu_blocks`]: the same vertices, normals, looks and section caps), projects with the camera's
//!   one projection and its REVERSED depth, culls by the camera's one back-face rule
//!   ([`qymcad_view::Camera::facing_triangle`], the rule the pick keeps surfaces by), lays the floor behind every
//!   body, draws the edges within their budget ([`qymcad_scene::edge_budget`]), the ghosts as ONE pane, then the
//!   overlays, in bands of rows spread through [`qymcad_threads::ThreadBudget::map`]; it starts no thread of its own.
//! - [`OverlayList`], [`Overlay`]: the display list a tool or a workbench hands over: lines in the world, on an item,
//!   on a sheet or on the screen; fills of named faces of an item; fills of the region of a contour of a sketch;
//!   glyphs; captions as phrases, lettered by the
//!   interface ([`Lettering`]); layouts drawn from the value the pick hits ([`DrawLayout`]). A colour is a meaning
//!   ([`OverlayRole`]) mapped to the palette by [`role_colour`] alone.
//! - [`lay_overlays`]: THE LAYOUT of a display list for a camera, a scene and a palette, into marks in logical points
//!   ([`LaidMark`]) that keep whether a body hides them. The CPU renderer draws from it, the graphics card draws its
//!   marks a body may hide from it, and the window paints the same marks with its toolkit.
//! - [`VIEW_NUMBERS`]: the numbers of the floor, of the shading and of the lines both renderers draw with.
//! - [`PixelGrid`]: the pixels of a picture over the camera's viewport, so both renderers put a laid mark on the same
//!   pixel.
//! - [`Picture`]: pixels of a size, premultiplied; [`Picture::png`] and [`Picture::from_png`]; THE ONE downscale rule
//!   [`Picture::downscale`] (linear light, premultiplied).
//! - [`picture_of_view`]: a picture of a frame, drawn twice as large and brought down. [`framed_picture`]: a scene
//!   framed
//!   whole from a standard view, with its marks; [`thumbnail`] is its home view, for the thumbnail of a part.
//! - [`Lights`]: the two lights carried with the camera, the light of a face the card mirrors.
//!
//! Nothing here changes what it is given: every door takes its inputs by `&` and answers a value. No egui, no wgpu.

mod band;
mod cpu;
mod floor;
mod frame;
mod grid;
mod ink;
mod laid;
mod light;
mod lit;
mod marks;
mod model;
mod numbers;
mod overlay;
mod overlay_marks;
mod picture;
mod prepare;
mod refused;
mod veil;
mod view;

pub use cpu::CpuRenderer;
pub use frame::{
    Canvas, CardWork, DrawResult, DrawStats, EdgeLook, FaceLook, FloorDrawn, FloorLook, FrameInput, Grid, Renderer,
};
pub use grid::PixelGrid;
pub use laid::{
    DiscShape, LaidMark, LaidOverlays, LayAsk, MarkDash, MarkDisc, MarkFill, MarkLine, MarkPoint, MarkText, MarksAsked,
    lay_overlays,
};
pub use light::{Lights, role_colour};
pub use lit::{PaintLit, light_whole};
pub use model::{ModelAsk, ModelEnd, ModelPiece, PieceLook, model_pieces};
pub use numbers::{DepthNumbers, FloorNumbers, LineNumbers, ShadeNumbers, VIEW_NUMBERS, ViewNumbers};
pub use overlay::{
    Anchor, CONSTRUCTION_DASH, Cover, CrossLook, Dash, DrawLayout, GlyphPiece, GlyphShape, HeldList, HeldOf, KeptList,
    LetterAsk, Lettered, Lettering, Letters, NoLetters, OverDepth, Overlay, OverlayList, OverlayRole, RegionFill, Rise,
    RisenCurve, SmoothLine, SmoothPiece, Space, Stroke, VeilLook, both_ways, box_veil, free_words, plane_sheet,
};
pub use picture::{Counted, Factor, MAX_PIXELS, Picture, PixelAt, PixelSize, Rgba8};
pub use refused::{CardTrouble, PictureRefused};
pub use veil::mesh_veil;
pub use view::{FramedPicture, Framing, fit_whole, framed_picture, picture_of_view, thumbnail, whole_scene};
