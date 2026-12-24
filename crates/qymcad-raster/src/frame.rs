//! THE RENDERER CONTRACT: what a frame of the 3D view is drawn from and what drawing it answers. The one job owned
//! here is "name every input of a frame", so the CPU renderer and the graphics card take the same value and their
//! pictures can be compared.

use qymcad_scene::{BlockStats, EdgeKey, Scene, SegmentBudget};
use qymcad_scheme::Palette;
use qymcad_settings::{FaceShading, GhostAlpha};
use qymcad_view::Camera;

use crate::{Lettering, OverlayList, Picture, PictureRefused, PixelSize};

/// Everything one frame of the 3D view is drawn from.
#[derive(Clone, Copy)]
pub struct FrameInput<'a> {
    /// What is shown.
    pub scene: &'a Scene,
    /// The camera: all of the projection, the depth and the facing of faces.
    pub camera: &'a Camera,
    /// What is drawn over the scene.
    pub overlays: &'a OverlayList,
    /// The colours.
    pub palette: &'a Palette,
    /// The floor and the canvas under the scene.
    pub floor: FloorLook,
    /// How bodies are lit and how ghosts show.
    pub faces: FaceLook,
    /// Which edges are drawn.
    pub edges: EdgeLook<'a>,
    /// The pixels of the frame: the camera's viewport, in logical points, is laid over them. Of the viewport's
    /// shape, or the picture is stretched.
    pub pixels: PixelSize,
    /// The door that letters the captions of the overlays.
    pub letters: &'a dyn Lettering,
}

/// The floor and the canvas under the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FloorLook {
    /// Whether the grid and the world axes lie under the model.
    pub grid: Grid,
    /// What lies under everything.
    pub canvas: Canvas,
}

impl FloorLook {
    /// The view as a person works in it: the grid on the viewport's own background.
    pub const VIEW: FloorLook = FloorLook { grid: Grid::Shown, canvas: Canvas::Viewport };
}

/// Whether the floor's grid is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grid {
    /// The grid of the plane Z = 0 and the world axes, behind every body.
    Shown,
    /// No grid: a thumbnail, a picture of the bodies alone.
    Hidden,
}

/// What lies under everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Canvas {
    /// The background of the viewport.
    Viewport,
    /// The background of a component's thumbnail.
    Thumbnail,
    /// Nothing: the picture is laid over something else by its taker.
    Clear,
}

/// How bodies are lit and how ghosts show: the view's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceLook {
    /// Smooth or flat light over a face.
    pub shading: FaceShading,
    /// How much of a ghost covers what stands behind it.
    pub ghost: GhostAlpha,
}

/// Which edges of the bodies a frame draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeLook<'a> {
    /// None.
    Off,
    /// Every picked edge, then the others while the budget lasts ([`qymcad_scene::edge_budget`]).
    On {
        /// The picked edges: always drawn, in the colour of the selection.
        picked: &'a [EdgeKey],
        /// How many segments a frame may draw.
        budget: SegmentBudget,
    },
}

/// What drawing a frame answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrawResult {
    /// The frame was drawn.
    Drawn(DrawStats),
    /// It was not.
    Refused(PictureRefused),
}

/// What a frame drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DrawStats {
    /// Triangles drawn in the solid pass, the caps of the section among them.
    pub solid: u32,
    /// Triangles drawn in the see-through pass.
    pub ghosts: u32,
    /// Edges drawn.
    pub edges: u32,
    /// Edges the budget left out.
    pub edges_left_out: u32,
    /// Overlays drawn.
    pub overlays: u32,
    /// What the blocks of the scene took ready-made or made again.
    pub blocks: BlockStats,
    /// How the floor of the frame was had.
    pub floor: FloorDrawn,
    /// What the graphics card was sent for the frame.
    pub card: CardWork,
}

/// What a frame sent the graphics card, and what it left for the frames after it; nothing for the processor's renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CardWork {
    /// The bytes of the geometry sent for the frame.
    pub sent: u64,
    /// The bytes of the geometry the scene shows and the card does not hold yet: the bodies they are of are missing
    /// from the picture, and the next frames bring them.
    pub waiting: u64,
    /// The calls the bodies were drawn by: the bodies of one shape are one call, wherever each stands.
    pub body_calls: u32,
    /// The straight pieces of the edges on the card: the edges of the bodies of one shape are there once.
    pub edge_pieces: u32,
}

/// How the floor of a frame was had: a view standing still draws the picture of its floor kept, and one moved works it
/// out again - the floor is a third of the work of a frame of an empty view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FloorDrawn {
    /// The floor is hidden.
    #[default]
    Hidden,
    /// The picture of the floor kept from an earlier frame of the same camera, pixels and colours.
    Kept,
    /// Worked out for this frame: a camera, a size or colours not seen among the last few, or the graphics card, which
    /// draws the floor in its shader every frame.
    Made,
}

/// THE RENDERER CONTRACT: the CPU renderer and the graphics card both draw a frame from a [`FrameInput`] and read the
/// picture back.
pub trait Renderer {
    /// Draws one frame.
    fn draw(&mut self, input: &FrameInput<'_>) -> DrawResult;

    /// The picture of the last frame drawn at `size`: the frame itself when it was drawn at that size, or the frame
    /// brought down by the one downscale rule when it was drawn at a whole multiple of it; `None` otherwise.
    fn read_back(&mut self, size: PixelSize) -> Option<Picture>;
}
