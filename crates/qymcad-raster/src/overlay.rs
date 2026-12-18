//! THE OVERLAYS: what a tool, a workbench or the window draws over the scene, as a display list of plain values. The
//! one job owned here is "say what is drawn over the view and in what meaning", so every painter (the CPU renderer,
//! the graphics card, the window's painter) draws the same list with the same camera, and no tool projects a point or
//! picks a colour itself.
//!
//! - Points come in the frame they belong to ([`Space`]): the world, an item of the scene (the painter places it by
//!   the item's world placement, so a preview on a moved part stands on the part), a sketch of the scene (the painter
//!   places it on the plane the scene shows the sketch on, so a drawing tool lays its preview on the sheet of the
//!   sketch open in the 3D view and on the sheet seen flat alike, knowing no frame), a plane given, or the screen.
//! - A colour is a meaning ([`OverlayRole`]), mapped to the palette in one place.
//! - A caption is a [`Phrase`]: the words are found and measured by the interface ([`Lettering`]), never here. A
//!   person's own words (the text of a note following the pointer) are a phrase too, of the key that says its text
//!   as it is ([`Overlay::words`]).
//! - A layout (handles, glyphs, dimension lines) is drawn from the same value the pick hits ([`DrawLayout`]).
//! - A region of a sketch is named by its contour ([`Overlay::Region`]): the painter lays its fill from the scene.

use std::fmt::Debug;
use std::sync::Arc;

use qymcad_doc::{ContourRec, Id, ItemRef, NameId, SketchRec};
use qymcad_math::{Angle, Frame3, Placement, Point2, Point3, Span3};
use qymcad_mesh::Triangle3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_view::{ScreenPoint, ScreenVec};

use crate::{PictureRefused, PixelSize};

/// The display list of one frame, drawn in its order over the scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayList {
    /// The overlays, the first drawn first.
    pub items: Vec<Overlay>,
}

impl OverlayList {
    /// An empty list.
    #[must_use]
    pub fn new() -> OverlayList {
        OverlayList { items: Vec::new() }
    }

    /// The list with `overlay` drawn after the others.
    #[must_use]
    pub fn with(mut self, overlay: Overlay) -> OverlayList {
        self.items.push(overlay);
        self
    }
}

/// One thing drawn over the scene.
#[derive(Clone, Debug)]
pub enum Overlay {
    /// A polyline in the model.
    Lines {
        /// The frame its points are given in.
        space: Space,
        /// The points, in order along it.
        points: Vec<Point3>,
        /// What it means.
        role: OverlayRole,
        /// How it is drawn.
        stroke: Stroke,
    },
    /// A polyline on the screen.
    ScreenLines {
        /// The points, in logical points of the screen.
        points: Vec<ScreenPoint>,
        /// What it means.
        role: OverlayRole,
        /// How it is drawn.
        stroke: Stroke,
    },
    /// Faces of an item of the scene filled over the item: the faces a tool takes, adds, cuts or changes. The painter
    /// takes the item's own triangles of those faces, placed and cut as they are drawn, and fills only the side that
    /// faces the eye.
    Faces {
        /// The item.
        item: ItemRef,
        /// The faces, by their topological names.
        faces: Vec<NameId>,
        /// What the fill means.
        role: OverlayRole,
        /// How much of the face beneath shows through.
        cover: Cover,
    },
    /// Triangles of no item of the scene filled where they stand: the faces a node adds as the kernel's trial of it
    /// would land them, filled over the model before Apply (the released preview of a command's new faces). Only the
    /// side that faces the eye is filled.
    Triangles {
        /// The frame their corners are given in.
        space: Space,
        /// The triangles, shared with whoever laid them: a preview's are laid once when its trial lands.
        triangles: Arc<[Triangle3]>,
        /// What the fill means.
        role: OverlayRole,
        /// How much of the model beneath shows through.
        cover: Cover,
        /// Whether the model hides them where it stands in front: a preview of new faces and a plane over the view
        /// are laid over everything, as the released painter drew them with no test of depth.
        depth: OverDepth,
    },
    /// The region of a closed contour of a sketch shown, filled on the sketch's plane: the contour less the contours
    /// standing directly inside it, the area an operation takes from it as a profile, so the fill of a ring is the ring
    /// and not its disc, and the fills of nested regions never cover one another. The painter takes the contours from
    /// the scene, so a tool names the region and draws no geometry; a sketch or a contour not shown fills nothing. A
    /// fill is a mark of the sketch, drawn over the bodies as its lines are; laid before the lines, it lies under them.
    Region {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// The contour.
        contour: Id<ContourRec>,
        /// What the fill means.
        fill: RegionFill,
    },
    /// A small drawing of fixed size on the screen at a point: a constraint, a joint, a grounded mark.
    Glyph {
        /// Where it stands.
        at: Anchor,
        /// Its drawing.
        glyph: Arc<GlyphShape>,
        /// What it means.
        role: OverlayRole,
    },
    /// A caption on a point: its middle there, or the bottom left corner of a person's own words
    /// ([`Lettered`]).
    Text {
        /// Where it stands.
        at: Anchor,
        /// What it says; the interface finds the words.
        phrase: Phrase,
        /// What it means.
        role: OverlayRole,
        /// The turn of the text about its middle from the screen's rightward direction, positive clockwise as seen
        /// (the screen's y runs down): the caption of a dimension laid along a slanted or upright line.
        turn: Angle,
        /// How it is lettered and which point of it stands on its anchor.
        lettered: Lettered,
    },
    /// A layout the pick hits from the same value: its marks are drawn where it is hit.
    Layout {
        /// The layout.
        layout: Arc<dyn DrawLayout>,
    },
}

