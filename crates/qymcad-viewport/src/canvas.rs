//! The frame of the view drawn through the renderer contract and shown by the toolkit. The one job owned here: from a
//! [`FrameInput`] to a texture the area lays over its rectangle, whichever renderer draws it.
//!
//! The processor's raster draws the overlays into its picture, hidden where a body stands in front; the graphics card
//! draws the marks a body may hide against its own depth, and the window paints the marks drawn over everything over
//! its picture ([`OverlaysDrawn`]). Every painter draws the marks of the one layout
//! ([`qymcad_raster::lay_overlays`]). Captions are always lettered by the window, in its font and in the person's
//! words, so the picture never holds a word.

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use qymcad_raster::{
    DrawResult, EdgeLook, FaceLook, FloorLook, FrameInput, OverlayList, Picture, PictureRefused, PixelSize, Renderer,
};
use qymcad_scene::{EdgeKey, SceneKey, SegmentBudget};
use qymcad_scheme::Palette;
use qymcad_view::Camera;

/// Who draws the overlays of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverlaysDrawn {
    /// The renderer draws them into its picture, hidden where a body stands in front: the processor's raster.
    InPicture,
    /// The renderer draws the marks a body may hide, tested against its own depth; the window paints the marks drawn
    /// over everything over the picture: the graphics card.
    HiddenInPicture,
    /// The renderer draws the scene alone; the window paints every mark over the picture, those a body would hide
    /// over everything too.
    ByWindow,
}

/// What drawing a frame answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painted {
    /// The frame is drawn into this texture.
    Picture {
        /// The texture the area shows.
        texture: TextureId,
        /// Who draws the overlays.
        overlays: OverlaysDrawn,
    },
    /// The frame could not be drawn.
    Refused(PictureRefused),
}

/// A renderer seen by the area: it draws a frame and answers the texture that shows it.
pub trait FrameCanvas {
    /// Draws `input` and answers the texture of the toolkit that shows it.
    fn paint(&mut self, input: &FrameInput<'_>, ctx: &Context) -> Painted;
}

/// HOW THE PICTURE A RENDERER DREW BECOMES A TEXTURE OF THE TOOLKIT: read back and uploaded by any renderer
/// ([`ReadBack`]), or handed over where it lies by a card whose device the window shares.
pub trait PictureTexture<R> {
    /// The texture showing the picture of `pixels` that `renderer` drew last.
    ///
    /// # Errors
    /// The refusal of a picture that was not drawn or cannot be shown.
    fn texture(&mut self, renderer: &mut R, pixels: PixelSize, ctx: &Context) -> Result<TextureId, PictureRefused>;
}

/// The picture read back to the processor and uploaded as a texture of the toolkit.
#[derive(Default)]
pub struct ReadBack {
    texture: Option<TextureHandle>,
}

impl<R: Renderer> PictureTexture<R> for ReadBack {
    fn texture(&mut self, renderer: &mut R, pixels: PixelSize, ctx: &Context) -> Result<TextureId, PictureRefused> {
        let picture = renderer.read_back(pixels).ok_or(PictureRefused::NotDrawn { size: pixels })?;
        let image = image_of(&picture)?;
        if let Some(texture) = &mut self.texture {
            texture.set(image, TextureOptions::LINEAR);
            return Ok(texture.id());
        }
        let texture = ctx.load_texture("qymcad-viewport-frame", image, TextureOptions::LINEAR);
        let id = texture.id();
        self.texture = Some(texture);
        Ok(id)
    }
}

/// A canvas over any renderer of the contract: the frame drawn and shown as a texture of the toolkit, read back by
/// [`ReadBack`] unless another way is given ([`PictureCanvas::shown_by`]).
pub struct PictureCanvas<R: Renderer> {
    renderer: R,
    overlays: OverlaysDrawn,
    way: Box<dyn PictureTexture<R>>,
    shown: Option<Shown>,
}

/// The texture on the screen and what its picture was drawn from.
struct Shown {
    texture: TextureId,
    drawn: Drawn,
}

/// WHAT THE PICTURE IN THE TEXTURE WAS DRAWN FROM. The toolkit runs a frame on every move of the pointer; a frame whose
/// input is the one the picture was drawn from shows the texture it has. Measured on a block in the release build,
/// processor raster, 1400 x 900 window: a pointer move over the view cost 9.6 ms a frame drawing the picture again
/// and read back, 0.6 ms with the picture kept; the graphics card waited on its read-back in every such frame.
#[derive(Clone, Debug)]
struct Drawn {
    scene: SceneKey,
    camera: Camera,
    overlays: OverlayList,
    palette: Palette,
    floor: FloorLook,
    faces: FaceLook,
    edges: EdgesDrawn,
    pixels: PixelSize,
}

/// The edges a picture was drawn with, held past the frame.
#[derive(Clone, Debug)]
enum EdgesDrawn {
    Off,
    On { picked: Vec<EdgeKey>, budget: SegmentBudget },
}

impl Drawn {
    fn of(input: &FrameInput<'_>) -> Drawn {
        Drawn {
            scene: input.scene.key(),
            camera: *input.camera,
            overlays: input.overlays.clone(),
            palette: input.palette.clone(),
            floor: input.floor,
            faces: input.faces,
            edges: match input.edges {
                EdgeLook::Off => EdgesDrawn::Off,
                EdgeLook::On { picked, budget } => EdgesDrawn::On { picked: picked.to_vec(), budget },
            },
            pixels: input.pixels,
        }
    }

