//! What a pick found, as data. The one job owned here: name a hit so that a tool, the selection and the highlight
//! read the same thing.
//!
//! A hit never writes the document and never stands for a place in a list. A quadrant of a circle or the middle of a
//! line is not a point of the sketch; the hit describes it, and the tool that takes it lays the point and its ties
//! inside its own edit. Reported behaviour: a hover over a quadrant pushed a point and two constraints into the sketch
//! with no undo step, and a pick made while a command was open added a datum that stayed after Esc.

use qymcad_doc::{
    AnyId, AxisRec, BasePlane, ConstraintRec, ContourRec, EntityRec, Id, ItemRef, NoteRec, PlaneRec, PointRec,
    SketchPointRec, SketchRec, TextRec,
};
use qymcad_math::{Point2, Point3};
use qymcad_scene::AxisGuides;
use qymcad_select::{Modifiers, Picked, PickedAt, PlacedPick, SubRef};
use qymcad_view::ScreenPoint;
use serde::{Deserialize, Serialize};

use crate::space::{SpaceScene, pick_space};
use crate::{ElementId, LayoutId, PlaceKind, ReachTable, SheetScene, SketchKind, WantKind, Wants, pick_sheet};

/// Where the pointer is and which modifier keys are held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerAt {
    /// The point of the screen under the pointer.
    pub screen: ScreenPoint,
    /// The keys held.
    pub modifiers: Modifiers,
}

/// A plane picked in the 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaneRef {
    /// A base plane of the world.
    Base(BasePlane),
    /// A datum plane.
    Datum(Id<PlaneRec>),
}

/// An axis picked in the 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisRef {
    /// A datum axis.
    Datum(Id<AxisRec>),
    /// A straight edge, as the axis it runs along.
    Edge(SubRef),
    /// The axis of a cylindrical or conical face.
    FaceAxis(SubRef),
}

/// An axis of the sheet of a sketch: the line through the anchor of its frame and one of its guides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SheetAxis {
    /// The X axis: the points where y = 0.
    X,
    /// The Y axis: the points where x = 0.
    Y,
}

/// Which quadrant of a round curve: the ends of its own axes. For a circle or an arc the first axis is the X axis of
/// the sketch and the second the Y axis; for an ellipse they are its major and its minor axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuadrantSide {
    /// Along the first axis from the centre.
    First,
    /// Along the second axis from the centre.
    Second,
    /// Against the first axis.
    FirstBack,
    /// Against the second axis.
    SecondBack,
}

/// What a pick found on the sheet of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SketchHit {
    /// A point of the sketch, the origin among them.
    Point(Id<SketchPointRec>),
    /// A curve, and the place on it nearest the pointer.
    Curve {
        /// The curve.
        curve: Id<EntityRec>,
        /// The place on the curve nearest the pointer, in sketch units.
        at: Point2,
    },
    /// The middle of a line: no point of the sketch, a place the tool may lay a point at.
    Midpoint {
        /// The line.
        line: Id<EntityRec>,
        /// Where the middle stands.
        at: Point2,
    },
    /// A quadrant of a circle, an arc or an ellipse: no point of the sketch, a place the tool may lay a point at.
    Quadrant {
        /// The curve.
        curve: Id<EntityRec>,
        /// Which quadrant.
        side: QuadrantSide,
        /// Where it stands.
        at: Point2,
    },
    /// A place two curves cross where no point of the sketch stands: a place the tool may lay a point at, which the
    /// operation holds on both curves.
    Crossing {
        /// One of the curves.
        curve: Id<EntityRec>,
        /// The curve it crosses.
        with: Id<EntityRec>,
        /// Where they cross, in sketch units.
        at: Point2,
    },
    /// A node of the grid: a place the tool lays a point at, held by nothing.
    GridNode {
        /// Where the node stands, in sketch units.
        at: Point2,
    },
    /// A place on an edge of a reference body laid on the sheet - an end of it, a place along it, where it crosses an
    /// axis or a line of the grid: a place the tool lays a point at, which a drawing holds to the edge, taken into the
    /// sketch first as construction that follows its body.
    OnEdge {
        /// The edge.
        edge: SubRef,
        /// Where the place stands, in sketch units.
        at: Point2,
    },
    /// A text.
    Text(Id<TextRec>),
    /// A note.
    Note(Id<NoteRec>),
    /// A dimension, by its line or its caption.
    Dimension(Id<ConstraintRec>),
    /// The badge of a constraint.
    Badge(Id<ConstraintRec>),
    /// The size caption of a circle or an arc: taken as its curve by a tool that asks for a size.
    SizeCaption(Id<EntityRec>),
    /// The end of the tangent handle of a node of a spline whose handles show: a drag of it turns the tangent the
    /// spline passes the node by.
    Handle {
        /// The spline.
        spline: Id<EntityRec>,
        /// The node, counted from the first.
        node: u32,
    },
    /// An axis of the sheet.
    Axis(SheetAxis),
}

