//! The handles of the tool in hand, laid out once on the screen and both drawn and hit from that one layout. The one
//! job owned here: where an arrow or a ring of a tool stands on the screen, and how far a drag of it moves the field it
//! drives, in the field's own quantity.
//!
//! An arrow is 60 points long where its direction lies across the sight and shorter as it turns towards the eye, a
//! ring 42 points round its axis, so a handle stays the size of the hand however the view is zoomed; the ring stands
//! inside the arrows, so the ball at an arrow's tip stands clear of the rings while the arrow lies across the sight;
//! where a ring and an arrow both reach the pointer the pick takes the arrow. Only the handles of the fields the box
//! shows are laid: a handle of a field the tool hides would drive a value the person cannot see. The arrows of the
//! first legs of a chamfer are laid where the preview's kernel lays each leg, one an edge, clicked to flip that edge.
//!
//! Each handle is drawn by its look, in the colours and widths a person knows them by: a handle of a command in
//! the colour of a handle on a face, ring 1.6 points, arrow 2.5, ball 5, and the one dragged in the colour of the
//! hover, ring 2.8, arrow 3.5, ball 6; an arrow or a ring of the move gizmo in the colour of its axis, ring 1.3,
//! arrow 2.5, ball 5, the one dragged ring 2.8, arrow 4, ball 7.5; a freedom of a joint its ring in the colour of what
//! is active, 1.8 points, 3.2 dragged, its arrow in the colour of a preview, 2.5 and ball 5, 4 and 7.5 dragged.

use qymcad_math::{Point3, Unit3};
use qymcad_pick::{
    ElementId, ElementRole, HitLayout, HitShape, LayoutElement, LayoutId, Reach, ScreenSegment, Showing,
};
use qymcad_raster::{Anchor, DrawLayout, GlyphPiece, GlyphShape, Overlay, OverlayRole, Stroke};
use qymcad_select::Modifiers;
use qymcad_settings::GizmoSize;
use qymcad_tool::{HandleClick, HandleItem, HandleKey, HandleKind, HandleLook, HandleMove, HandleRate, ToolView};
use qymcad_view::{ArrowAt, Camera, ScreenPoint, ScreenVec};

use crate::ScreenMove;

/// The number of the layout of the tool's handles, among the layouts drawn over the view. The other layouts of the
/// 3D view (the badges of joints, the rings of a gizmo) are numbered by their makers from 2 up.
pub const TOOL_HANDLES: LayoutId = LayoutId { number: 1 };

/// The length of an arrow across the sight, points.
const ARROW_LENGTH: f64 = 60.0;
/// The radius of a ring, points: inside the arrows, so the ball at an arrow's tip stands clear of every ring.
const RING_RADIUS: f64 = 42.0;
/// The chords a ring is laid as: 48 keep a ring of 42 points within a third of a point of the circle.
const RING_CHORDS: u32 = 48;
/// How a handle of a command is drawn, at rest and dragged.
const COMMAND: Widths =
    Widths { rest: Weight { ring: 1.6, arrow: 2.5, ball: 5.0 }, hot: Weight { ring: 2.8, arrow: 3.5, ball: 6.0 } };
/// How an arrow or a ring of the move gizmo is drawn, at rest and dragged.
const GIZMO: Widths =
    Widths { rest: Weight { ring: 1.3, arrow: 2.5, ball: 5.0 }, hot: Weight { ring: 2.8, arrow: 4.0, ball: 7.5 } };
/// How a freedom of a joint is drawn, at rest and dragged.
const FREEDOM: Widths =
    Widths { rest: Weight { ring: 1.8, arrow: 2.5, ball: 5.0 }, hot: Weight { ring: 3.2, arrow: 4.0, ball: 7.5 } };
/// A length on the screen under this many points is none: a degenerate camera.
const NO_LENGTH: f64 = 1e-9;

/// One handle as laid on the screen.
#[derive(Clone, Debug, PartialEq)]
struct Laid {
    handle: HandleKey,
    shape: Shape,
    look: HandleLook,
    held: Held,
    /// How much of its field a unit dragged moves.
    rate: HandleRate,
    /// Which value of its slot it stands for.
    item: HandleItem,
    /// Whether it drags or is only clicked.
    press: Press,
}

/// What a press on a handle does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// It drags the handle's field.
    Drags,
    /// It is only clicked: a drag of it moves nothing.
    Clicked,
}

/// Whether the pointer holds a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// At rest.
    Rest,
    /// Dragged.
    Dragged,
}

/// The widths of a handle's lines and of its tip's ball, points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Weight {
    ring: f64,
    arrow: f64,
    ball: f64,
}

/// How a kind of handle is drawn at rest and dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Widths {
    rest: Weight,
    hot: Weight,
}

