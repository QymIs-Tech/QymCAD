//! THE PICTURE OF A VIEW AND THE THUMBNAIL OF A PART: the two doors that make a picture of the 3D view, used by the
//! report's screenshot, the help pictures, the checks and the thumbnail kept in a part file. The one job owned here:
//! draw a frame bigger than asked and bring it down by the one downscale rule.

use qymcad_math::{Box3, Point3};
use qymcad_scene::{BoundsOf, Scene, scene_bounds};
use qymcad_scheme::Palette;
use qymcad_settings::{FaceShading, GhostAlpha};
use qymcad_view::{
    Camera, CameraChange, Projection, SPACE_MARGIN, Scale, ScreenPoint, ScreenRect, StandardView, View, ViewState,
    orbit_of, scene_extent,
};

use crate::picture::MAX_PIXELS;
use crate::{
    Canvas, CpuRenderer, DrawResult, EdgeLook, FaceLook, Factor, FloorLook, FrameInput, Grid, NoLetters, OverlayList,
    Picture, PictureRefused, PixelSize, Renderer,
};

/// A picture is drawn this many times larger on each side and brought down: the edges of faces and of lines come out
/// smooth. Twice, as the help pictures always were; four times cost four times as long and showed no difference.
const SUPERSAMPLE: u32 = 2;

/// THE PICTURE OF A VIEW: `input` drawn by `renderer` at `size`, twice as large on each side and brought down by the
/// one downscale rule when that fits within a picture's limit.
///
/// # Errors
/// What the renderer refused, or [`PictureRefused::NotDrawn`] when it cannot read the frame back.
pub fn picture_of_view(
    renderer: &mut dyn Renderer,
    input: &FrameInput<'_>,
    size: PixelSize,
) -> Result<Picture, PictureRefused> {
    size.checked()?;
    let factor = Factor::new(SUPERSAMPLE).filter(|f| size.times(*f).pixels() <= MAX_PIXELS).unwrap_or(Factor::ONE);
    let frame = FrameInput { pixels: size.times(factor), ..*input };
    match renderer.draw(&frame) {
        DrawResult::Refused(refused) => Err(refused),
        DrawResult::Drawn(_) => renderer.read_back(size).ok_or(PictureRefused::NotDrawn { size }),
    }
}

/// THE WHOLE SCENE as the 3D view frames it: the box of everything `scene` shows; none for an empty scene.
#[must_use]
pub fn whole_scene(scene: &Scene) -> Option<Box3> {
    scene_bounds(scene, BoundsOf::All).map(Box3::Spanned)
}

/// THE CAMERA CHANGE that frames the whole scene with the margin of the 3D view: the first framing of a model, the
/// command that shows everything, the thumbnail; none for an empty scene.
#[must_use]
pub fn fit_whole(scene: &Scene) -> Option<CameraChange> {
    let framed = scene_bounds(scene, BoundsOf::Framed).map(Box3::Spanned);
    framed.map(|bounds| CameraChange::Fit { bounds, margin: SPACE_MARGIN, most: None })
}

/// THE THUMBNAIL of what `scene` shows: the home view of the program, orthographic, framed on the whole scene, on the
/// thumbnail's background, without the floor, the edges or any overlay. The same renderer and the same camera as the
/// view, so a thumbnail looks like the part a person saw.
///
/// # Errors
/// [`PictureRefused::NothingShown`] for a scene with nothing to frame, and the refusals of [`picture_of_view`].
pub fn thumbnail(
    renderer: &mut CpuRenderer,
    scene: &Scene,
    palette: &Palette,
    size: PixelSize,
) -> Result<Picture, PictureRefused> {
    size.checked()?;
    let whole = whole_scene(scene).ok_or(PictureRefused::NothingShown)?;
    let viewport = ScreenRect {
        min: ScreenPoint { x: 0.0, y: 0.0 },
        max: ScreenPoint { x: f64::from(size.width), y: f64::from(size.height) },
    };
    let start = Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit: orbit_of(StandardView::Home),
        target: whole.centre().unwrap_or(Point3::ORIGIN),
        scale: Scale::px_per_mm(1.0),
        framed_at: Scale::px_per_mm(1.0),
        projection: Projection::Ortho,
        viewport,
        scene: scene_extent(whole),
    };
    let mut state = ViewState::new(View::Space(start));
    if let Some(fit) = fit_whole(scene) {
        let _framed = state.apply(fit);
    }
    let camera = state.camera().copied().unwrap_or(start);
    let overlays = OverlayList::new();
    let input = FrameInput {
        scene,
        camera: &camera,
        overlays: &overlays,
        palette,
        floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Thumbnail },
        faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
        edges: EdgeLook::Off,
        pixels: size,
        letters: &NoLetters,
    };
    picture_of_view(renderer, &input, size)
}