/// Two overlays are one when they draw the same: a layout is compared by its marks, so the handles of a tool laid anew
/// each frame at the same place are the same overlay and the view's picture is not drawn again for them.
impl PartialEq for Overlay {
    fn eq(&self, other: &Overlay) -> bool {
        match (self, other) {
            (
                Overlay::Lines { space, points, role, stroke },
                Overlay::Lines { space: s2, points: p2, role: r2, stroke: k2 },
            ) => space == s2 && points == p2 && role == r2 && stroke == k2,
            (
                Overlay::ScreenLines { points, role, stroke },
                Overlay::ScreenLines { points: p2, role: r2, stroke: k2 },
            ) => points == p2 && role == r2 && stroke == k2,
            (
                Overlay::Faces { item, faces, role, cover },
                Overlay::Faces { item: i2, faces: f2, role: r2, cover: c2 },
            ) => item == i2 && faces == f2 && role == r2 && cover == c2,
            (
                Overlay::Triangles { space, triangles, role, cover, depth },
                Overlay::Triangles { space: s2, triangles: t2, role: r2, cover: c2, depth: d2 },
            ) => {
                space == s2
                    && (Arc::ptr_eq(triangles, t2) || triangles == t2)
                    && role == r2
                    && cover == c2
                    && depth == d2
            }
            (Overlay::Region { sketch, contour, fill }, Overlay::Region { sketch: s2, contour: c2, fill: f2 }) => {
                sketch == s2 && contour == c2 && fill == f2
            }
            (Overlay::Glyph { at, glyph, role }, Overlay::Glyph { at: a2, glyph: g2, role: r2 }) => {
                at == a2 && glyph == g2 && role == r2
            }
            (
                Overlay::Text { at, phrase, role, turn, lettered },
                Overlay::Text { at: a2, phrase: p2, role: r2, turn: t2, lettered: l2 },
            ) => at == a2 && phrase == p2 && role == r2 && turn == t2 && lettered == l2,
            (Overlay::Layout { layout }, Overlay::Layout { layout: l2 }) => {
                Arc::ptr_eq(layout, l2) || layout.marks() == l2.marks()
            }
            _ => false,
        }
    }
}

/// The frame the points of a polyline are given in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Space {
    /// The world.
    World,
    /// The own frame of an item of the scene: placed by the item's world placement. An item not shown draws nothing.
    Item(ItemRef),
    /// A plane given: `x` and `y` along its axes, `z` off it along its normal.
    Sheet(Frame3),
    /// The sheet of a sketch of the scene: `x` and `y` the coordinates of the sketch, `z` off its plane along the
    /// normal; placed on the plane the scene shows the sketch on ([`qymcad_scene::SceneSketch::frame`]), so it moves
    /// with its part and stands where the sketch's own lines stand. A sketch the scene does not show draws nothing; the
    /// sketch open for editing is always shown.
    Sketch(Id<SketchRec>),
}