/// The colour and the widths a handle is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    role: OverlayRole,
    weight: Weight,
}

impl Laid {
    /// The colour and the widths of the handle, by its look, its kind and whether it is dragged.
    fn paint(&self) -> Paint {
        let ring = matches!(self.shape, Shape::Ring { .. });
        let (widths, role) = match self.look {
            HandleLook::Command if self.held == Held::Dragged => (COMMAND, OverlayRole::Highlight),
            HandleLook::Command => (COMMAND, OverlayRole::HandleFace),
            HandleLook::Axis(axis) => (GIZMO, OverlayRole::of_axis(axis)),
            HandleLook::Freedom if ring => (FREEDOM, OverlayRole::Active),
            HandleLook::Freedom => (FREEDOM, OverlayRole::Preview),
        };
        let weight = match self.held {
            Held::Rest => widths.rest,
            Held::Dragged => widths.hot,
        };
        Paint { role, weight }
    }
}

/// How a handle is laid.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// An arrow from `from` to `tip`; `per_mm` is the screen movement of a millimetre along it.
    Arrow { from: ScreenPoint, tip: ScreenPoint, per_mm: ScreenVec },
    /// A ring round `centre` laid through `rim`; `turn` is the sign of a turn about the axis seen on the screen.
    Ring { centre: ScreenPoint, rim: Vec<ScreenPoint>, turn: Turn },
    /// A ball at `at`, only clicked.
    Dot { at: ScreenPoint },
}

/// Which way a turn about a ring's axis goes on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    /// The axis points at the eye: counter-clockwise about it is counter-clockwise as seen.
    TowardsEye,
    /// The axis points away.
    AwayFromEye,
}

/// THE HANDLES OF THE TOOL IN HAND, laid on the screen by the camera of the frame: the value the pick hits
/// ([`HitLayout`]) and the painters draw ([`DrawLayout`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolHandles {
    laid: Vec<Laid>,
    elements: Vec<LayoutElement>,
}

/// THE ARROWS OF THE FIRST LEGS a handle of `view` flips ([`qymcad_tool::Drives::FlipsLeg`]): one at the middle of each
/// edge of the chamfer previewed - built or refused by the kernel - into the face its first leg lies on, as the kernel
/// lays it, laid in the frame of the part, placed where the part stands, each standing for its edge.
fn first_legs(view: &ToolView<'_>, camera: &Camera, scale: f64) -> Vec<Laid> {
    let Some(body) = view.legs else { return Vec::new() };
    let mut laid = Vec::new();
    for spec in view.spec.handles.iter().filter(|spec| matches!(spec.drives, qymcad_tool::Drives::FlipsLeg)) {
        for leg in &body.legs {
            let at = body.world.point(leg.at);
            let dir = body.world.rotation.apply_unit(leg.into);
            let item = HandleItem::Edge { edge: leg.edge };
            let Some(shape) = arrow(camera, Along { at, dir, scale }) else { continue };
            laid.push(Laid {
                handle: spec.key.clone(),
                shape,
                look: spec.look,
                held: held_of(view, &spec.key, item),
                rate: HandleRate::AsDragged,
                item,
                press: Press::Clicked,
            });
        }
    }
    laid
}

/// How the handle `handle` standing for `item` is drawn: hot while the pointer drags it - that handle at that value -
/// else at rest.
fn held_of(view: &ToolView<'_>, handle: &HandleKey, item: HandleItem) -> Held {
    let hot = view.dragged.is_some_and(|drag| drag.handle == handle && drag.item == item);
    if hot { Held::Dragged } else { Held::Rest }
}

/// How far off its foot an arrow is hit, points: past the reach of a handle (13 points), so a click on what the foot
/// stands on - the middle of an edge, the middle of a face - takes that and not the arrow.
const FOOT_GAP: f64 = 16.0;

/// Where the part of the arrow `arrow` that is hit starts: [`FOOT_GAP`] along it from its foot, at most half its length.
fn off_the_foot(arrow: ScreenSegment) -> ScreenPoint {
    let ScreenSegment { from, to: tip } = arrow;
    let along = tip.since(from);
    let length = along.length();
    if length <= NO_LENGTH {
        return from;
    }
    let gap = FOOT_GAP.min(0.5 * length) / length;
    from.moved(ScreenVec { x: along.x * gap, y: along.y * gap })
}