/// What a pick found.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Hit {
    /// A face of a body, and the point of it under the pointer.
    Face {
        /// The item shown: the body. The copy of a component pattern is a body of its own, so a face picked on a copy
        /// is a face of the copy's body under the name of the part's face.
        item: ItemRef,
        /// The face.
        face: SubRef,
        /// The point of the face under the pointer, in the world.
        at: Point3,
    },
    /// An edge of a body, and the point of it nearest the pointer.
    Edge {
        /// The item shown: the body, a copy's body among them.
        item: ItemRef,
        /// The edge.
        edge: SubRef,
        /// The point of the edge nearest the pointer, in the world.
        at: Point3,
    },
    /// A vertex of a body.
    Corner {
        /// The item shown: the body, a copy's body among them.
        item: ItemRef,
        /// The vertex.
        vertex: SubRef,
        /// Where it stands in the world.
        at: Point3,
    },
    /// A whole body or component.
    Body {
        /// The item.
        item: ItemRef,
    },
    /// A plane, and the point of it under the pointer.
    Plane {
        /// The plane.
        plane: PlaneRef,
        /// The point of the plane under the pointer, in the world.
        at: Point3,
    },
    /// An axis.
    Axis {
        /// The axis.
        axis: AxisRef,
    },
    /// A datum point.
    DatumPoint {
        /// The point.
        point: Id<PointRec>,
        /// Where it stands in the world.
        at: Point3,
    },
    /// Something of a sketch.
    Sketch {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// What of it.
        hit: SketchHit,
    },
    /// A closed contour of a sketch.
    Contour {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// The contour.
        contour: Id<ContourRec>,
    },
    /// A glyph of a layout, standing for a record.
    Glyph {
        /// The layout.
        layout: LayoutId,
        /// The element.
        element: ElementId,
        /// The record it stands for.
        record: AnyId,
    },
    /// A handle of a layout.
    Handle {
        /// The layout.
        layout: LayoutId,
        /// The element.
        element: ElementId,
    },
    /// A row of the tree, clicked while a tool is in hand: the tree is a source of picks like the view, never polled.
    Row {
        /// The record of the row.
        row: AnyId,
    },
    /// A click on empty sheet or space: a place, not a thing. Taken only by a tool that wishes for a place of its
    /// kind ([`WantKind::Place`]).
    Place {
        /// Where.
        place: EmptyPlace,
    },
}

/// A place where nothing was hit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EmptyPlace {
    /// A point of space: on the work plane under the pointer.
    Space {
        /// The point, in the world.
        at: Point3,
    },
    /// A point of the sheet of a sketch.
    Sheet {
        /// The sketch.
        sketch: Id<SketchRec>,
        /// The point, in sketch units.
        at: Point2,
    },
}

impl EmptyPlace {
    /// The kind of place, as a tool wishes for it.
    #[must_use]
    pub fn kind(&self) -> PlaceKind {
        match self {
            EmptyPlace::Space { at: _ } => PlaceKind::Space,
            EmptyPlace::Sheet { sketch: _, at: _ } => PlaceKind::Sheet,
        }
    }
}

