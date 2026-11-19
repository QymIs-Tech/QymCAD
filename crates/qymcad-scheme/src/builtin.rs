//! The four built-in schemes: dark, light, Dracula and Alucard.
//!
//! - Dark is a transcription of the literals the program drew with, literal for literal: the look was liked, so this
//!   is a place for precision, not taste. Its colours are the `dark` column of the role table.
//! - Light is derived from dark by [`toward_light`], with the places the rule is blind to set by hand: the
//!   backgrounds, the marks on coloured plates, the bodies and the view cube (read by shading, not contrast), and the
//!   interface (the toolkit's own light look). A hand-typed light list would go stale on the first new role.
//! - Dracula and Alucard paint the whole program in the canonical colours of that theme; what the canon says nothing
//!   about comes from dark and light.
//!
//! Built-in schemes are never files and never overwritten: "back to how it was" must mean the same for everyone.

use std::collections::BTreeMap;

use qymcad_math::Rgb;
use qymcad_phrase::{Key, key};

use crate::palette::{Brightness, InterfacePaint, Look, Palette, Shading};
use crate::role::Role;
use crate::shade::{Lift, toward_light};

/// A built-in scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BuiltinScheme {
    /// The dark scheme, the program's own look.
    Dark,
    /// The light scheme, derived from the dark one by rule.
    Light,
    /// Dracula, a dark scheme that paints the interface.
    Dracula,
    /// Alucard, the light twin of Dracula.
    Alucard,
}

impl BuiltinScheme {
    /// Every built-in scheme, in the order the settings list them.
    pub const ALL: &'static [BuiltinScheme] =
        &[BuiltinScheme::Dark, BuiltinScheme::Light, BuiltinScheme::Dracula, BuiltinScheme::Alucard];

    /// The stable id the settings store.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            BuiltinScheme::Dark => "dark",
            BuiltinScheme::Light => "light",
            BuiltinScheme::Dracula => "dracula",
            BuiltinScheme::Alucard => "alucard",
        }
    }

    /// The catalogue key of the scheme's name.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            BuiltinScheme::Dark => key!("scheme-dark"),
            BuiltinScheme::Light => key!("scheme-light"),
            BuiltinScheme::Dracula => key!("scheme-dracula"),
            BuiltinScheme::Alucard => key!("scheme-alucard"),
        }
    }

    /// The built-in scheme of an id, or none.
    #[must_use]
    pub fn of_id(id: &str) -> Option<BuiltinScheme> {
        BuiltinScheme::ALL.iter().copied().find(|scheme| scheme.id() == id)
    }

    /// The palette of the scheme.
    #[must_use]
    pub fn palette(self) -> Palette {
        match self {
            BuiltinScheme::Dark => dark(),
            BuiltinScheme::Light => light(),
            BuiltinScheme::Dracula => dracula(),
            BuiltinScheme::Alucard => alucard(),
        }
    }
}

/// One colour set by hand over a derived scheme.
struct Paint {
    role: Role,
    colour: Rgb,
}

macro_rules! paints {
    ($( $role:ident = ($r:literal, $g:literal, $b:literal) ),* $(,)?) => {
        &[ $( Paint { role: Role::$role, colour: Rgb { r: $r, g: $g, b: $b } }, )* ]
    };
}

/// The shading of the dark scheme, as the painters had it before the numbers moved into the scheme: bodies
/// `0.4 + 0.6 * turn`, the sketcher mesh `45 + 150 * turn` of 195, the view cube from 66 to 235.
const DARK_SHADING: Shading = Shading {
    floor_body: 0.40,
    floor_mesh: 45.0 / 195.0,
    floor_viewcube: 66.0 / 235.0,
    body_lift: Lift { lighten: 0.0, saturate: 0.0 },
};