/// Where a glyph or a caption stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    /// At a point of the world, moved by `shift` on the screen.
    World {
        /// The point.
        at: Point3,
        /// The shift on the screen, logical points.
        shift: ScreenVec,
    },
    /// At a point of an item's own frame, moved by `shift` on the screen. An item not shown draws nothing.
    Item {
        /// The item.
        item: ItemRef,
        /// The point in its frame.
        at: Point3,
        /// The shift on the screen, logical points.
        shift: ScreenVec,
    },
    /// At a point of the sheet of a sketch of the scene ([`Space::Sketch`]), moved by `shift` on the screen. A sketch
    /// not shown draws nothing.
    Sketch {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// The point in the coordinates of the sketch.
        at: Point2,
        /// The shift on the screen, logical points.
        shift: ScreenVec,
    },
    /// At a point of the screen.
    Screen(ScreenPoint),
}

/// How a polyline is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// The width, logical points.
    pub width: f64,
    /// Solid or dashed.
    pub dash: Dash,
    /// Hidden by what stands in front of it, or over everything.
    pub depth: OverDepth,
}

impl Overlay {
    /// A person's own words standing by their bottom left corner at `at`: the words as typed (a note, and the text
    /// of one following the pointer before the click that lays it), never looked up in the catalogue, said by the key
    /// `free-words` that holds only its text, lettered as [`Lettered::Words`].
    #[must_use]
    pub fn words(at: Anchor, text: &str, role: OverlayRole) -> Overlay {
        Overlay::Text { at, phrase: free_words(text), role, turn: Angle::ZERO, lettered: Lettered::Words }
    }

    /// The number `number` of a point standing by its bottom left corner at `at`, lettered as [`Lettered::Number`].
    #[must_use]
    pub fn number(at: Anchor, number: usize, role: OverlayRole) -> Overlay {
        let text = free_words(&number.to_string());
        Overlay::Text { at, phrase: text, role, turn: Angle::ZERO, lettered: Lettered::Number }
    }
}

/// The phrase of a person's own words: the key `free-words` with the words as its text.
#[must_use]
pub fn free_words(text: &str) -> Phrase {
    Phrase::new(key!("free-words")).with("text", Arg::Text(text.to_owned()))
}

impl Stroke {
    /// A solid line of `width` points hidden by what stands in front of it.
    #[must_use]
    pub fn solid(width: f64) -> Stroke {
        Stroke { width, dash: Dash::Solid, depth: OverDepth::Hidden }
    }
}

/// The dash of a construction line and of a datum axis, logical points: the view, the ghosts of the Sketch and the
/// sample of the settings draw it alike.
pub const CONSTRUCTION_DASH: f64 = 6.0;

/// Whether a line is dashed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dash {
    /// Solid.
    Solid,
    /// Dashes of `length` points with gaps of the same length: construction geometry, a reference.
    Dashed {
        /// The length of a dash, logical points.
        length: f64,
    },
}

/// Whether an overlay in the model is hidden by the bodies in front of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverDepth {
    /// Hidden where a body stands in front: an edge, a preview on a face.
    Hidden,
    /// Drawn over everything: an axis being picked, a handle.
    OnTop,
}

/// How much of a face shows through its fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    /// The fill covers the face: the face is seen in the fill's colour alone.
    Whole,
    /// Half and half: the face's own light shows through, so its shape still reads.
    Tinted,
    /// The faces a command adds before Apply: 110 of 255, as the released preview filled them.
    Trial,
    /// A plane under the pointer of a pick or picked by it: 70 of 255, as the released picker filled it.
    Plane,
    /// A veil the model reads through: 26 of 255, as the released section drew the plane cutting the view; the stock of
    /// a setup is drawn so too.
    Veil,
}

/// The share of a pixel a tinted fill covers: half, so the face's own light shows through and its shape still reads.
const TINT_COVER: f32 = 0.5;

impl Cover {
    /// How much of what lies beneath a fill of this cover it covers, 0..1: the colour of a pixel under it is the fill's
    /// at this share over what it covers.
    #[must_use]
    pub fn share(self) -> f32 {
        match self {
            Cover::Whole => 1.0,
            Cover::Tinted => TINT_COVER,
            Cover::Trial => 110.0 / 255.0,
            Cover::Plane => 70.0 / 255.0,
            Cover::Veil => 26.0 / 255.0,
        }
    }
}

/// What the fill of a region of a sketch means: each its colour and its share of a pixel, in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionFill {
    /// A profile a command picked: in the colour of a profile, 110 of 255 of a pixel, so the lines over it still read.
    Profile,
    /// The region a click would take: in the colour of a contour under the pointer, 90 of 255, lighter than a profile
    /// picked.
    UnderPointer,
}

