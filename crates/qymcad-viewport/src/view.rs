//! What one frame of the 3D area is drawn and read from. The one job owned here: name every input of the area as one
//! read-only value, so the frame of the program hands it over whole and the area holds nothing of the document.

use qymcad_doc::{Id, SketchRec};
use qymcad_pick::{Hit, HitLayout, SheetScene, Wants};
use qymcad_raster::{EdgeLook, FaceLook, FloorLook, OverlayList};
use qymcad_scene::Scene;
use qymcad_scheme::Palette;
use qymcad_settings::ViewportSettings;
use qymcad_view::{ScreenPoint, ScreenRect, View};
use qymcad_words::Words;

use crate::SheetSnap;

/// Everything one frame of the 3D area reads. Read-only: the area answers events and changes nothing it is given.
#[derive(Clone, Copy)]
pub struct ViewportView<'a> {
    /// What is shown: the 3D view or the sheet of the open sketch. Its rectangle is replaced by the area's own; a
    /// change of size is answered as a `CameraChange::Resize`.
    pub view: &'a View,
    /// What is shown in the 3D view: the one scene the drawing draws and the pick reads.
    pub scene: &'a Scene,
    /// The open sketch as its sheet shows it, for the pick of the flat view; `None` in the 3D view.
    pub sheet: Option<SheetScene<'a>>,
    /// The sketch open for editing: in the 3D view an empty click of a tool that takes places of the sheet (a drawing
    /// tool) lands on its plane, where the line of sight meets it.
    pub open_sketch: Option<Id<SketchRec>>,
    /// How a face is taken: the nearest seen from its front, or through the near faces (the setting of the Part while a
    /// tool waits for a face).
    pub faces: qymcad_pick::space::FacesSeen,
    /// The step of "Select other" its keys asked last.
    pub other: crate::other::OtherAsked,
    /// How the cursor snaps on the sheet while the tool in hand takes a place of the sheet (a drawing tool): a click
    /// then takes the place snapped to, and the same place lights. `None` in the 3D view and where nothing snaps.
    pub snap: Option<&'a SheetSnap<'a>>,
    /// The layouts drawn over the 3D view that the pick hits from the same value: the handles of the tool in hand
    /// ([`crate::ToolHandles`]), the badges of joints, the rings of a gizmo.
    pub layouts: &'a [&'a dyn HitLayout],
    /// What a click takes: the wish of the tool in hand, or of the arrow with nothing in hand.
    pub wants: &'a Wants,
    /// What a bare press of the left button on the sheet takes to drag, of what the click takes.
    pub grips: Grips<'a>,
    /// What is drawn over the scene: the producer's lists ([`crate::scene_overlays`], [`crate::picked_overlays`],
    /// [`crate::tool_overlays`]) in their order. What the pointer is over is added by the area itself.
    pub overlays: &'a OverlayList,
    /// The settings of the view: the mouse layout, where the wheel zooms, what a turn is about, the pick radii, the
    /// size of the cube.
    pub settings: &'a ViewportSettings,
    /// The middle of the part being edited on the screen while a command is open: the wheel holds it still there when
    /// the settings ask so.
    pub part_centre: Option<ScreenPoint>,
    /// The part of the view no panel lies over (a bar of tools seen through or set over the view): the cube stands in
    /// its corner and is clicked there, not under the bar, as in the released program.
    pub clear: ScreenRect,
    /// The clear part the view state holds now ([`qymcad_view::ViewState::clear`]): told again when it differs.
    pub room: Option<ScreenRect>,
    /// Whether the view of the document still waits to be framed on its first model.
    pub framing: qymcad_view::FirstFraming,
    /// How the frame looks.
    pub look: ViewLook<'a>,
}

/// How a frame of the 3D area looks.
#[derive(Clone, Copy)]
pub struct ViewLook<'a> {
    /// The colours.
    pub palette: &'a Palette,
    /// The words of the captions and of the cube.
    pub words: &'a Words,
    /// The floor and the canvas under the scene.
    pub floor: FloorLook,
    /// How bodies are lit and how ghosts show.
    pub faces: FaceLook,
    /// Which edges are drawn.
    pub edges: EdgeLook<'a>,
    /// How the picture is drawn while the view moves.
    pub moving: MovingPicture,
}

/// How the picture of the view is drawn while the person turns, pans or zooms it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovingPicture {
    /// At full resolution: the graphics card draws a frame in time.
    Full,
    /// At half resolution, full again at rest: the processor's raster keeps up with the hand, as the released view
    /// drew a moving frame at half (`quality = 0.5` while `view_dragging`).
    Half,
}

/// WHAT A BARE PRESS OF THE LEFT BUTTON ON THE SHEET TAKES TO DRAG, of the things the click takes. A press on a thing
/// it does not take moves the sheet, as a press on nothing outside the open sketch's own box would: the released sketch
/// panned on a left drag that took nothing (a curve not selected, a point a drag does not lead).
#[derive(Clone, Copy)]
pub enum Grips<'a> {
    /// Everything the click takes: the tool in hand takes its drags.
    Wanted,
    /// Only what the test answers true for.
    Only(&'a dyn Fn(&Hit) -> bool),
}

impl Grips<'_> {
    /// Whether the press takes `hit`.
    #[must_use]
    pub fn take(&self, hit: &Hit) -> bool {
        match self {
            Grips::Wanted => true,
            Grips::Only(test) => test(hit),
        }
    }
}