/// The element of the layout a handle laid `number`-th is hit by: its arrow's segment, its ring's rim or its ball.
fn element_of(number: usize, one: &Laid) -> LayoutElement {
    LayoutElement {
        id: ElementId { number: qymcad_value::count32(number) },
        shape: match &one.shape {
            Shape::Arrow { from, tip, .. } => match one.press {
                // an arrow only clicked answers at its tip, the ball drawn there: its shaft lies over the faces and
                // edges a person clicks (the first leg of a bevel along the middle of its edge takes the clicks on the
                // top beside it)
                Press::Clicked => HitShape::Dot(*tip),
                Press::Drags => HitShape::Segment(ScreenSegment {
                    from: off_the_foot(ScreenSegment { from: *from, to: *tip }),
                    to: *tip,
                }),
            },
            Shape::Ring { rim, .. } => HitShape::Polyline(rim.clone()),
            Shape::Dot { at } => HitShape::Dot(*at),
        },
        reach: Reach::Handle,
        shown: Showing::Shown,
        role: {
            let kind = match &one.shape {
                Shape::Arrow { .. } => HandleKind::Arrow,
                Shape::Ring { .. } => HandleKind::Ring,
                Shape::Dot { .. } => HandleKind::Dot,
            };
            match one.press {
                Press::Clicked => ElementRole::ClickedHandle(kind),
                Press::Drags => ElementRole::Handle(kind),
            }
        },
    }
}

impl ToolHandles {
    /// The handles of `view` as `camera` lays them, at the size of the settings: one element per handle the tool
    /// derived whose field the box shows (or that is only clicked), in the tool's order, the element's number its
    /// place among those laid. An arrow pointing at the eye is not laid.
    #[must_use]
    pub fn lay(view: &ToolView<'_>, camera: &Camera, size: GizmoSize) -> ToolHandles {
        let scale = scale_of(size);
        let shown = view.shown_fields();
        let mut laid = Vec::new();
        for place in &view.derived.handles {
            let Some(spec) = view.spec.handle(&place.handle) else { continue };
            // a handle only clicked moves no field: it stands where the tool lays it
            let press = if matches!(spec.drives, qymcad_tool::Drives::Clicked) { Press::Clicked } else { Press::Drags };
            let drives_shown =
                shown.iter().any(|field| spec.drives.moves(&field.key) && !view.derived.inactive.contains(&field.key));
            if press == Press::Drags && !drives_shown {
                continue;
            }
            let shape = match spec.kind {
                HandleKind::Arrow => arrow(camera, Along { at: place.at, dir: place.dir, scale }),
                HandleKind::Ring => Some(ring(camera, Along { at: place.at, dir: place.dir, scale })),
                HandleKind::Dot => Some(Shape::Dot { at: camera.project(place.at).screen }),
            };
            if let Some(shape) = shape {
                laid.push(Laid {
                    handle: place.handle.clone(),
                    shape,
                    look: spec.look,
                    held: held_of(view, &place.handle, place.item),
                    rate: place.rate,
                    item: place.item,
                    press,
                });
            }
        }
        laid.extend(first_legs(view, camera, scale));
        let elements = laid.iter().enumerate().map(|(number, one)| element_of(number, one)).collect();
        ToolHandles { laid, elements }
    }

    /// The handle of the element `element` clicked, and what it stands for.
    #[must_use]
    pub fn clicked(&self, element: ElementId) -> Option<HandleClick> {
        self.laid_at(element).map(|one| HandleClick { handle: one.handle.clone(), item: one.item })
    }

    /// Where the arrow of the element `element` is drawn from: its foot on the screen, the point of the model it stands
    /// at - for a ball its middle, the point it stands on. The part of an arrow that is hit starts further along (16
    /// points); a view held still about the arrow holds its foot. `None` for a ring or no handle of this layout.
    #[must_use]
    pub fn foot(&self, element: ElementId) -> Option<ScreenPoint> {
        match &self.laid_at(element)?.shape {
            Shape::Arrow { from, .. } | Shape::Dot { at: from } => Some(*from),
            Shape::Ring { .. } => None,
        }
    }

    /// The handle of the element `element`.
    #[must_use]
    pub fn handle(&self, element: ElementId) -> Option<&HandleKey> {
        self.laid_at(element).map(|one| &one.handle)
    }

    /// How far a drag of `element` by `moved` drives its field: millimetres along an arrow, the screen movement read
    /// along the arrow's own direction on the screen; degrees about a ring's axis by the right hand, positive
    /// counter-clockwise looking from the axis' tip (seen on the screen: counter-clockwise when the axis points at
    /// the eye, clockwise when it points away). `None` for a ball, which drags nothing, or no handle of this layout.
    #[must_use]
    pub fn moved(&self, element: ElementId, moved: ScreenMove, held: Modifiers) -> Option<HandleMove> {
        let one = self.laid_at(element)?;
        let by = match &one.shape {
            Shape::Arrow { per_mm, .. } => {
                let length = per_mm.x * per_mm.x + per_mm.y * per_mm.y;
                if length <= NO_LENGTH {
                    return None;
                }
                let d = moved.to.since(moved.from);
                (d.x * per_mm.x + d.y * per_mm.y) / length
            }
            Shape::Ring { centre, turn, .. } => {
                let a = moved.from.since(*centre);
                let b = moved.to.since(*centre);
                // Seen on the screen, whose y runs down, a positive cross product is a clockwise turn.
                let seen = (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y).to_degrees();
                match turn {
                    Turn::TowardsEye => -seen,
                    Turn::AwayFromEye => seen,
                }
            }
            // a ball drags nothing
            Shape::Dot { .. } => return None,
        };
        let by = match one.rate {
            HandleRate::AsDragged => by,
            HandleRate::Scaled { per } => by * per,
        };
        Some(HandleMove { handle: one.handle.clone(), by, held, item: one.item })
    }