/// What an overlay means: the palette gives each meaning its colour, in one place ([`crate::role_colour`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverlayRole {
    /// The general preview of the coming result.
    Preview,
    /// The preview of a primitive.
    PreviewPrimitive,
    /// The preview of a pattern of copies.
    PreviewPattern,
    /// An axis or plane of symmetry in a preview.
    PreviewAxis,
    /// Helper geometry inside a preview.
    PreviewHelper,
    /// Material will be added.
    Add,
    /// Material will be taken away.
    Remove,
    /// The face will change.
    Modify,
    /// The face is a reference and does not change.
    Reference,
    /// What is selected.
    Selected,
    /// Attention is here: under the pointer.
    Highlight,
    /// Working right now: a handle being dragged.
    Active,
    /// A handle of a command that can be dragged.
    Handle,
    /// A handle of a command lying on a face or in the view at rest: an arrow or a ring of the tool in hand.
    HandleFace,
    /// The snap point under the pointer.
    Snap,
    /// The ring about a snap point, in the colour of emphasis.
    SnapRing,
    /// The geometry of the clipboard: a copy waiting for its base point, an insert following the pointer.
    Clip,
    /// Where the cursor snapped to a point of a sketch, a middle or a centre (yellow in the factory schemes).
    SnapEnd,
    /// Where the cursor snapped to a place two curves cross.
    SnapCrossing,
    /// Where the cursor snapped onto a curve.
    SnapOnCurve,
    /// Where the cursor snapped onto an axis of the sheet.
    SnapAxis,
    /// Where the cursor snapped to a node of the grid.
    SnapGrid,
    /// The measuring line.
    Measure,
    /// The cut line of a split.
    CutLine,
    /// A corner of a sketch as a fillet or a chamfer would leave it, at the point under the pointer: not in the set
    /// yet, a click there names it (amber in the factory schemes). The copy an offset of a sketch would make on the
    /// side of the pointer, before a click fixes the side, is drawn in it too.
    CornerUnderPointer,
    /// A corner of a sketch in the set of the fillet or the chamfer in hand, as the value typed would leave it: one
    /// answer cuts them all, so every corner of the set is drawn in it, and only the corner under the pointer not yet
    /// named in [`OverlayRole::CornerUnderPointer`] (violet in the factory schemes). The copy of an offset whose side a
    /// click fixed is drawn in it too.
    CornerInSet,
    /// The X axis of a gizmo.
    AxisX,
    /// The Y axis of a gizmo.
    AxisY,
    /// The Z axis of a gizmo.
    AxisZ,
    /// A sketch line shown in the model.
    SketchLine,
    /// Construction geometry of a sketch.
    SketchConstruction,
    /// A curve of a sketch a projection that follows its body lays, as geometry.
    SketchFollowsBody,
    /// A curve of a sketch a projection that follows its body lays, as construction.
    SketchFollowsBodyConstruction,
    /// A line of a sketch at rest in the flat view of its sheet, where its lines are its contours.
    ContourIdle,
    /// A closed contour of a sketch under the pointer.
    ContourHover,
    /// A closed contour of a sketch picked: the profile of an operation.
    ContourProfile,
    /// A text of a sketch, by the outlines of its letters, on the sheet of the sketch.
    Annotation,
    /// The words of a note of a sketch, a remark of the person's that is no geometry.
    Note,
    /// A sketch, or a closed contour of it, selected: the whole of it lit in the colour of a selection made in the
    /// tree, apart from the orange of a selected face.
    SketchSelected,
    /// A point of the open sketch some motion its constraints allow still moves (yellow in the factory schemes).
    SketchPointFree,
    /// A point of the open sketch its constraints hold (green in the factory schemes).
    SketchPointHeld,
    /// A point of the open sketch while its constraints argue: none of them stands where it should.
    SketchPointArguing,
    /// The badge of a constraint that argues with the others.
    BadgeArguing,
    /// A dimension that argues with the others.
    DimensionArguing,
    /// A line of the open sketch held by its constraints.
    SketchLineHeld,
    /// A line of the open sketch with a point still free.
    SketchLineFree,
    /// A line of the open sketch while its constraints argue.
    SketchLineArguing,
    /// A dimension that drives the geometry.
    Dimension,
    /// A driven dimension.
    DimensionDriven,
    /// The dimension under the pointer, whether it drives or not: drawn in the colour of emphasis.
    DimensionUnderPointer,
    /// The square of the badge of a tie of a sketch: a constraint, or a tie a drawing would lay (green in the factory
    /// schemes).
    Badge,
    /// The drawing of a tie on the square of its badge (white in the factory schemes).
    BadgeMark,
    /// The tangent handle of a node of a spline at rest: its stem and its dot (green in the factory schemes).
    SplineHandle,
    /// The ring about the dot of a tangent handle of a spline (dark green in the factory schemes).
    SplineHandleRing,
    /// The square of the badge of a constraint of a sketch that is selected (amber in the factory schemes).
    BadgePicked,
    /// The square of the badge of a constraint of a sketch under the pointer (blue in the factory schemes).
    BadgeUnderPointer,
    /// The stock of a setup of a machining, drawn see-through over the parts in it.
    Stock,
    /// An edge of a part in the stock of a simulation, seen through it.
    PartInStock,
    /// A cut of a toolpath.
    PathCut,
    /// A rapid of a toolpath.
    PathRapid,
    /// A lead of a toolpath into or out of a pass.
    PathLead,
    /// A plunge of a toolpath.
    PathPlunge,
    /// Any run of a toolpath set aside: another path is selected.
    PathAside,
    /// A joint on its own.
    Joint,
    /// A joint under the pointer.
    JointHover,
    /// The backing of a glyph standing over the bodies, so its mark reads on any face behind it.
    GlyphBacking,
    /// A grounded component.
    Grounded,
    /// A plane that can be picked.
    Plane,
    /// The fill of a plane over the view: a plane a pick takes, the plane cutting the view.
    PlaneFill,
    /// A datum plane at rest, by its outline.
    PlaneIdle,
    /// The normal of a datum plane.
    PlaneNormal,
    /// A datum axis.
    DatumAxis,
    /// A datum point.
    DatumPoint,
    /// The main text over the view.
    Caption,
    /// Explanatory text over the view.
    CaptionDim,
    /// A warning.
    Warning,
    /// An error.
    Error,
    /// What a refusal names over the view: an edge a blend stopped at, in the colour of a refusal said in words.
    Refusal,
    /// What a command takes beyond what is picked: the edges a blend reaches along the tangent chain of a pick.
    Taken,
    /// What a slot holds in a set other than the one picked into now: the edges of the other sets of a blend whose
    /// edges take sizes of their own, muted beside the edges of the set at hand.
    OtherSet,
}

