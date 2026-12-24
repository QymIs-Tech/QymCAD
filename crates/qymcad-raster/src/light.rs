//! THE LIGHT OF A FACE AND THE COLOUR OF A MEANING. The two lights carried with the camera, the colour a row of the
//! look table gives a face turned some way (plain, selected, a ghost, a flat cap), and the palette colour of every
//! overlay role. The one job owned here: every colour the renderer lays comes from the palette through these, so the
//! CPU picture and the graphics card's agree and no colour is a number at the place that draws it.

use qymcad_math::{Rgb, Unit3, Vec3};
use qymcad_scene::{Fill, LookRow, Paint, Pass};
use qymcad_scheme::{Lighting, Palette, Role, lit, tint};
use qymcad_settings::GhostAlpha;
use qymcad_view::Camera;

use crate::ink::Ink;
use crate::{OverlayRole, VIEW_NUMBERS};

/// The key light in the frame of the camera: x to the right, y up, z towards the eye.
const KEY_FROM_EYE: Vec3 = Vec3 { x: -0.21, y: 0.38, z: 0.9 };
/// The fill light, the same way.
const FILL_FROM_EYE: Vec3 = Vec3 { x: 0.17, y: -0.47, z: 0.87 };
/// The fill's strength against the key's.
const FILL_TO_KEY: f64 = 0.37;

/// THE LIGHTS OF THE 3D VIEW: a key light and a weaker fill, both carried with the camera.
///
/// One light taken by its absolute value lit a face and the face opposite it alike, and every face at one angle to
/// it alike: on a block chamfered round the top the right chamfer came out 2 levels from the top it leads into.
/// Reported behaviour: "add a second light, so the models and their structure look more solid". The key comes from
/// above and to the left of the eye, the fill from below and to the right at 0.37 of its strength, each lights only the
/// side turned to it, and the two together give exactly 1 to a face looking straight at the eye. Searched over the
/// faces and 45 deg chamfers of a block seen from the front, from behind and from below: two faces that share an edge
/// stay at least 12 levels apart, against 2 with the one light, and the top of a block in the usual view takes 0.70,
/// its front 0.56 and its side 0.48.
///
/// Fixed to the camera, as a part is lit on a bench: the side a person turns to themselves is the lit side. Fixed to
/// the world, a part turned over showed its underside in the fill alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lights {
    key: Vec3,
    fill: Vec3,
    key_share: f64,
    fill_share: f64,
}

impl Lights {
    /// The direction the key light comes from, in the world, a unit vector.
    #[must_use]
    pub fn key(&self) -> Vec3 {
        self.key
    }

    /// The direction the fill light comes from, in the world, a unit vector.
    #[must_use]
    pub fn fill(&self) -> Vec3 {
        self.fill
    }

    /// The lights of `camera`.
    #[must_use]
    pub fn of(camera: &Camera) -> Lights {
        let basis = camera.basis();
        let place = |v: Vec3| {
            let length = v.length().max(f64::MIN_POSITIVE);
            (basis.right.get() * v.x + basis.up.get() * v.y - basis.forward.get() * v.z) * (1.0 / length)
        };
        let key = place(KEY_FROM_EYE);
        let fill = place(FILL_FROM_EYE);
        let forward = basis.forward.get();
        let head_on = (-key.dot(forward) + FILL_TO_KEY * -fill.dot(forward)).max(f64::MIN_POSITIVE);
        Lights { key, fill, key_share: 1.0 / head_on, fill_share: FILL_TO_KEY / head_on }
    }

    /// How much light a face with the normal `normal` takes, 0..1: each light lights only the side turned to it, and a
    /// face looking straight at the eye takes 1.
    #[must_use]
    pub fn on(&self, normal: Unit3) -> f64 {
        let n = normal.get();
        (self.key_share * n.dot(self.key).max(0.0) + self.fill_share * n.dot(self.fill).max(0.0)).clamp(0.0, 1.0)
    }
}

/// The share of the way a selected body is lifted towards the brightest colour ([`crate::ShadeNumbers::hot_lift`]).
const HOT_LIFT: f32 = VIEW_NUMBERS.shade.hot_lift;
/// The share of its own lit colour a ghost keeps ([`crate::ShadeNumbers::ghost_own`]).
const GHOST_OWN: f32 = VIEW_NUMBERS.shade.ghost_own;