    /// Whether the picture drawn with these is the picture of `input`.
    fn stands_for(&self, input: &FrameInput<'_>) -> bool {
        let Drawn { scene, camera, overlays, palette, floor, faces, edges, pixels } = self;
        let same_edges = match (edges, input.edges) {
            (EdgesDrawn::Off, EdgeLook::Off) => true,
            (EdgesDrawn::On { picked, budget }, EdgeLook::On { picked: now, budget: allowed }) => {
                picked.as_slice() == now && *budget == allowed
            }
            (EdgesDrawn::Off, EdgeLook::On { .. }) | (EdgesDrawn::On { .. }, EdgeLook::Off) => false,
        };
        *scene == input.scene.key()
            && camera == input.camera
            && *pixels == input.pixels
            && *floor == input.floor
            && *faces == input.faces
            && same_edges
            && palette == input.palette
            && overlays == input.overlays
    }
}

impl<R: Renderer> PictureCanvas<R> {
    /// A canvas drawing with `renderer`, which draws the overlays as `overlays` says.
    #[must_use]
    pub fn new(renderer: R, overlays: OverlaysDrawn) -> PictureCanvas<R> {
        PictureCanvas { renderer, overlays, way: Box::new(ReadBack::default()), shown: None }
    }

    /// The canvas with its pictures made textures by `way`.
    #[must_use]
    pub fn shown_by(self, way: Box<dyn PictureTexture<R>>) -> PictureCanvas<R> {
        PictureCanvas { way, shown: None, ..self }
    }

    /// The renderer.
    #[must_use]
    pub fn renderer(&self) -> &R {
        &self.renderer
    }

    /// The renderer, to read a picture back from it.
    pub fn renderer_mut(&mut self) -> &mut R {
        &mut self.renderer
    }
}

impl<R: Renderer> FrameCanvas for PictureCanvas<R> {
    fn paint(&mut self, input: &FrameInput<'_>, ctx: &Context) -> Painted {
        if let Some(shown) = self.shown.as_ref().filter(|shown| shown.drawn.stands_for(input)) {
            return Painted::Picture { texture: shown.texture, overlays: self.overlays };
        }
        self.shown = None;
        let stats = match self.renderer.draw(input) {
            DrawResult::Drawn(stats) => stats,
            DrawResult::Refused(refused) => return Painted::Refused(refused),
        };
        let texture = match self.way.texture(&mut self.renderer, input.pixels, ctx) {
            Ok(texture) => texture,
            Err(refused) => return Painted::Refused(refused),
        };
        if stats.card.waiting > 0 {
            // a part of the scene is still on its way to the card: the picture is not that of the input yet, and the
            // next frame brings more of it
            ctx.request_repaint();
        } else {
            self.shown = Some(Shown { texture, drawn: Drawn::of(input) });
        }
        Painted::Picture { texture, overlays: self.overlays }
    }
}

/// THE PICTURE AS AN IMAGE OF THE TOOLKIT, its premultiplied pixels taken as they are. Not generic, so it is compiled
/// in this crate at its own optimisation, whichever crate draws through a [`PictureCanvas`]: the generic `paint` is
/// compiled in the window's crate, unoptimised in the test build, where turning the 620 000 pixels of an 897 x 692
/// view into bytes there took 80 to 100 ms of every frame that drew the picture again (6 ms drawing it).
fn image_of(picture: &Picture) -> Result<ColorImage, PictureRefused> {
    let size = picture.size();
    let counted = size.checked()?;
    let pixels = picture.pixels().iter().map(|p| egui::Color32::from_rgba_premultiplied(p.r, p.g, p.b, p.a)).collect();
    Ok(ColorImage::new([counted.width, counted.height], pixels))
}