impl SketchHit {
    /// The kind a tool wishes for to take this hit. A size caption is taken as its curve.
    #[must_use]
    pub fn kind(&self) -> SketchKind {
        match self {
            SketchHit::Point(_) => SketchKind::Point,
            SketchHit::Curve { curve: _, at: _ } | SketchHit::SizeCaption(_) => SketchKind::Curve,
            SketchHit::Midpoint { line: _, at: _ } => SketchKind::Midpoint,
            SketchHit::Quadrant { curve: _, side: _, at: _ } => SketchKind::Quadrant,
            SketchHit::Crossing { curve: _, with: _, at: _ } => SketchKind::Crossing,
            SketchHit::GridNode { at: _ } => SketchKind::GridNode,
            SketchHit::OnEdge { edge: _, at: _ } => SketchKind::OnEdge,
            SketchHit::Text(_) => SketchKind::Text,
            SketchHit::Note(_) => SketchKind::Note,
            SketchHit::Dimension(_) => SketchKind::Dimension,
            SketchHit::Badge(_) => SketchKind::Badge,
            SketchHit::Handle { spline: _, node: _ } => SketchKind::Handle,
            SketchHit::Axis(_) => SketchKind::Axis,
        }
    }

    /// The record of the sketch the hit names, or `None` for a place that is no record (a middle, a quadrant, a
    /// crossing, a node of the grid, a place on an edge of a reference body, the handle of a spline, an axis of the
    /// sheet).
    #[must_use]
    pub fn record(&self) -> Option<AnyId> {
        match *self {
            SketchHit::Point(id) => Some(AnyId::SketchPoint(id)),
            SketchHit::Curve { curve: id, at: _ } | SketchHit::SizeCaption(id) => Some(AnyId::Entity(id)),
            SketchHit::Text(id) => Some(AnyId::Text(id)),
            SketchHit::Note(id) => Some(AnyId::Note(id)),
            SketchHit::Dimension(id) | SketchHit::Badge(id) => Some(AnyId::Constraint(id)),
            SketchHit::Midpoint { line: _, at: _ }
            | SketchHit::Quadrant { curve: _, side: _, at: _ }
            | SketchHit::Crossing { curve: _, with: _, at: _ }
            | SketchHit::GridNode { at: _ }
            | SketchHit::OnEdge { edge: _, at: _ }
            | SketchHit::Handle { spline: _, node: _ }
            | SketchHit::Axis(_) => None,
        }
    }
}

impl Hit {
    /// The kind a tool wishes for to take this hit.
    #[must_use]
    pub fn kind(&self) -> WantKind {
        match self {
            Hit::Face { item: _, face: _, at: _ } => WantKind::Face,
            Hit::Edge { item: _, edge: _, at: _ } => WantKind::Edge,
            Hit::Corner { item: _, vertex: _, at: _ } => WantKind::Corner,
            Hit::Body { item: _ } => WantKind::Body,
            Hit::Plane { plane: PlaneRef::Base(_), at: _ } => WantKind::Plane,
            Hit::Plane { plane: PlaneRef::Datum(_), at: _ } => WantKind::DatumPlane,
            Hit::Axis { axis: _ } => WantKind::Axis,
            Hit::DatumPoint { point: _, at: _ } => WantKind::DatumPoint,
            Hit::Sketch { sketch: _, hit } => WantKind::Sketch(hit.kind()),
            Hit::Contour { sketch: _, contour: _ } => WantKind::Contour,
            Hit::Glyph { layout: _, element: _, record: _ } => WantKind::Glyph,
            Hit::Handle { layout: _, element: _ } => WantKind::Handle,
            Hit::Row { row: _ } => WantKind::Row,
            Hit::Place { place } => WantKind::Place(place.kind()),
        }
    }

