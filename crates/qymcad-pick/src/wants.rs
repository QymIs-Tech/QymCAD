//! What the tool in hand takes. The one job owned here: the declared wish of a tool, read by the pick (which hits to
//! look for) and by the selection (what selected before the tool it takes at once).
//!
//! The pick looks only for what is wished for: a tool that takes curves is not stopped by a point lying on the curve,
//! and a tool that takes faces is never handed an edge.

use qymcad_doc::{AnyId, ItemRef, TopoKind};
use qymcad_select::{Accepts, Picked};

/// What of a sketch a tool takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SketchKind {
    /// A point, the origin among them.
    Point,
    /// A curve (by its line, or by the size caption of a circle or an arc).
    Curve,
    /// The middle of a line.
    Midpoint,
    /// A quadrant of a round curve.
    Quadrant,
    /// A place two curves cross.
    Crossing,
    /// A node of the grid.
    GridNode,
    /// A text.
    Text,
    /// A note.
    Note,
    /// A dimension.
    Dimension,
    /// The badge of a constraint.
    Badge,
    /// The tangent handle of a node of a spline.
    Handle,
    /// An axis of the sheet.
    Axis,
}

impl SketchKind {
    /// Every kind, for the tables that must cover them all.
    pub const ALL: [SketchKind; 12] = [
        SketchKind::Point,
        SketchKind::Curve,
        SketchKind::Midpoint,
        SketchKind::Quadrant,
        SketchKind::Crossing,
        SketchKind::GridNode,
        SketchKind::Text,
        SketchKind::Note,
        SketchKind::Dimension,
        SketchKind::Badge,
        SketchKind::Handle,
        SketchKind::Axis,
    ];
}

/// One kind of thing a tool takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WantKind {
    /// A face of a body.
    Face,
    /// An edge of a body.
    Edge,
    /// A sharp edge of a body: one where two faces meet at an angle. The seam of a round face and the line a blend
    /// meets its faces along are not offered, as the released fillet and chamfer offered only sharp edges
    /// (`refresh_edges`). A tool that takes [`WantKind::Edge`] takes every edge.
    SharpEdge,
    /// The inside of a window going through a body, where no face is under the pointer, taken as the edge of its rim
    /// nearest the pointer: a hit is an edge, as of [`WantKind::Edge`].
    Opening,
    /// A vertex at a corner: the end of an edge that is neither closed nor smooth. The end of a seam is no corner.
    /// Reported behaviour: the rim of a hole took a "vertex" where its seam starts.
    Corner,
    /// Any vertex, the ends of seams and smooth edges included; asked for explicitly by a tool that needs them.
    AnyVertex,
    /// A whole body or component; a face, an edge or a vertex of a body is taken as its body.
    Body,
    /// A sheet lying on a face of a body is taken before the face, as the face or the body the tool takes: the released
    /// Part put the sheets first under the pointer for a tool that takes a sheet lying on the face of the part
    /// (`sheets_come_first`: a stitch, the sheet of a trim, the surface of a replacement once its faces are taken), and
    /// the body first for every other.
    SheetFirst,
    /// A plane: a base plane, a datum plane.
    Plane,
    /// A datum plane only: what a click with nothing in hand takes. The base planes are no thing of the view at rest
    /// (they are drawn only under the pointer of a tool that lays something on a plane), so a click on empty ground
    /// never takes one. A tool that takes [`WantKind::Plane`] takes a datum plane too.
    DatumPlane,
    /// An axis: a datum axis, a straight edge, the axis of a round face.
    Axis,
    /// A datum point.
    DatumPoint,
    /// Something of a sketch.
    Sketch(SketchKind),
    /// A closed contour of a sketch.
    Contour,
    /// A glyph of a layout.
    Glyph,
    /// A handle of a layout.
    Handle,
    /// A row of the tree. Which kinds of record a tool takes as rows it declares beside its wish: a row names a
    /// record, not a thing of the view.
    Row,
    /// A click where nothing is hit, taken as a point.
    Place(PlaceKind),
    /// A drag of the left button that begins on empty sheet, followed as a trail by the tool rather than drawn as the
    /// box of a selection: the fence of trim.
    Trail,
    /// What a workbench lays from its own section (the copy of a part a machining keeps, its faces and edges, its
    /// table), taken as the other kinds of the wish say. A wish without it takes nothing laid: a tool of the CAD
    /// builds on the bodies of the design, and a copy is none of them ([`Wants::takes_item`]).
    Laid,
}

/// A kind of place a tool takes a click on empty ground as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// A point of the sheet of the open sketch.
    Sheet,
    /// A point of space.
    Space,
}

/// Where a tool looks for what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PickScope {
    /// Only inside the component being edited: what lies outside is drawn as a ghost and is not taken.
    InContext,
    /// Anything shown.
    AnyVisible,
}

impl PickScope {
    /// Whether the scope takes a thing standing as `stands`: in the context only what stands in it, anything shown
    /// otherwise. The one rule the picker of a tool and a press with nothing in hand share.
    #[must_use]
    pub fn takes(self, stands: qymcad_scene::Standing) -> bool {
        match self {
            PickScope::AnyVisible => true,
            PickScope::InContext => stands == qymcad_scene::Standing::Own,
        }
    }
}

