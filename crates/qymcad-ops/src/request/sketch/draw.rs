//! The shapes a sketch request draws: every way of placing a point, a line, a rectangle, a circle, an arc, a polygon,
//! a slot, an ellipse, a spline, a text and a note; and the sizes of a figure drawn set again.

use qymcad_doc::{
    EntityRec, EntityUse, FigureRec, FontRef, GlyphLoop, Id, OnCircle, SketchPointRec, SketchRec, SplineEnds, Turning,
    ValueInput,
};
use qymcad_math::{Angle, Point2};

/// A place a drawn shape stands on: a new point, or a point of the sketch it is tied to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// A new point here.
    At(Point2),
    /// This point of the sketch.
    On(Id<SketchPointRec>),
}

/// Whether drawing ties what it draws to what it lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ties {
    /// Constraints are added where the drawing snapped (coincident, horizontal, tangent, ...).
    Auto,
    /// Nothing is tied: the shape is drawn as placed.
    None,
}

/// A shape drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawShape {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What is drawn.
    pub shape: Shape,
    /// Geometry or construction.
    pub usage: EntityUse,
    /// Whether it is tied to what it landed on.
    pub ties: Ties,
    /// The edges of the bodies under the sketch its clicks landed on. With ties asked for, an edge under a click that
    /// puts an end of a line, a corner of a rectangle (by two corners or by its centre) or the centre of a circle is
    /// taken into the sketch first as construction that follows its body, and the point put there is held to it.
    pub under: Vec<EdgeUnder>,
}

/// An edge of a body a click of a drawing landed on, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeUnder {
    /// The edge.
    pub edge: crate::EdgeRef,
    /// Where the click landed on it, in sketch units.
    pub at: Point2,
}

/// What can be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A point.
    Point(Spot),
    /// A segment.
    Line(LineBy),
    /// A chain of segments, each starting where the last ended.
    Polyline(PolylineBy),
    /// A rectangle.
    Rect(RectBy),
    /// A circle.
    Circle(CircleBy),
    /// An arc.
    Arc(ArcBy),
    /// A regular polygon.
    Polygon(PolygonBy),
    /// A slot.
    Slot(SlotBy),
    /// An ellipse.
    Ellipse(EllipseBy),
    /// An arc of an ellipse.
    EllipseArc(EllipseArcBy),
    /// A spline through nodes.
    Spline(SplineBy),
    /// A text whose outlines are geometry.
    Text(TextBy),
    /// A note.
    Note(NoteBy),
}

/// A segment by its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBy {
    /// The first end.
    pub from: Spot,
    /// The second end.
    pub to: Spot,
}

/// A chain of segments.
#[derive(Clone, Debug, PartialEq)]
pub struct PolylineBy {
    /// The points in order.
    pub points: Vec<Spot>,
    /// Whether the last joins the first.
    pub ends: SplineEnds,
}

/// The ways of drawing a rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RectBy {
    /// Two opposite corners.
    Corners {
        /// The first corner.
        first: Spot,
        /// The opposite corner.
        opposite: Point2,
    },
    /// The centre and a corner.
    Centre {
        /// The centre.
        centre: Spot,
        /// A corner.
        corner: Point2,
    },
    /// Two corners of one side, then the width across: a turned rectangle.
    ThreePoints {
        /// The first corner.
        first: Spot,
        /// The second corner.
        second: Point2,
        /// A point on the far side.
        across: Point2,
    },
}

/// The ways of drawing a circle.
#[derive(Clone, Debug, PartialEq)]
pub enum CircleBy {
    /// The centre and a point on the rim.
    Centre {
        /// The centre.
        centre: Spot,
        /// A point on the rim.
        rim: Point2,
    },
    /// Three points on the rim.
    ThreePoints {
        /// The first.
        first: Point2,
        /// The second.
        second: Point2,
        /// The third.
        third: Point2,
    },
    /// Touching curves, at a radius.
    Touching {
        /// The curves it touches.
        curves: Vec<Id<EntityRec>>,
        /// Near where it touches them, to choose among the solutions.
        near: Point2,
        /// Its radius.
        radius: ValueInput,
    },
}

/// The ways of drawing an arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArcBy {
    /// The centre, the start and the end.
    Centre {
        /// The centre.
        centre: Spot,
        /// The start.
        start: Spot,
        /// Where the end lies (its distance from the centre is the start's).
        end: Point2,
        /// The way it runs.
        turning: Turning,
    },
    /// The start, a point it passes through, and the end.
    ThreePoints {
        /// The start.
        start: Spot,
        /// A point it passes through.
        through: Point2,
        /// The end.
        end: Spot,
    },
    /// Leaving the end of a curve along its tangent.
    Tangent {
        /// The curve it leaves.
        from: Id<EntityRec>,
        /// The end of that curve it leaves from.
        at: Id<SketchPointRec>,
        /// Its end.
        end: Point2,
    },
}