/// What the colour of a face is made from besides its look.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShadeFrame<'a> {
    /// The lights.
    pub(crate) lights: Lights,
    /// The colours and the floor of light.
    pub(crate) palette: &'a Palette,
    /// How much of a pixel a ghost covers.
    pub(crate) ghost: GhostAlpha,
}

/// The ink of a face of look `row` taking `light` (0..1 from [`Lights::on`]).
pub(crate) fn shade(row: LookRow, light: f64, frame: &ShadeFrame<'_>) -> Ink {
    if row.fill == Fill::Flat {
        return Ink::opaque(row.tint);
    }
    let level = lit(Lighting { floor: frame.palette.shading().floor_body, turn: qymcad_math::single(light) });
    let own = Ink::opaque(tint(row.tint, level));
    let base = match row.pass {
        Pass::Solid => own,
        Pass::Ghost => {
            let alpha = frame.ghost.share();
            own.towards(frame.palette.colour(Role::GhostTarget), 1.0 - GHOST_OWN).times(alpha)
        }
    };
    match row.paint {
        Paint::Plain => base,
        Paint::Hot => base.towards(frame.palette.colour(Role::Emphasis), HOT_LIFT),
    }
}

/// THE COLOUR OF AN OVERLAY ROLE: the one place a meaning of the display list becomes a colour of the palette.
#[must_use]
pub fn role_colour(role: OverlayRole, palette: &Palette) -> Rgb {
    palette.colour(match role {
        OverlayRole::Preview => Role::Preview,
        OverlayRole::PreviewPrimitive => Role::PreviewPrim,
        OverlayRole::PreviewPattern => Role::PreviewArray,
        OverlayRole::PreviewAxis => Role::PreviewAxis,
        OverlayRole::PreviewHelper => Role::PreviewDatum,
        OverlayRole::Add => Role::Add,
        OverlayRole::Remove => Role::Remove,
        OverlayRole::Modify => Role::Modify,
        OverlayRole::Reference => Role::Reference,
        OverlayRole::Selected => Role::Selected,
        OverlayRole::Highlight => Role::Highlight,
        OverlayRole::Active => Role::Active,
        OverlayRole::Handle => Role::Handle,
        OverlayRole::HandleFace => Role::HandleFace,
        OverlayRole::Snap => Role::SnapPoint,
        OverlayRole::Clip => Role::Clip,
        OverlayRole::SnapEnd => Role::SnapMarker,
        OverlayRole::SnapCrossing => Role::SnapIntersection,
        OverlayRole::SnapOnCurve => Role::SnapEdge,
        OverlayRole::SnapAxis => Role::SnapAxis,
        OverlayRole::SnapGrid => Role::SnapGrid,
        OverlayRole::Measure => Role::Measure,
        OverlayRole::CutLine => Role::CutLine,
        OverlayRole::CornerUnderPointer => Role::PreviewCornerNew,
        OverlayRole::CornerInSet => Role::PreviewCornerFixed,
        OverlayRole::AxisX => Role::AxisX,
        OverlayRole::AxisY => Role::AxisY,
        OverlayRole::AxisZ => Role::AxisZ,
        OverlayRole::SketchLine => Role::SketchEdge3d,
        OverlayRole::SketchConstruction => Role::SketchConstruction,
        OverlayRole::SketchFollowsBody => Role::SketchDriven,
        OverlayRole::SketchFollowsBodyConstruction => Role::SketchDrivenConstruction,
        OverlayRole::ContourIdle => Role::ContourIdle,
        OverlayRole::ContourHover => Role::ContourHover,
        OverlayRole::ContourProfile => Role::ContourProfile,
        OverlayRole::Annotation => Role::Annotation,
        OverlayRole::Note => Role::Note,
        OverlayRole::SketchSelected => Role::Ok,
        // the points of a sketch by their own roles: a change of the window's state colours leaves them alone
        OverlayRole::SketchPointHeld => Role::SketchPointDefined,
        OverlayRole::SketchPointFree => Role::SketchPointFree,
        OverlayRole::SketchPointArguing => Role::SketchPointConflict,
        // the lines of the open sketch by their own roles too, as its points
        OverlayRole::BadgeArguing => Role::ConstraintConflict,
        OverlayRole::DimensionArguing => Role::DimensionConflict,
        OverlayRole::SketchLineHeld => Role::SketchLineDefined,
        OverlayRole::SketchLineFree => Role::SketchLineFree,
        OverlayRole::SketchLineArguing => Role::SketchLineConflict,
        OverlayRole::Dimension => Role::Dimension,
        OverlayRole::DimensionDriven => Role::DimensionDriven,
        OverlayRole::DimensionUnderPointer | OverlayRole::SnapRing => Role::Emphasis,
        OverlayRole::Badge => Role::ConstraintOk,
        OverlayRole::BadgeMark => Role::GlyphText,
        OverlayRole::SplineHandle => Role::DimHelper,
        OverlayRole::SplineHandleRing => Role::DimHelperRing,
        OverlayRole::Stock => Role::MachineStock,
        OverlayRole::PartInStock => Role::MachinePart,
        OverlayRole::Fixture => Role::MachineFixture,
        OverlayRole::PathCut => Role::ToolpathCut,
        OverlayRole::PathRapid => Role::ToolpathRapid,
        OverlayRole::PathLead => Role::ToolpathLead,
        OverlayRole::PathPlunge => Role::ToolpathPlunge,
        OverlayRole::PathClash => Role::ToolpathClash,
        OverlayRole::PathAside => Role::ToolpathAside,
        OverlayRole::BadgePicked => Role::ConstraintSelected,
        OverlayRole::BadgeUnderPointer => Role::ConstraintHover,
        OverlayRole::Joint => Role::JointIdle,
        OverlayRole::JointHover => Role::JointHover,
        OverlayRole::GlyphBacking => Role::GlyphBacking,
        OverlayRole::Grounded => Role::Grounded,
        OverlayRole::Plane => Role::PlaneFace,
        OverlayRole::PlaneFill => Role::PlaneFill,
        OverlayRole::PlaneIdle => Role::PlaneIdle,
        OverlayRole::PlaneNormal => Role::PlaneNormal,
        OverlayRole::DatumAxis => Role::DatumAxis,
        OverlayRole::DatumPoint => Role::DatumPoint,
        OverlayRole::Caption => Role::TextStrong,
        OverlayRole::CaptionDim => Role::TextDim,
        OverlayRole::Warning => Role::Warning,
        OverlayRole::Error => Role::Error,
        OverlayRole::Refusal => Role::ErrorMild,
        OverlayRole::Taken => Role::Taken,
        OverlayRole::OtherSet => Role::OtherSet,
        OverlayRole::SheetGrid | OverlayRole::SheetGridFifth => Role::Grid,
        OverlayRole::SheetAxisX => Role::SketchAxisX,
        OverlayRole::SheetAxisY => Role::SketchAxisY,
    })
}

/// How much of a pixel a line of the grid of a sheet covers: 40 of 255, and every fifth 90 of 255, so the grid reads at
/// any zoom without turning into a ripple.
const GRID_COVER: f32 = 40.0 / 255.0;
/// See [`GRID_COVER`].
const GRID_FIFTH_COVER: f32 = 90.0 / 255.0;

/// How a line of a meaning is inked: its colour and how much of a pixel it covers, 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineInk {
    /// The colour.
    pub(crate) colour: Rgb,
    /// How much of a pixel it covers.
    pub(crate) cover: f32,
}

/// THE INK OF A LINE OF AN OVERLAY ROLE: opaque in the colour of the role ([`role_colour`]), a line of the grid of a
/// sheet seen through.
pub(crate) fn line_ink(role: OverlayRole, palette: &Palette) -> LineInk {
    let cover = if role == OverlayRole::SheetGrid {
        GRID_COVER
    } else if role == OverlayRole::SheetGridFifth {
        GRID_FIFTH_COVER
    } else {
        1.0
    };
    LineInk { colour: role_colour(role, palette), cover }
}