/// The declared wish of a tool: the kinds it takes and where it looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wants {
    /// The kinds taken.
    pub kinds: Vec<WantKind>,
    /// Where the tool looks.
    pub scope: PickScope,
}

impl Wants {
    /// Whether a hit of `kind` is taken. A tool that takes any vertex takes a corner too; one that takes sharp edges
    /// takes a hit of an edge, which the pick offers only on a sharp edge ([`Wants::sharp_edges_only`]).
    #[must_use]
    pub fn takes(&self, kind: WantKind) -> bool {
        self.kinds.contains(&kind)
            || (kind == WantKind::Corner && self.kinds.contains(&WantKind::AnyVertex))
            || (kind == WantKind::DatumPlane && self.kinds.contains(&WantKind::Plane))
            || (kind == WantKind::Edge && self.kinds.contains(&WantKind::SharpEdge))
    }

    /// Whether only the sharp edges are taken: the wish holds [`WantKind::SharpEdge`] and not [`WantKind::Edge`].
    #[must_use]
    pub fn sharp_edges_only(&self) -> bool {
        self.kinds.contains(&WantKind::SharpEdge) && !self.kinds.contains(&WantKind::Edge)
    }

    /// THE ONE RULE OF WHICH ITEM OF THE SCENE THE PICK MAY TAKE: one taken at all ([`qymcad_scene::Pickable`]), one
    /// its scope takes ([`PickScope::takes`]), and what a workbench lays only when the wish takes it
    /// ([`WantKind::Laid`]).
    #[must_use]
    pub fn takes_item(&self, item: &qymcad_scene::SceneItem) -> bool {
        let laid = matches!(item.item(), ItemRef::Laid(_));
        item.pickable() == qymcad_scene::Pickable::Taken
            && self.scope.takes(item.standing())
            && (!laid || self.takes(WantKind::Laid))
    }

    /// Whether anything of a sketch of `kind` is taken.
    #[must_use]
    pub fn takes_sketch(&self, kind: SketchKind) -> bool {
        self.takes(WantKind::Sketch(kind))
    }

    /// The kinds a selected thing may be taken as. A constraint may be a dimension or a badge and a vertex a corner
    /// or any vertex, which the selection alone does not tell apart; a face, an edge or a vertex of a body may also be
    /// taken as its body.
    fn kinds_of(picked: &Picked) -> Vec<WantKind> {
        let sketch = |kinds: &[SketchKind]| kinds.iter().map(|kind| WantKind::Sketch(*kind)).collect();
        match (picked.item, picked.sub) {
            // an element of a body of the CAD, or of the copy a workbench lays, which carries the names of its body
            (ItemRef::Body(_) | ItemRef::Laid(_), Some(sub)) => match sub.kind() {
                TopoKind::Face => vec![WantKind::Face, WantKind::Body],
                TopoKind::Edge => vec![WantKind::Edge, WantKind::Body],
                TopoKind::Vertex => vec![WantKind::Corner, WantKind::AnyVertex, WantKind::Body],
            },
            // what a workbench lays picked whole is taken as a body is
            (ItemRef::Body(_) | ItemRef::Laid(_), None) => vec![WantKind::Body],
            (ItemRef::Record(id), _) => match id {
                AnyId::SketchPoint(_) => sketch(&[SketchKind::Point]),
                AnyId::Entity(_) => sketch(&[SketchKind::Curve]),
                AnyId::Constraint(_) => sketch(&[SketchKind::Dimension, SketchKind::Badge]),
                AnyId::Text(_) => sketch(&[SketchKind::Text]),
                AnyId::Note(_) => sketch(&[SketchKind::Note]),
                AnyId::Contour(_) | AnyId::FreeContour(_) => vec![WantKind::Contour],
                AnyId::Plane(_) => vec![WantKind::Plane, WantKind::DatumPlane],
                AnyId::Axis(_) => vec![WantKind::Axis],
                AnyId::Point(_) => vec![WantKind::DatumPoint],
                AnyId::Component(_) => vec![WantKind::Body],
                AnyId::Param(_)
                | AnyId::Sketch(_)
                | AnyId::Figure(_)
                | AnyId::Pattern(_)
                | AnyId::Projection(_)
                | AnyId::Offset(_)
                | AnyId::Node(_)
                | AnyId::Connector(_)
                | AnyId::Joint(_)
                | AnyId::Mate(_)
                | AnyId::Relation(_)
                | AnyId::CompPattern(_)
                | AnyId::ExternalRef(_)
                | AnyId::Source(_) => Vec::new(),
            },
        }
    }
}

impl Accepts for Wants {
    fn accepts(&self, picked: &Picked) -> bool {
        let laid = matches!(picked.item, ItemRef::Laid(_));
        (!laid || self.takes(WantKind::Laid)) && Wants::kinds_of(picked).into_iter().any(|kind| self.takes(kind))
    }
}
