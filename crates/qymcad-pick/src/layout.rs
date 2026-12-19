//! Things drawn over the view that the pointer takes: handles, glyphs, badges, dimension lines and captions, notes.
//! The one job owned here: a drawn thing is hit where it is drawn, from the same value.
//!
//! The drawing paints the [`LayoutElement`]s of a [`HitLayout`] and the pick hits the same elements; neither lays them
//! out again. Reported behaviour: the line of a horizontal or vertical distance was drawn level with the points while
//! the click looked for it square to the line between them, so the drawn line could not be clicked and an undrawn one
//! could; badges hidden by the "show constraints" switch were drawn from one list and hit from another, and an
//! invisible badge took the click and lit. An element carries whether it is [`Showing::Shown`]; one that is not is
//! never hit.

use qymcad_doc::{AnyId, ConstraintRec, EntityRec, Id, NoteRec, SketchRec};
use qymcad_math::{Angle, Best};
use qymcad_view::{ScreenPoint, ScreenRect, ScreenVec};
use serde::{Deserialize, Serialize};

use crate::screen::{to_polyline, to_rect};
use crate::{Hit, Reach, ReachTable, ScreenSegment, SketchHit, Wants};

/// Which layout an element belongs to: the tool or the drawing that made the layout numbers its layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LayoutId {
    /// The number the maker gave it.
    pub number: u32,
}

/// Which element of its layout an element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ElementId {
    /// The number the maker gave it.
    pub number: u32,
}

/// Whether an element is drawn. One that is not drawn is not hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Showing {
    /// Drawn, and hit.
    Shown,
    /// Not drawn, and not hit.
    Hidden,
}

/// A text box turned about its middle: a caption laid along a slanted dimension line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelBox {
    /// The middle of the box.
    pub centre: ScreenPoint,
    /// The full width (along the text) and height (across it).
    pub size: ScreenVec,
    /// The turn of the text from the screen's rightward direction, positive clockwise as seen (y runs down).
    pub turn: Angle,
}

/// The drawn shape of an element.
#[derive(Clone, Debug, PartialEq)]
pub enum HitShape {
    /// A point: an arrow tip, the middle of a badge.
    Dot(ScreenPoint),
    /// A straight piece: an arrow, the line of a dimension.
    Segment(ScreenSegment),
    /// A run of straight pieces: a ring laid as chords.
    Polyline(Vec<ScreenPoint>),
    /// A level box: a note, a badge.
    Box(ScreenRect),
    /// A turned text box: the caption of a dimension.
    Label(LabelBox),
}

impl HitShape {
    /// How far `p` is from the shape: nought inside a box.
    #[must_use]
    pub fn distance(&self, p: ScreenPoint) -> f64 {
        match self {
            HitShape::Dot(at) => at.distance(p),
            HitShape::Segment(segment) => segment.distance_to(p),
            HitShape::Polyline(points) => to_polyline(p, points),
            HitShape::Box(rect) => to_rect(p, *rect),
            HitShape::Label(label) => label_distance(*label, p),
        }
    }
}

/// How far `p` is from a turned text box: the pointer is turned into the frame of the text and measured to the level
/// box there.
fn label_distance(label: LabelBox, p: ScreenPoint) -> f64 {
    let d = p.since(label.centre);
    let (sin, cos) = label.turn.to_radians().sin_cos();
    let local = ScreenPoint { x: d.x * cos + d.y * sin, y: -d.x * sin + d.y * cos };
    let half = ScreenVec { x: 0.5 * label.size.x.abs(), y: 0.5 * label.size.y.abs() };
    let rect = ScreenRect { min: ScreenPoint { x: -half.x, y: -half.y }, max: ScreenPoint { x: half.x, y: half.y } };
    to_rect(local, rect)
}

/// What a handle is: an arrow drags a length, a ring an angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HandleKind {
    /// An arrow: drags a length.
    Arrow,
    /// A ring: drags an angle.
    Ring,
    /// A ball standing on a point: only clicked, it names that point - a point of the box of a stock the zero of a
    /// setup is put at.
    Dot,
}