impl OverlayRole {
    /// THE ROLE OF AN AXIS: the colour of everything drawn along or about it - an arrow or a ring of a gizmo, the
    /// caption of its number in the box.
    #[must_use]
    pub fn of_axis(axis: qymcad_doc::Axis3) -> OverlayRole {
        match axis {
            qymcad_doc::Axis3::X => OverlayRole::AxisX,
            qymcad_doc::Axis3::Y => OverlayRole::AxisY,
            qymcad_doc::Axis3::Z => OverlayRole::AxisZ,
        }
    }
}

/// A small drawing in logical points about its anchor, x to the right and y down: the same pieces on every painter.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct GlyphShape {
    /// The pieces, the first drawn first.
    pub pieces: Vec<GlyphPiece>,
}

/// The look of a cross with a ring about its crossing, logical points: the half length of an arm and its stroke, the
/// radius of the ring and its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossLook {
    /// The half length of an arm.
    pub arm: f64,
    /// The stroke of an arm.
    pub arm_width: f64,
    /// The radius of the ring.
    pub ring: f64,
    /// The stroke of the ring.
    pub ring_width: f64,
}

impl Overlay {
    /// THE MARK OF A PLACE A CLICK TOOK, `at` in the world: a dot in a ring, each of its own colour, over everything -
    /// the corner the origin of a sketch is seated at, the place a cut begins at.
    #[must_use]
    pub fn snap_mark(at: Point3) -> Vec<Overlay> {
        let one = |piece, role| Overlay::Glyph {
            at: Anchor::World { at, shift: ScreenVec::ZERO },
            glyph: Arc::new(GlyphShape { pieces: vec![piece] }),
            role,
        };
        let ring = GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: SNAP_RING, width: SNAP_RING_WIDTH };
        vec![
            one(GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: SNAP_DOT }, OverlayRole::Snap),
            one(ring, OverlayRole::SnapRing),
        ]
    }
}