    fn laid_at(&self, element: ElementId) -> Option<&Laid> {
        usize::try_from(element.number).ok().and_then(|at| self.laid.get(at))
    }
}

/// Where a handle stands and how large it is laid: at `at`, along or about `dir`, its size times `scale`.
#[derive(Clone, Copy)]
struct Along {
    at: Point3,
    dir: Unit3,
    scale: f64,
}

/// How much larger than the small handles the size `size` lays them: medium by two fifths, large by four fifths -
/// arrows of 60, 84 and 108 points, rings of 42, 59 and 76 points in radius. Each step grows the part of an arrow that
/// is hit, past its gap of 16 points off the foot, from 44 to 68 and 92 points: half again and twice the small one, so
/// a pointer that missed the small one lands on the next.
fn scale_of(size: GizmoSize) -> f64 {
    match size {
        GizmoSize::Small => 1.0,
        GizmoSize::Medium => 1.4,
        GizmoSize::Large => 1.8,
    }
}

/// An arrow at `at` along `dir`: as long as 60 points of the sight across times the scale, foreshortened as `dir`
/// turns to the eye; `None` when it points at the eye.
fn arrow(camera: &Camera, handle: Along) -> Option<Shape> {
    let Along { at, dir, scale } = handle;
    let laid = camera.screen_arrow(ArrowAt { at, dir, points: ARROW_LENGTH * scale })?;
    Some(Shape::Arrow { from: laid.from, tip: laid.tip, per_mm: laid.per_mm })
}

/// A ring at `at` about `dir`, its radius times the scale.
fn ring(camera: &Camera, handle: Along) -> Shape {
    let Along { at, dir, scale } = handle;
    let radius = RING_RADIUS * scale / camera.points_per_mm(at);
    let u = dir.any_perpendicular().get();
    let v = dir.get().cross(u);
    let step = std::f64::consts::TAU / f64::from(RING_CHORDS);
    let rim = (0..=RING_CHORDS)
        .map(|k| {
            let angle = step * f64::from(k);
            camera.project(at + u * (radius * angle.cos()) + v * (radius * angle.sin())).screen
        })
        .collect();
    let towards_eye = dir.get().dot(camera.basis().forward.get()) < 0.0;
    let turn = if towards_eye { Turn::TowardsEye } else { Turn::AwayFromEye };
    Shape::Ring { centre: camera.project(at).screen, rim, turn }
}

impl HitLayout for ToolHandles {
    fn id(&self) -> LayoutId {
        TOOL_HANDLES
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl DrawLayout for ToolHandles {
    /// The rings first and the arrows over them, as on a body's gizmo: an arrow's ball stands inside the rings. Each
    /// handle is drawn by its look, the one dragged thicker; the one under the pointer is lit by the hover.
    fn marks(&self) -> Vec<Overlay> {
        let on_top = |width: f64| Stroke { depth: qymcad_raster::OverDepth::OnTop, ..Stroke::solid(width) };
        let mut rings = Vec::new();
        let mut marks = Vec::new();
        for one in &self.laid {
            let Paint { role, weight } = one.paint();
            match &one.shape {
                Shape::Arrow { from, tip, .. } => {
                    marks.push(Overlay::ScreenLines { points: vec![*from, *tip], role, stroke: on_top(weight.arrow) });
                    marks.push(ball(*tip, Paint { role, weight }));
                }
                Shape::Ring { rim, .. } => {
                    rings.push(Overlay::ScreenLines { points: rim.clone(), role, stroke: on_top(weight.ring) });
                }
                Shape::Dot { at } => marks.push(ball(*at, Paint { role, weight })),
            }
        }
        rings.extend(marks);
        rings
    }
}

/// The ball of a handle at `at` on the screen, painted by `paint`: the tip of an arrow, or a ball alone.
fn ball(at: ScreenPoint, paint: Paint) -> Overlay {
    let Paint { role, weight } = paint;
    let glyph = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: weight.ball }] };
    Overlay::Glyph { at: Anchor::Screen(at), glyph: std::sync::Arc::new(glyph), role }
}

#[cfg(test)]
mod tests;