/// What an element stands for, which decides the hit it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElementRole {
    /// A handle of the tool in hand, an arrow or a ring: gives [`Hit::Handle`]. Handles are looked at before every
    /// other element (the ball at an arrow's tip stands inside the rings and over the geometry it drives), an arrow
    /// before a ring.
    Handle(HandleKind),
    /// A handle of the tool in hand only clicked, an arrow (the end a share counts from, the first leg of a bevel) or
    /// a ball (a point of the box of a stock): gives [`Hit::Handle`]; an arrow is looked at after every handle that
    /// drags, a ball before them.
    ClickedHandle(HandleKind),
    /// A glyph standing for a record of the document in the view (the badge of a joint at the middle of its ends):
    /// gives [`Hit::Glyph`] naming the record, so a click selects it and a double click reopens it.
    Glyph(AnyId),
    /// A part of a dimension of the sketch (its line or its caption): gives [`SketchHit::Dimension`].
    Dimension(Id<ConstraintRec>),
    /// The badge of a constraint of the sketch: gives [`SketchHit::Badge`].
    Badge(Id<ConstraintRec>),
    /// A note of the sketch: gives [`SketchHit::Note`].
    Note(Id<NoteRec>),
    /// The size caption of a circle or an arc: gives [`SketchHit::SizeCaption`].
    SizeCaption(Id<EntityRec>),
    /// The end of the tangent handle of a node of a spline, the element numbered as the node: gives
    /// [`SketchHit::Handle`].
    SplineHandle(Id<EntityRec>),
}

/// Whose a dimension laid out is: a dimension the sketch holds, which the pick hits, or the draft of one a tool is
/// laying, drawn where it will stand and never hit, being no record yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DimensionOf {
    /// A dimension the sketch holds.
    Record(Id<ConstraintRec>),
    /// The draft of one a tool is laying.
    Draft,
}

/// A part of a dimension the pick takes: its drawn shape and how far around it the pointer takes it.
pub(crate) struct DimPart {
    /// The drawn shape.
    pub(crate) shape: HitShape,
    /// How far around it the pointer takes it.
    pub(crate) reach: Reach,
}

impl DimensionOf {
    /// The elements of the parts of a dimension, numbered in their order, each standing for the dimension: none for a
    /// draft.
    pub(crate) fn elements(self, parts: impl IntoIterator<Item = DimPart>, shown: Showing) -> Vec<LayoutElement> {
        let DimensionOf::Record(id) = self else { return Vec::new() };
        parts
            .into_iter()
            .enumerate()
            .map(|(index, part)| LayoutElement {
                id: ElementId { number: qymcad_value::count32(index) },
                shape: part.shape,
                reach: part.reach,
                shown,
                role: ElementRole::Dimension(id),
            })
            .collect()
    }
}

/// One drawn element of a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutElement {
    /// Which element it is.
    pub id: ElementId,
    /// Where it is drawn.
    pub shape: HitShape,
    /// How far around its shape the pointer takes it.
    pub reach: Reach,
    /// Whether it is drawn.
    pub shown: Showing,
    /// What it stands for.
    pub role: ElementRole,
}

/// A set of drawn elements that the drawing paints and the pick hits from one value: handles, glyphs, badges,
/// dimension lines and captions, gizmo rings.
pub trait HitLayout {
    /// Which layout it is.
    fn id(&self) -> LayoutId;
    /// Its elements, in the order they are drawn: among two elements as near the pointer, the first is taken.
    fn elements(&self) -> &[LayoutElement];
}

/// A layout that is a plain list of elements: the badges of a sketch, the notes, the handles of a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementList {
    /// Which layout it is.
    pub id: LayoutId,
    /// The elements.
    pub elements: Vec<LayoutElement>,
}

impl HitLayout for ElementList {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

/// What the layouts of a sheet are asked.
pub(crate) struct LayoutAsk<'a> {
    /// The pointer.
    pub(crate) at: ScreenPoint,
    /// What the tool takes.
    pub(crate) wants: &'a Wants,
    /// The radii.
    pub(crate) reach: &'a ReachTable,
    /// The sketch whose sheet the layouts are drawn over: the sketch hits name it. `None` over the 3D view, where an
    /// element standing for something of a sketch has no sketch to name and gives no hit.
    pub(crate) sketch: Option<Id<SketchRec>>,
    /// The elements looked at: every one, or the handles only clicked.
    pub(crate) roles: Roles,
}

/// Which elements of the layouts a pick looks at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Roles {
    /// Every element, by its rank.
    Every,
    /// The handles only clicked ([`ElementRole::ClickedHandle`]): what a click takes before what lies under it.
    ClickedOnly,
}

