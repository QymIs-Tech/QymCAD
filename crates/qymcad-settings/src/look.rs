//! The sections of how the program looks and moves: appearance, the viewport, graphics, the update check.

use qymcad_home::ResourceId;
use qymcad_phrase::{Key, key};
use serde::{Deserialize, Serialize};

use crate::choice::{Choice, Toggle};

/// The scale of everything the interface draws. On a 4K screen the factory size is unreadably small, on a small
/// screen a large one eats the viewport: the person's choice. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UiScale(pub f64);

impl Default for UiScale {
    /// What the system decides: one.
    fn default() -> UiScale {
        UiScale(1.0)
    }
}

/// Whether folder icon themes are reloaded as their files change, for a person drawing a theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DevWatch {
    /// Not watched.
    #[default]
    Off,
    /// The themes listed in [`IconChoice::watched`] are reloaded on a change.
    On,
}

impl Toggle for DevWatch {
    const ON: DevWatch = DevWatch::On;
    const OFF: DevWatch = DevWatch::Off;
}

/// Which icon themes are used, in which order. The built-in default ends every cascade by construction of the
/// cascade itself, so it is never listed here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IconChoice {
    /// The active themes, the first asked first.
    pub active: Vec<ResourceId>,
    /// Installed themes the person switched off.
    pub inactive: Vec<ResourceId>,
    /// Folder themes reloaded as they change, while [`IconChoice::watch`] is on.
    pub watched: Vec<ResourceId>,
    /// Whether watching is on.
    pub watch: DevWatch,
}

/// The appearance section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// The colour scheme by its stable id, never by its translated name.
    pub scheme: ResourceId,
    /// The interface scale.
    pub ui_scale: UiScale,
    /// The icon themes.
    pub icons: IconChoice,
}

impl Default for AppearanceSettings {
    fn default() -> AppearanceSettings {
        AppearanceSettings {
            scheme: ResourceId::declared("dark"),
            ui_scale: UiScale::default(),
            icons: IconChoice::default(),
        }
    }
}

/// The camera's projection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Projection {
    /// Parallel: the size on screen does not depend on the distance; what engineering drawing means by a view.
    #[default]
    Ortho,
    /// A vanishing point: nearer is larger; easier to read a shape by, harder to measure by eye.
    Perspective,
}

impl Choice for Projection {
    const ALL: &'static [Projection] = &[Projection::Ortho, Projection::Perspective];

    fn code(self) -> &'static str {
        match self {
            Projection::Ortho => "ortho",
            Projection::Perspective => "perspective",
        }
    }

    fn label(self) -> Key {
        match self {
            Projection::Ortho => key!("settings-projection-ortho"),
            Projection::Perspective => key!("settings-projection-persp"),
        }
    }
}

/// How a face is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaceShading {
    /// From the smoothed normals of the vertices: a curved surface looks curved.
    #[default]
    Smooth,
    /// From the face's own normal: every facet shows, which is what checking a mesh wants.
    Flat,
}

impl Choice for FaceShading {
    const ALL: &'static [FaceShading] = &[FaceShading::Smooth, FaceShading::Flat];

    fn code(self) -> &'static str {
        match self {
            FaceShading::Smooth => "smooth",
            FaceShading::Flat => "flat",
        }
    }

    fn label(self) -> Key {
        match self {
            FaceShading::Smooth => key!("settings-shading-smooth"),
            FaceShading::Flat => key!("settings-shading-flat"),
        }
    }
}

/// The size of the navigation cube. On a 4K screen a small one is unreadable, while a large one is in the way on a
/// small screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewcubeSize {
    /// Small.
    Small,
    /// Medium.
    #[default]
    Medium,
    /// Large.
    Large,
}

impl Choice for ViewcubeSize {
    const ALL: &'static [ViewcubeSize] = &[ViewcubeSize::Small, ViewcubeSize::Medium, ViewcubeSize::Large];

    fn code(self) -> &'static str {
        match self {
            ViewcubeSize::Small => "small",
            ViewcubeSize::Medium => "medium",
            ViewcubeSize::Large => "large",
        }
    }

    fn label(self) -> Key {
        match self {
            ViewcubeSize::Small => key!("settings-viewcube-small"),
            ViewcubeSize::Medium => key!("settings-viewcube-medium"),
            ViewcubeSize::Large => key!("settings-viewcube-large"),
        }
    }
}

/// THE SIZE OF THE HANDLES OF A TOOL - the arrows and the rings of a gizmo, the arrows of a length: small, as they stood
/// first, or larger, as a pointer hard to hold still on a small handle needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GizmoSize {
    /// Small: arrows 60 points long, rings 42 points in radius.
    #[default]
    Small,
    /// Medium.
    Medium,
    /// Large.
    Large,
}