    /// The hit as a thing of the selection, or `None` for a hit that names no record: a base plane, the axis of a
    /// face or an edge, a quadrant, a crossing, a node of the grid or an axis of a sheet, a handle, an empty place.
    /// Those are taken by the tool in hand as its slot value, never selected. A row of the tree and a glyph are the
    /// record they stand for; the middle of a line is the line, picked there ([`Hit::picked_at`]).
    #[must_use]
    pub fn picked(&self) -> Option<Picked> {
        let record = |id: AnyId| Some(Picked::whole(ItemRef::Record(id)));
        match *self {
            Hit::Sketch { sketch: _, hit: SketchHit::Midpoint { line, at: _ } } => record(AnyId::Entity(line)),
            Hit::Face { item, face: sub, at: _ }
            | Hit::Edge { item, edge: sub, at: _ }
            | Hit::Corner { item, vertex: sub, at: _ } => Some(Picked { item, sub: Some(sub) }),
            Hit::Body { item } => Some(Picked::whole(item)),
            Hit::Plane { plane: PlaneRef::Datum(id), at: _ } => record(AnyId::Plane(id)),
            Hit::Axis { axis: AxisRef::Datum(id) } => record(AnyId::Axis(id)),
            Hit::DatumPoint { point, at: _ } => record(AnyId::Point(point)),
            Hit::Sketch { sketch: _, hit } => hit.record().and_then(record),
            Hit::Contour { sketch: _, contour } => record(AnyId::Contour(contour)),
            Hit::Row { row } | Hit::Glyph { layout: _, element: _, record: row } => record(row),
            Hit::Plane { plane: PlaneRef::Base(_), at: _ }
            | Hit::Axis { axis: AxisRef::Edge(_) | AxisRef::FaceAxis(_) }
            | Hit::Handle { layout: _, element: _ }
            | Hit::Place { place: _ } => None,
        }
    }

    /// THE HIT AS A THING OF THE SELECTION IN THE OPEN SKETCH whose frame has the guides `guides`: an axis of its sheet
    /// is held as the guide of the frame it runs through, so a constraint or a dimension taken after reads it as the
    /// axis; anything else
    /// as [`Hit::picked`].
    #[must_use]
    pub fn picked_on(&self, guides: Option<AxisGuides>) -> Option<Picked> {
        match (*self, guides) {
            (Hit::Sketch { sketch: _, hit: SketchHit::Axis(axis) }, Some(guides)) => {
                let guide = match axis {
                    SheetAxis::X => guides.x,
                    SheetAxis::Y => guides.y,
                };
                Some(Picked::whole(ItemRef::Record(AnyId::SketchPoint(guide))))
            }
            _ => self.picked(),
        }
    }

    /// Where on the thing [`Hit::picked`] names the hit stood, when the place means something to a tool taken next: the
    /// middle of a line.
    #[must_use]
    pub fn picked_at(&self) -> Option<PlacedPick> {
        let Hit::Sketch { sketch: _, hit: SketchHit::Midpoint { .. } } = self else { return None };
        Some(PlacedPick { picked: self.picked()?, at: PickedAt::Middle })
    }
}

/// What the pointer stands over this frame: recomputed every frame by the one writer (the viewport), from the same
/// pick a click takes, so what lights is what a click takes. Reported behaviour: the hover lit an edge on the
/// silhouette while the click found no face and cleared the selection; a badge once hovered stayed lit because two
/// places wrote one hover field.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Hover {
    /// What lights; `None` over empty sheet or space.
    pub hit: Option<Hit>,
}

impl Hover {
    /// The hover over the sheet of a sketch: exactly [`pick_sheet`] at the pointer.
    #[must_use]
    pub fn on_sheet(scene: &SheetScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Hover {
        Hover { hit: pick_sheet(scene, at, wants, reach) }
    }

    /// The hover over the 3D view: exactly [`pick_space`] at the pointer.
    #[must_use]
    pub fn in_space(scene: &SpaceScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Hover {
        Hover { hit: pick_space(scene, at, wants, reach) }
    }
}