/// How an element found within its reach stands: its rank first, then how far; the lesser is taken (the order of the
/// fields is the order of the comparison).
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Standing {
    rank: Rank,
    off: f64,
}

/// The element of `layouts` the pointer takes, by the rank of its role ([`Rank`]) and the nearest within a rank; only
/// elements shown, within their reach, and giving a hit the tool takes.
pub(crate) fn layout_hit(layouts: &[&dyn HitLayout], ask: &LayoutAsk<'_>) -> Option<Hit> {
    let mut best = Best::least();
    for layout in layouts {
        for element in layout.elements() {
            if element.shown == Showing::Hidden
                || (ask.roles == Roles::ClickedOnly && !matches!(element.role, ElementRole::ClickedHandle(_)))
            {
                continue;
            }
            let Some(hit) = role_hit(element.role, layout.id(), element.id, ask.sketch) else { continue };
            if !ask.wants.takes(hit.kind()) {
                continue;
            }
            let off = element.shape.distance(ask.at);
            if off > ask.reach.px(element.reach).points {
                continue;
            }
            best.offer(Standing { rank: Rank::of(element.role), off }, hit);
        }
    }
    best.found()
}

/// WHICH ELEMENT A PRESS TAKES FIRST where several stand within reach, the first variant first: a ball of the tool in
/// hand, an arrow of it (the ball at an arrow's tip stands inside the rings and over the geometry it drives), a ring of
/// it, a note, the marks of the constraints (a dimension, a badge, a size caption, a glyph: the nearest of them), the
/// handle of a spline. The released sheet took a note before the label of a dimension and both before the handle of a
/// spline (`sketch_drag_start`, `sketch_select_click`); the released gizmos and handles of a command took an arrow
/// within reach before a ring nearer (`gizmo_hit`, `handle_at`: "the arrows before the rings").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// A ball of the tool in hand: a small mark on its point, taken before an arrow that passes over it on the screen
    /// (the balls of the points of the box of a stock under the arrows that grow and move it).
    ToolBall,
    /// An arrow of the tool in hand.
    ToolArrow,
    /// A ring of the tool in hand.
    ToolRing,
    /// An arrow of the tool in hand only clicked: under every handle that drags, so a press on arrows that stand
    /// along one line on the screen (the arrows of the points along an edge and the arrow of the end their shares
    /// count from) drags the one that drags.
    ToolClicked,
    /// A note.
    Note,
    /// A dimension, a badge, a size caption or a glyph.
    Mark,
    /// The handle of a spline.
    SplineHandle,
}

impl Rank {
    /// The rank of an element of `role`.
    fn of(role: ElementRole) -> Rank {
        match role {
            ElementRole::Handle(HandleKind::Arrow) => Rank::ToolArrow,
            ElementRole::Handle(HandleKind::Ring) => Rank::ToolRing,
            ElementRole::Handle(HandleKind::Dot) | ElementRole::ClickedHandle(HandleKind::Dot) => Rank::ToolBall,
            ElementRole::ClickedHandle(HandleKind::Arrow | HandleKind::Ring) => Rank::ToolClicked,
            ElementRole::Note(_) => Rank::Note,
            ElementRole::Glyph(_) | ElementRole::Dimension(_) | ElementRole::Badge(_) | ElementRole::SizeCaption(_) => {
                Rank::Mark
            }
            ElementRole::SplineHandle(_) => Rank::SplineHandle,
        }
    }
}

/// The hit an element of a role gives; `None` for an element of a sketch where no sketch is named.
fn role_hit(role: ElementRole, layout: LayoutId, element: ElementId, sketch: Option<Id<SketchRec>>) -> Option<Hit> {
    let on_sketch = |hit: SketchHit| sketch.map(|sketch| Hit::Sketch { sketch, hit });
    match role {
        ElementRole::Handle(_) | ElementRole::ClickedHandle(_) => Some(Hit::Handle { layout, element }),
        ElementRole::Glyph(record) => Some(Hit::Glyph { layout, element, record }),
        ElementRole::Dimension(id) => on_sketch(SketchHit::Dimension(id)),
        ElementRole::Badge(id) => on_sketch(SketchHit::Badge(id)),
        ElementRole::Note(id) => on_sketch(SketchHit::Note(id)),
        ElementRole::SizeCaption(id) => on_sketch(SketchHit::SizeCaption(id)),
        ElementRole::SplineHandle(spline) => on_sketch(SketchHit::Handle { spline, node: element.number }),
    }
}