/// The shading of a light canvas: shallow, because a quarter of the brightness reads on dark and turns a part into a
/// silhouette on light. 30 % of range keeps the faces apart while the part stays lighter than the canvas; the part is
/// first made brighter (lighter and more saturated, not whiter) so its ceiling is above the canvas.
const LIGHT_SHADING: Shading = Shading {
    floor_body: 0.78,
    floor_mesh: 0.80,
    floor_viewcube: 0.86,
    body_lift: Lift { lighten: 0.35, saturate: 0.90 },
};

/// What the light rule cannot decide: backgrounds, plate marks, bodies, the view cube, the interface and the icon
/// tokens.
const LIGHT: &[Paint] = paints![
    // the backgrounds: how light the canvas is, is a decision about the look; not pure white, or the light faces of
    // the model merge with the void
    ViewportBg = (238, 240, 243),
    ToolbarBg = (222, 226, 231),
    PanelBg = (246, 247, 249),
    SplashBg = (242, 244, 247),
    ThumbnailBg = (232, 235, 239),
    PanelBorder = (196, 200, 207),
    Scrim = (0, 0, 0),
    // a mark inside a saturated plate stays white, text on a bright plate stays dark
    GlyphText = (255, 255, 255),
    PlateText = (20, 22, 26),
    // the disc is the opposite of the glyph: the rule took the dark blue disc into the dark (saturation 0.26) and the
    // glyph the same rule made dark landed on it at a luminance difference of -8
    GlyphBacking = (252, 252, 254),
    // bodies read by their shading; the rule would have made the model dirty
    BodyFace = (176, 208, 228),
    // the outline of a body half a tone darker than its face: lighter, it vanishes into the light canvas
    EdgeIdle = (110, 140, 160),
    BodyGhost = (150, 160, 168),
    BodyClash = (200, 95, 95),
    // the view cube reads by its shading too: the rule made it a black cube
    ViewcubeFace = (250, 251, 254),
    ViewcubeEdge = (140, 147, 158),
    // a ghost fades towards the canvas, or the inactive part is the most conspicuous thing on screen
    GhostTarget = (222, 226, 232),
    // the toolkit's own light look
    UiWindow = (248, 248, 248),
    UiField = (255, 255, 255),
    UiStripe = (5, 5, 5),
    UiOutline = (190, 190, 190),
    UiControl = (230, 230, 230),
    UiControlHover = (220, 220, 220),
    UiControlActive = (165, 165, 165),
    UiAccent = (144, 209, 255),
    UiText = (60, 60, 60),
    UiTextDim = (80, 80, 80),
    UiTextStrong = (0, 0, 0),
    UiLink = (0, 155, 255),
    IconStroke = (128, 128, 128),
    IconNeutral = (204, 204, 204),
    IconAccent = (24, 242, 242),
    IconDimmed = (171, 171, 171),
    IconSketchPrimary = (24, 242, 242),
    IconSketchSecondary = (128, 128, 128),
    IconConstraintPrimary = (242, 97, 24),
    IconConstraintSecondary = (128, 128, 128),
    IconPartPrimary = (24, 242, 242),
    IconPartSecondary = (242, 170, 24),
    IconAssemblyPrimary = (24, 242, 242),
    IconAssemblySecondary = (242, 170, 24),
    IconDatumPrimary = (24, 242, 242),
    IconDatumSecondary = (242, 170, 24),
];