impl Choice for GizmoSize {
    const ALL: &'static [GizmoSize] = &[GizmoSize::Small, GizmoSize::Medium, GizmoSize::Large];

    fn code(self) -> &'static str {
        match self {
            GizmoSize::Small => "small",
            GizmoSize::Medium => "medium",
            GizmoSize::Large => "large",
        }
    }

    fn label(self) -> Key {
        match self {
            GizmoSize::Small => key!("settings-gizmo-small"),
            GizmoSize::Medium => key!("settings-gizmo-medium"),
            GizmoSize::Large => key!("settings-gizmo-large"),
        }
    }
}

/// How the mouse moves the view: the program's own layout, or a faithful copy of the program a layout is named after.
/// The gestures of each layout are the view crate's table; this is only the choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[expect(missing_docs, reason = "each variant is named after the program whose layout it copies; its hint key says it")]
pub enum MouseNav {
    /// The program's own, and the factory choice: a drag turns the model, Shift and a drag moves it.
    #[default]
    Qymcad,
    Cad,
    Blender,
    Gesture,
    Maya,
    Opencascade,
    Openinventor,
    Openscad,
    Revit,
    Tinkercad,
    Touchpad,
    /// For a pen: the left button turns the model, the middle one moves the view, the two together zoom.
    Den,
}

impl Choice for MouseNav {
    const ALL: &'static [MouseNav] = &[
        MouseNav::Qymcad,
        MouseNav::Cad,
        MouseNav::Blender,
        MouseNav::Gesture,
        MouseNav::Maya,
        MouseNav::Opencascade,
        MouseNav::Openinventor,
        MouseNav::Openscad,
        MouseNav::Revit,
        MouseNav::Tinkercad,
        MouseNav::Touchpad,
        MouseNav::Den,
    ];

    fn code(self) -> &'static str {
        match self {
            MouseNav::Qymcad => "qymcad",
            MouseNav::Cad => "cad",
            MouseNav::Blender => "blender",
            MouseNav::Gesture => "gesture",
            MouseNav::Maya => "maya",
            MouseNav::Opencascade => "opencascade",
            MouseNav::Openinventor => "openinventor",
            MouseNav::Openscad => "openscad",
            MouseNav::Revit => "revit",
            MouseNav::Tinkercad => "tinkercad",
            MouseNav::Touchpad => "touchpad",
            MouseNav::Den => "den",
        }
    }

    fn label(self) -> Key {
        match self {
            MouseNav::Qymcad => key!("settings-mouse-qymcad"),
            MouseNav::Cad => key!("settings-mouse-cad"),
            MouseNav::Blender => key!("settings-mouse-blender"),
            MouseNav::Gesture => key!("settings-mouse-gesture"),
            MouseNav::Maya => key!("settings-mouse-maya"),
            MouseNav::Opencascade => key!("settings-mouse-opencascade"),
            MouseNav::Openinventor => key!("settings-mouse-openinventor"),
            MouseNav::Openscad => key!("settings-mouse-openscad"),
            MouseNav::Revit => key!("settings-mouse-revit"),
            MouseNav::Tinkercad => key!("settings-mouse-tinkercad"),
            MouseNav::Touchpad => key!("settings-mouse-touchpad"),
            MouseNav::Den => key!("settings-mouse-den"),
        }
    }

    fn hint(self) -> Option<Key> {
        Some(match self {
            MouseNav::Qymcad => key!("settings-mouse-qymcad-hint"),
            MouseNav::Cad => key!("settings-mouse-cad-hint"),
            MouseNav::Blender => key!("settings-mouse-blender-hint"),
            MouseNav::Gesture => key!("settings-mouse-gesture-hint"),
            MouseNav::Maya => key!("settings-mouse-maya-hint"),
            MouseNav::Opencascade => key!("settings-mouse-opencascade-hint"),
            MouseNav::Openinventor => key!("settings-mouse-openinventor-hint"),
            MouseNav::Openscad => key!("settings-mouse-openscad-hint"),
            MouseNav::Revit => key!("settings-mouse-revit-hint"),
            MouseNav::Tinkercad => key!("settings-mouse-tinkercad-hint"),
            MouseNav::Touchpad => key!("settings-mouse-touchpad-hint"),
            MouseNav::Den => key!("settings-mouse-den-hint"),
        })
    }
}

/// Where the wheel zooms from. Reported behaviour: zooming moved from the origin rather than from the cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ZoomAt {
    /// The point under the cursor stays put.
    #[default]
    Cursor,
    /// The middle of the viewport stays put.
    ViewCentre,
}

impl Choice for ZoomAt {
    const ALL: &'static [ZoomAt] = &[ZoomAt::Cursor, ZoomAt::ViewCentre];