/// The radius of the dot of the mark of a place taken, points, and of the ring about it with its stroke: seen at a
/// glance over a corner of a face, the corner still read through them.
const SNAP_DOT: f64 = 4.0;
/// See [`SNAP_DOT`].
const SNAP_RING: f64 = 6.5;
/// See [`SNAP_DOT`].
const SNAP_RING_WIDTH: f64 = 1.5;

impl GlyphShape {
    /// A CROSS WITH A RING ABOUT ITS CROSSING, as `look` sizes it: an arm across and an arm up, both through the
    /// anchor, and the ring about it. What a datum point and the base point of a copy are drawn with.
    #[must_use]
    pub fn cross(look: CrossLook) -> GlyphShape {
        let arm = |x: f64, y: f64| GlyphPiece::Line {
            points: vec![ScreenVec { x: -x, y: -y }, ScreenVec { x, y }],
            width: look.arm_width,
        };
        GlyphShape {
            pieces: vec![
                arm(look.arm, 0.0),
                arm(0.0, look.arm),
                GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: look.ring, width: look.ring_width },
            ],
        }
    }
}

/// One piece of a glyph.
#[derive(Clone, Debug, PartialEq)]
pub enum GlyphPiece {
    /// A polyline.
    Line {
        /// The points, from the anchor.
        points: Vec<ScreenVec>,
        /// The width, logical points.
        width: f64,
    },
    /// A filled convex polygon.
    Fill {
        /// The corners in order, from the anchor.
        corners: Vec<ScreenVec>,
    },
    /// A circle.
    Ring {
        /// The centre, from the anchor.
        centre: ScreenVec,
        /// The radius, logical points.
        radius: f64,
        /// The width, logical points.
        width: f64,
    },
    /// A filled disc.
    Disc {
        /// The centre, from the anchor.
        centre: ScreenVec,
        /// The radius, logical points.
        radius: f64,
    },
}

/// A layout drawn over the view and hit by the pick from the same value: handles, glyphs, dimension lines and their
/// captions. The maker of the layout implements it over the value it hands the pick, so what is drawn is what is hit.
pub trait DrawLayout: Send + Sync + Debug {
    /// The marks of the layout, in screen space ([`Overlay::ScreenLines`], [`Anchor::Screen`]); a mark the layout does
    /// not show is not among them.
    fn marks(&self) -> Vec<Overlay>;
}

/// HOW A CAPTION IS LETTERED and which point of it stands on its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lettered {
    /// A caption of the program (the value of a dimension), its middle on the point.
    Caption {
        /// The size of its letters, points: the size the settings give the labels of dimensions, 13 by factory.
        points: f64,
    },
    /// A person's own words (a note, and the words of one following the pointer): 14 points, their bottom left corner
    /// on the point, as the released sheet wrote a note (`Align2::LEFT_BOTTOM`, 14 px). Drawn centred at 13 points in
    /// the box a click takes it by, the words "todo" of a note stood 13.9 px left of its place and 7.5 px below it.
    Words,
    /// The number of a point of a sketch: 10 points of the monospace face, its bottom left corner on the point, as the
    /// released sheet numbered the points (`FontId::monospace(10.0)`, `Align2::LEFT_BOTTOM`).
    Number,
}

/// What the interface is asked to letter.
#[derive(Clone, Copy, Debug)]
pub struct LetterAsk<'a> {
    /// What the caption says.
    pub phrase: &'a Phrase,
    /// How it is lettered: the interface sizes it by this.
    pub lettered: Lettered,
    /// What it means: the interface may choose its weight by it.
    pub role: OverlayRole,
    /// Pixels per logical point of the picture.
    pub px_per_point: f64,
}

/// A caption lettered by the interface: how much of each pixel of its box the letters cover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letters {
    size: PixelSize,
    coverage: Vec<u8>,
}

impl Letters {
    /// The letters of a box of `size`, `coverage` row after row from the top left, 0 nothing and 255 whole.
    ///
    /// # Errors
    /// The refusals of the size ([`PixelSize::checked`]) and [`PictureRefused::Mismatch`] when the coverage is not one
    /// per pixel.
    pub fn new(size: PixelSize, coverage: Vec<u8>) -> Result<Letters, PictureRefused> {
        size.holds(coverage.len())?;
        Ok(Letters { size, coverage })
    }