/// Dracula, over the dark scheme, in the canonical colours of the theme.
const DRACULA: &[Paint] = paints![
    // the canvas darker than the panels: it reads as a hole in the window
    ViewportBg = (33, 34, 44),
    ToolbarBg = (68, 71, 90),
    PanelBg = (40, 42, 54),
    PanelBorder = (68, 71, 90),
    SplashBg = (33, 34, 44),
    ThumbnailBg = (45, 47, 60),
    TextStrong = (248, 248, 242),
    TextDim = (154, 160, 191),
    TextFaint = (98, 114, 164),
    Emphasis = (255, 255, 255),
    Grid = (68, 71, 90),
    GridMinor = (52, 54, 70),
    AxisX = (255, 85, 85),
    AxisY = (80, 250, 123),
    AxisZ = (139, 233, 253),
    GridAxisX = (210, 80, 80),
    GridAxisY = (70, 210, 105),
    GridAxisZ = (120, 190, 220),
    SketchAxisX = (190, 70, 70),
    SketchAxisY = (70, 190, 95),
    SketchAxisIdle = (80, 84, 105),
    SketchLine = (241, 250, 140),
    SketchConstruction = (98, 114, 164),
    SketchDriven = (189, 147, 249),
    SketchDrivenConstruction = (255, 121, 198),
    Dimension = (139, 233, 253),
    DimensionDriven = (98, 114, 164),
    Selected = (255, 121, 198),
    Highlight = (255, 184, 108),
    Active = (80, 250, 123),
    Preview = (189, 147, 249),
    Hint = (154, 160, 191),
    HintAction = (255, 184, 108),
    TreeSelected = (139, 233, 253),
    Ok = (80, 250, 123),
    OkSoft = (130, 200, 150),
    Underdefined = (241, 250, 140),
    Warning = (255, 184, 108),
    Error = (255, 85, 85),
    ErrorMild = (235, 130, 130),
    // the lines and the points of a sketch by their state, in the theme's own green, yellow and red
    SketchLineFree = (241, 250, 140),
    SketchLineDefined = (80, 250, 123),
    SketchLineConflict = (255, 85, 85),
    SketchPointFree = (241, 250, 140),
    SketchPointDefined = (80, 250, 123),
    SketchPointConflict = (235, 130, 130),
    ConstraintConflict = (255, 85, 85),
    DimensionConflict = (255, 85, 85),
    EdgeIdle = (189, 147, 249),
    GhostTarget = (40, 42, 54),
    ViewcubeEdge = (68, 71, 90),
    UiWindow = (40, 42, 54),
    UiField = (33, 34, 44),
    UiStripe = (45, 47, 60),
    UiOutline = (68, 71, 90),
    UiControl = (68, 71, 90),
    UiControlHover = (86, 91, 120),
    UiControlActive = (98, 114, 164),
    // a deep purple and not the canonical #bd93f9: on pale lilac the foreground text read at a contrast of 1.9
    UiAccent = (125, 95, 196),
    UiText = (248, 248, 242),
    UiTextDim = (154, 160, 191),
    UiTextStrong = (255, 255, 255),
    UiLink = (139, 233, 253),
];