/// What the two places a polygon is drawn by are: its centre and a corner, its centre and the middle of a side, or the
/// two ends of one side. The second place lies on the polygon in every way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PolygonFit {
    /// The centre, then a corner: the corners lie on the circle.
    Inscribed,
    /// The centre, then the middle of a side: the middles of the sides lie on the circle, the corners `r / cos(pi/n)`
    /// out.
    Circumscribed,
    /// The two ends of a side: the polygon stands to the left of the way from the first to the second, its centre the
    /// apothem `side / (2 tan(pi/n))` off the middle of the side.
    Edge,
}

/// A regular polygon.
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonBy {
    /// The first place: the centre, or the first end of a side ([`PolygonFit::Edge`]). A point of the sketch named
    /// as the first end of a side gives its place; the centre is the polygon's own point then.
    pub first: Spot,
    /// The second place: a corner, the middle of a side, or the second end of the side; it sets the size and the
    /// turn.
    pub second: Point2,
    /// The number of sides.
    pub sides: ValueInput,
    /// What the two places are.
    pub fit: PolygonFit,
}

/// A slot by the centres of its end arcs and its width.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotBy {
    /// The centre of the first end.
    pub first: Spot,
    /// The centre of the second end.
    pub second: Point2,
    /// The width across.
    pub width: ValueInput,
}

/// An ellipse by its centre, the end of its major semi-axis, and a point setting its minor one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipseBy {
    /// The centre.
    pub centre: Spot,
    /// The end of the major semi-axis.
    pub major: Point2,
    /// A point the ellipse passes through, setting the minor semi-axis.
    pub through: Point2,
}

/// An arc of an ellipse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipseArcBy {
    /// The whole ellipse.
    pub ellipse: EllipseBy,
    /// Where the arc starts.
    pub start: Point2,
    /// Where it ends.
    pub end: Point2,
}

/// A spline through nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct SplineBy {
    /// The nodes in order.
    pub nodes: Vec<Spot>,
    /// Whether it closes.
    pub ends: SplineEnds,
}

/// A text, its outlines traced from the font by the tool that drew it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBy {
    /// Where the baseline starts.
    pub at: Point2,
    /// What it says.
    pub content: String,
    /// The height of an em.
    pub height: ValueInput,
    /// The turn of the baseline.
    pub turn: Angle,
    /// The outlines for a height of 1 mm.
    pub outlines: Vec<GlyphLoop>,
    /// The font they were traced from.
    pub font: Option<FontRef>,
}

/// A note.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteBy {
    /// Where it stands.
    pub at: Point2,
    /// What it says.
    pub content: String,
}

/// The size of a figure.
#[derive(Clone, Debug, PartialEq)]
pub enum FigureSize {
    /// The width and height of a rectangle.
    Rect {
        /// The width.
        width: ValueInput,
        /// The height.
        height: ValueInput,
    },
    /// The length and the width of a slot, each kept as its dimension when given; one not given is left as it is.
    Slot {
        /// The length between the end centres.
        length: Option<ValueInput>,
        /// The width across.
        width: Option<ValueInput>,
    },
    /// The length of a side of a regular polygon, kept as the distance between its first two corners: a polygon sized
    /// by its side is held by it, so a dimension of the circle its corners stand on, which would hold the same size a
    /// second time, goes.
    PolygonSide {
        /// The length of a side.
        side: ValueInput,
    },
    /// What of a regular polygon stands on its circle: the circle stays as it is, radius and all, and the polygon is
    /// laid on it again the other way - its corners on it (inscribed) or its sides touching it (circumscribed).
    PolygonWay {
        /// What stands on the circle now.
        on_circle: OnCircle,
    },
}

/// The size of a figure changed. The sides and turn of a polygon and the axes and turn of an ellipse are typed values
/// and are set by [`crate::ValueOp::SetValue`]; the radius of a polygon's circle is the value of its dimension.
#[derive(Clone, Debug, PartialEq)]
pub struct SetFigure {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The figure.
    pub figure: Id<FigureRec>,
    /// Its size now.
    pub size: FigureSize,
    /// The sizes laid as references: each shows what it measures and holds nothing, as the "ref." of its row in the
    /// box of the figure asks.
    pub references: Vec<crate::SketchSize>,
}