    /// The size of the box.
    #[must_use]
    pub fn size(&self) -> PixelSize {
        self.size
    }

    /// The coverage, row after row.
    #[must_use]
    pub fn coverage(&self) -> &[u8] {
        &self.coverage
    }
}

/// The door through which the interface letters captions: the words of the person's language, in the interface's
/// font, measured there. A module has no words; the renderer only lays what it is given.
pub trait Lettering {
    /// The letters of a caption; `None` when this lettering draws no captions.
    fn letter(&self, ask: &LetterAsk<'_>) -> Option<Letters>;
}

/// A lettering that draws no captions: for a picture without words (a thumbnail, a check of the geometry).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLetters;

impl Lettering for NoLetters {
    fn letter(&self, _ask: &LetterAsk<'_>) -> Option<Letters> {
        None
    }
}

/// How a shape laid over the view as a veil is drawn - a plane ([`plane_sheet`]), a box ([`box_veil`]): its fill and
/// its outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VeilLook {
    /// What the fill means.
    pub fill: OverlayRole,
    /// How much of the model beneath the fill shows through.
    pub cover: Cover,
    /// What the outline means.
    pub outline: OverlayRole,
    /// The width of the outline, points.
    pub width: f64,
}

/// A BOX LAID OVER THE VIEW, `span` of the frame `stands`: its sides filled as a veil the model reads through - those
/// facing the eye, as every fill lays them - and its twelve edges over them, both hidden where the model stands in
/// front. The stock of a setup is laid so, and a click passes through it. Its sides are the triangles of
/// [`qymcad_mesh::Mesh::cuboid`], the one box mesh; nothing for a span no mesh holds.
#[must_use]
pub fn box_veil(span: Span3, stands: Placement, look: VeilLook) -> Vec<Overlay> {
    let Ok(mesh) = qymcad_mesh::Mesh::cuboid(span) else { return Vec::new() };
    let triangles: Arc<[Triangle3]> = mesh.placed_triangles().map(|triangle| triangle.moved(stands)).collect();
    let stroke = Stroke { width: look.width, dash: Dash::Solid, depth: OverDepth::Hidden };
    let lines = |points: Vec<Point3>| Overlay::Lines { space: Space::World, points, role: look.outline, stroke };
    // the corners as [`Span3::corners`] gives them: bit 1 takes the far x, bit 2 the far y, bit 4 the far z - the
    // bottom and the top run round, and four risers join them
    let c = span.corners().map(|corner| stands.point(corner));
    let mut overlays = vec![
        Overlay::Triangles {
            space: Space::World,
            triangles,
            role: look.fill,
            cover: look.cover,
            depth: OverDepth::Hidden,
        },
        lines(vec![c[0], c[1], c[3], c[2], c[0]]),
        lines(vec![c[4], c[5], c[7], c[6], c[4]]),
    ];
    overlays.extend((0..4).map(|corner| lines(vec![c[corner], c[corner + 4]])));
    overlays
}

/// `triangles` each laid both ways round: a sheet with no inside reads from behind as well, where a fill lays only a
/// triangle facing the eye - a plane a pick lit, the ghost of a rounding refused.
#[must_use]
pub fn both_ways(triangles: &[Triangle3]) -> Vec<Triangle3> {
    triangles
        .iter()
        .flat_map(|t| {
            let [a, b, c] = t.corners;
            [*t, Triangle3 { corners: [a, c, b] }]
        })
        .collect()
}

/// A PLANE LAID OVER THE VIEW at the four `corners` of its square, in order round it: the fill on both sides, so it
/// reads from behind as well, and the outline over it, both over everything, as the released painter drew a plane a
/// pick lit and the plane cutting the view with no test of depth.
#[must_use]
pub fn plane_sheet(corners: [Point3; 4], look: VeilLook) -> Vec<Overlay> {
    let [a, b, c, d] = corners;
    let triangles: Arc<[Triangle3]> =
        Arc::from(both_ways(&[Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [a, c, d] }]));
    let stroke = Stroke { width: look.width, dash: Dash::Solid, depth: OverDepth::OnTop };
    vec![
        Overlay::Triangles {
            space: Space::World,
            triangles,
            role: look.fill,
            cover: look.cover,
            depth: OverDepth::OnTop,
        },
        Overlay::Lines { space: Space::World, points: vec![a, b, c, d, a], role: look.outline, stroke },
    ]
}