/// Alucard, over the light scheme, from the same specification.
const ALUCARD: &[Paint] = paints![
    ViewportBg = (247, 242, 223),
    ToolbarBg = (240, 235, 214),
    PanelBg = (255, 251, 235),
    PanelBorder = (214, 208, 184),
    SplashBg = (255, 251, 235),
    ThumbnailBg = (245, 240, 222),
    TextStrong = (31, 31, 31),
    TextDim = (108, 102, 75),
    TextFaint = (140, 134, 110),
    Emphasis = (0, 0, 0),
    Grid = (214, 208, 184),
    GridMinor = (232, 227, 205),
    AxisX = (203, 58, 42),
    AxisY = (20, 113, 10),
    AxisZ = (3, 106, 150),
    GridAxisX = (190, 90, 80),
    GridAxisY = (60, 130, 60),
    GridAxisZ = (50, 110, 160),
    SketchAxisX = (170, 60, 50),
    SketchAxisY = (40, 120, 40),
    SketchAxisIdle = (190, 184, 160),
    SketchLine = (132, 110, 21),
    SketchConstruction = (108, 102, 75),
    SketchDriven = (100, 74, 201),
    SketchDrivenConstruction = (196, 52, 132),
    Dimension = (3, 106, 150),
    DimensionDriven = (108, 102, 75),
    Selected = (163, 20, 77),
    Highlight = (163, 77, 20),
    Active = (20, 113, 10),
    Preview = (100, 74, 201),
    Hint = (108, 102, 75),
    HintAction = (163, 77, 20),
    TreeSelected = (3, 106, 150),
    Ok = (20, 113, 10),
    OkSoft = (90, 130, 85),
    Underdefined = (132, 110, 21),
    Warning = (163, 77, 20),
    Error = (203, 58, 42),
    ErrorMild = (180, 90, 80),
    // the lines and the points of a sketch by their state, in the theme's own green, yellow and red
    SketchLineFree = (132, 110, 21),
    SketchLineDefined = (20, 113, 10),
    SketchLineConflict = (203, 58, 42),
    SketchPointFree = (132, 110, 21),
    SketchPointDefined = (20, 113, 10),
    SketchPointConflict = (180, 90, 80),
    ConstraintConflict = (203, 58, 42),
    DimensionConflict = (203, 58, 42),
    EdgeIdle = (100, 74, 201),
    GhostTarget = (240, 236, 218),
    ViewcubeEdge = (160, 154, 132),
    // slightly deeper than the canonical #fffbeb: a white field on an almost white panel differed by 2 units
    UiWindow = (251, 246, 224),
    UiField = (255, 253, 245),
    UiStripe = (245, 240, 220),
    UiOutline = (214, 208, 184),
    UiControl = (240, 235, 214),
    UiControlHover = (229, 223, 198),
    UiControlActive = (207, 207, 222),
    // light, because the text on it is dark
    UiAccent = (203, 189, 242),
    UiText = (31, 31, 31),
    UiTextDim = (108, 102, 75),
    UiTextStrong = (0, 0, 0),
    UiLink = (3, 106, 150),
];

/// The colours of `base` with `paints` laid over them.
fn painted(base: &Palette, paints: &[Paint]) -> BTreeMap<Role, Rgb> {
    let mut colours = BTreeMap::new();
    for role in Role::ALL {
        colours.insert(*role, base.colour(*role));
    }
    for paint in paints {
        colours.insert(paint.role, paint.colour);
    }
    colours
}

/// The dark scheme: the program's own look, transcribed.
#[must_use]
pub fn dark() -> Palette {
    let mut colours = BTreeMap::new();
    for role in Role::ALL {
        colours.insert(*role, role.dark());
    }
    let look = Look { brightness: Brightness::Dark, interface: InterfacePaint::Stock, shading: DARK_SHADING };
    Palette::built_in(BuiltinScheme::Dark, look, colours)
}

/// The light scheme: every dark colour carried onto a light canvas by [`toward_light`], then the hand-set places.
#[must_use]
pub fn light() -> Palette {
    let mut colours = BTreeMap::new();
    for role in Role::ALL {
        colours.insert(*role, toward_light(role.dark()));
    }
    for paint in LIGHT {
        colours.insert(paint.role, paint.colour);
    }
    let look = Look { brightness: Brightness::Light, interface: InterfacePaint::Stock, shading: LIGHT_SHADING };
    Palette::built_in(BuiltinScheme::Light, look, colours)
}

/// Dracula: the dark scheme in the canonical colours of the theme, interface painted.
#[must_use]
pub fn dracula() -> Palette {
    let look = Look { brightness: Brightness::Dark, interface: InterfacePaint::Painted, shading: DARK_SHADING };
    Palette::built_in(BuiltinScheme::Dracula, look, painted(&dark(), DRACULA))
}

/// Alucard: the light scheme in the canonical colours of the theme, interface painted.
#[must_use]
pub fn alucard() -> Palette {
    let look = Look { brightness: Brightness::Light, interface: InterfacePaint::Painted, shading: LIGHT_SHADING };
    Palette::built_in(BuiltinScheme::Alucard, look, painted(&light(), ALUCARD))
}

/// Every built-in scheme, in the order of [`BuiltinScheme::ALL`].
#[must_use]
pub fn builtin() -> Vec<Palette> {
    BuiltinScheme::ALL.iter().map(|scheme| scheme.palette()).collect()
}