    fn code(self) -> &'static str {
        match self {
            ZoomAt::Cursor => "cursor",
            ZoomAt::ViewCentre => "view-centre",
        }
    }

    fn label(self) -> Key {
        match self {
            ZoomAt::Cursor => key!("settings-zoom-at-cursor"),
            ZoomAt::ViewCentre => key!("settings-zoom-at-centre"),
        }
    }
}

/// The exception to [`ZoomAt`] while a command is open: a command's fields stand at the geometry, and zooming from the
/// cursor would carry the part and the fields with it out from under the typing hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ZoomWhileEditing {
    /// The middle of the part being edited stays put.
    #[default]
    PartCentre,
    /// No exception.
    AsUsual,
}

impl Choice for ZoomWhileEditing {
    const ALL: &'static [ZoomWhileEditing] = &[ZoomWhileEditing::PartCentre, ZoomWhileEditing::AsUsual];

    fn code(self) -> &'static str {
        match self {
            ZoomWhileEditing::PartCentre => "part-centre",
            ZoomWhileEditing::AsUsual => "as-usual",
        }
    }

    fn label(self) -> Key {
        match self {
            ZoomWhileEditing::PartCentre => key!("settings-zoom-editing-part"),
            ZoomWhileEditing::AsUsual => key!("settings-zoom-editing-usual"),
        }
    }
}

/// What the view turns about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OrbitAbout {
    /// The middle of the view.
    #[default]
    ViewCentre,
    /// The point under the pointer where the turn begins, held while it lasts.
    Pointer,
}

impl Choice for OrbitAbout {
    const ALL: &'static [OrbitAbout] = &[OrbitAbout::ViewCentre, OrbitAbout::Pointer];

    fn code(self) -> &'static str {
        match self {
            OrbitAbout::ViewCentre => "view-centre",
            OrbitAbout::Pointer => "pointer",
        }
    }

    fn label(self) -> Key {
        match self {
            OrbitAbout::ViewCentre => key!("settings-orbit-about-centre"),
            OrbitAbout::Pointer => key!("settings-orbit-about-pointer"),
        }
    }

    fn hint(self) -> Option<Key> {
        Some(match self {
            OrbitAbout::ViewCentre => key!("settings-orbit-about-centre-hint"),
            OrbitAbout::Pointer => key!("settings-orbit-about-pointer-hint"),
        })
    }
}

/// How far from an item the pointer still takes it. On a 4K or a touch screen small radii are hard to hit, while with
/// a mouse large ones make it hard to aim in tight geometry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PickPrecision {
    /// Small radii.
    Fine,
    /// The ordinary ones.
    #[default]
    Normal,
    /// Large radii.
    Coarse,
}

impl Choice for PickPrecision {
    const ALL: &'static [PickPrecision] = &[PickPrecision::Fine, PickPrecision::Normal, PickPrecision::Coarse];

    fn code(self) -> &'static str {
        match self {
            PickPrecision::Fine => "fine",
            PickPrecision::Normal => "normal",
            PickPrecision::Coarse => "coarse",
        }
    }

    fn label(self) -> Key {
        match self {
            PickPrecision::Fine => key!("settings-pick-fine"),
            PickPrecision::Normal => key!("settings-pick-normal"),
            PickPrecision::Coarse => key!("settings-pick-coarse"),
        }
    }
}

/// The opacity of ghosts (a part outside the context, a preview), 0 to 255. Some find them in the way and others
/// cannot see them at all. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GhostAlpha(pub u32);

impl Default for GhostAlpha {
    /// 115 of 255.
    fn default() -> GhostAlpha {
        GhostAlpha(115)
    }
}

impl GhostAlpha {
    /// The coverage of a ghost, 0..1: the opacity as a share of 255, held to it.
    #[must_use]
    pub fn share(self) -> f32 {
        let held = u16::try_from(self.0.min(255)).unwrap_or(u16::MAX);
        f32::from(held) / 255.0
    }
}

/// The full vertical angle of the perspective view, in degrees. The range is in the row table.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FieldOfView(pub f64);

impl Default for FieldOfView {
    /// 35.5 deg: `2 * atan(0.32)`, the half-angle tangent the view had before it was a setting.
    fn default() -> FieldOfView {
        FieldOfView(35.5)
    }
}

/// The viewport section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportSettings {
    /// The projection.
    pub projection: Projection,
    /// How faces are lit.
    pub shading: FaceShading,
    /// The size of the navigation cube.
    pub viewcube: ViewcubeSize,
    /// The size of the handles of a tool.
    pub gizmo: GizmoSize,
    /// The mouse layout.
    pub mouse: MouseNav,
    /// Where the wheel zooms from.
    pub zoom_at: ZoomAt,
    /// The exception while a command is open.
    pub zoom_editing: ZoomWhileEditing,
    /// What the view turns about.
    pub orbit_about: OrbitAbout,
    /// The pick radii.
    pub pick: PickPrecision,
    /// The opacity of ghosts.
    pub ghost: GhostAlpha,
    /// The perspective angle.
    pub field_of_view: FieldOfView,
    /// Whether the edges of bodies are drawn as thin lines.
    pub edges: ModelEdges,
}

/// Whether the edges of bodies are drawn as thin lines over their faces, half a tone off the face (darker on a light
/// scheme, lighter on a dark one) so the outline of a body reads. On by factory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelEdges {
    /// Drawn.
    #[default]
    Drawn,
    /// The faces alone.
    Hidden,
}

impl Toggle for ModelEdges {
    const ON: ModelEdges = ModelEdges::Drawn;
    const OFF: ModelEdges = ModelEdges::Hidden;
}

/// What draws the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    /// The graphics card.
    #[default]
    Gpu,
    /// The processor: slower, and draws where the graphics card does not.
    Processor,
}

impl Choice for Engine {
    const ALL: &'static [Engine] = &[Engine::Gpu, Engine::Processor];

    fn code(self) -> &'static str {
        match self {
            Engine::Gpu => "gpu",
            Engine::Processor => "processor",
        }
    }

    fn label(self) -> Key {
        match self {
            Engine::Gpu => key!("settings-engine-gpu"),
            Engine::Processor => key!("settings-engine-cpu"),
        }
    }
}

/// The antialiasing samples of the graphics card: what the person asks for, and what a device was probed to do. Baked
/// into the renderer when it is made, so a change takes effect at the next start, and the window says so. Ordered
/// fewest first, so a plan clamps the asked count to the most a device supports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Samples {
    /// No antialiasing.
    Off,
    /// Two samples.
    Two,
    /// Four samples.
    #[default]
    Four,
    /// Eight samples.
    Eight,
}

impl Samples {
    /// The sample count.
    #[must_use]
    pub const fn count(self) -> u32 {
        match self {
            Samples::Off => 1,
            Samples::Two => 2,
            Samples::Four => 4,
            Samples::Eight => 8,
        }
    }

    /// The samples of a count a device reports; none for a count the setting does not offer (sixteen is never asked
    /// for, so a device's sixteen is never planned).
    #[must_use]
    pub fn of_count(count: u32) -> Option<Samples> {
        <Samples as Choice>::ALL.iter().copied().find(|samples| samples.count() == count)
    }
}

impl Choice for Samples {
    const ALL: &'static [Samples] = &[Samples::Off, Samples::Two, Samples::Four, Samples::Eight];

    fn code(self) -> &'static str {
        match self {
            Samples::Off => "off",
            Samples::Two => "two",
            Samples::Four => "four",
            Samples::Eight => "eight",
        }
    }

    fn label(self) -> Key {
        match self {
            Samples::Off => key!("settings-msaa-off"),
            Samples::Two => key!("settings-msaa-two"),
            Samples::Four => key!("settings-msaa-four"),
            Samples::Eight => key!("settings-msaa-eight"),
        }
    }
}

/// The graphics section. The adapter chosen is not here: it belongs to the machine, not to the person, and is kept
/// in the machine state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    /// What draws the viewport.
    pub engine: Engine,
    /// The antialiasing.
    pub antialiasing: Samples,
}

/// How often the program asks the site whether a newer version exists. `Never` is in the list because the other
/// side is a program going to the network unasked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateEvery {
    /// At every start.
    AtStart,
    /// At a start, no oftener than once a day: a release may appear any day, and a request a day is nothing to
    /// anybody.
    #[default]
    Daily,
    /// No oftener than once a week.
    Weekly,
    /// No oftener than once a month.
    Monthly,
    /// Never by itself; the menu item still asks.
    Never,
}

impl Choice for UpdateEvery {
    const ALL: &'static [UpdateEvery] =
        &[UpdateEvery::AtStart, UpdateEvery::Daily, UpdateEvery::Weekly, UpdateEvery::Monthly, UpdateEvery::Never];

    fn code(self) -> &'static str {
        match self {
            UpdateEvery::AtStart => "at-start",
            UpdateEvery::Daily => "daily",
            UpdateEvery::Weekly => "weekly",
            UpdateEvery::Monthly => "monthly",
            UpdateEvery::Never => "never",
        }
    }

    fn label(self) -> Key {
        match self {
            UpdateEvery::AtStart => key!("settings-updates-at-start"),
            UpdateEvery::Daily => key!("settings-updates-daily"),
            UpdateEvery::Weekly => key!("settings-updates-weekly"),
            UpdateEvery::Monthly => key!("settings-updates-monthly"),
            UpdateEvery::Never => key!("settings-updates-never"),
        }
    }
}

/// The update section. When the site was last asked is the machine's, not the person's: it is in the machine state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// How often to ask.
    pub every: UpdateEvery,
}
