//! The items of a sketch besides points, curves and constraints: figures kept as one shape, patterns, texts, notes,
//! projections of body geometry and offsets held to their source.

use super::{ConstraintRec, Deserialize, EntityRec, EntityUse, Id, Point2, Serialize, SketchPointRec, TopoRef};

use qymcad_curve2::{Curve, Segment2};
use qymcad_math::Angle;

use crate::Value;
use crate::records::BodyRef;
use crate::records::EdgeName;

/// A figure kept as one shape: a rectangle, a regular polygon or a slot - one record for every figure. It stays a
/// figure until one of its curves is deleted; then the record and the constraints it holds itself by go, and plain
/// curves are left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FigureRec {
    /// The id.
    pub id: Id<FigureRec>,
    /// What the figure is, with the roles of its points and curves.
    pub shape: FigureShape,
    /// Every curve of the figure: deleting any of them breaks it.
    pub curves: Vec<Id<EntityRec>>,
    /// The constraints the figure holds itself by: the turn or the square sides and the centre of a rectangle, the
    /// equal sides and corners on the circle of a polygon, the touching sides and equal ends of a slot. They are the
    /// figure's own: not listed and not badged among the person's constraints.
    pub own: Vec<Id<ConstraintRec>>,
}

/// What a figure is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FigureShape {
    /// A rectangle.
    Rectangle(RectFrame),
    /// A regular polygon: its sides and its construction circle, each corner on the circle and the sides equal.
    Polygon(PolygonFrame),
    /// A slot: two straight sides and two end arcs of one radius, the sides touching both ends.
    Slot,
}

/// The frame of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectFrame {
    /// The corners in order round the rectangle.
    pub corners: RectCorners,
    /// The sides, each from its corner to the next one round.
    pub sides: RectSides,
    /// The centre, held on the middle of a diagonal.
    pub centre: Id<SketchPointRec>,
    /// The construction diagonals of a rectangle drawn from its centre. A rectangle drawn by its corners has none - its
    /// centre is held on the middle without them - since a construction line is a boundary for Trim and the diagonals
    /// would split every line crossing the rectangle.
    pub diagonals: Option<RectDiagonals>,
    /// What a change of the width or the height grows the rectangle from.
    pub anchor: RectAnchor,
}

/// The corners of a rectangle in order round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectCorners {
    /// The first corner.
    pub first: Id<SketchPointRec>,
    /// The second corner.
    pub second: Id<SketchPointRec>,
    /// The third corner, across from the first.
    pub third: Id<SketchPointRec>,
    /// The fourth corner, across from the second.
    pub fourth: Id<SketchPointRec>,
}

/// The sides of a rectangle: the first runs from the first corner to the second, and so on round. The width is
/// measured along the first side, the height along the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectSides {
    /// From the first corner to the second.
    pub first: Id<EntityRec>,
    /// From the second corner to the third.
    pub second: Id<EntityRec>,
    /// From the third corner to the fourth.
    pub third: Id<EntityRec>,
    /// From the fourth corner to the first.
    pub fourth: Id<EntityRec>,
}

/// The construction diagonals of a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectDiagonals {
    /// From the first corner to the third.
    pub first_third: Id<EntityRec>,
    /// From the second corner to the fourth.
    pub second_fourth: Id<EntityRec>,
}

/// What stays put when the width or the height of a rectangle changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RectAnchor {
    /// The corner it was drawn from.
    Corner(Id<SketchPointRec>),
    /// Its centre: a rectangle drawn from the centre grows about it.
    Centre,
}

/// What of a regular polygon stands on its construction circle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OnCircle {
    /// Its corners: the polygon is inscribed in the circle, whose radius is the distance of a corner from the centre.
    /// What a file that does not say holds.
    #[default]
    Corners,
    /// Its sides, each touching the circle at its middle: the polygon is circumscribed about the circle, whose radius
    /// is the apothem.
    Sides,
}

/// The frame of a regular polygon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolygonFrame {
    /// The construction circle of the polygon; its centre is the polygon's.
    pub circle: Id<EntityRec>,
    /// What stands on the circle: the corners, or the sides touching it.
    #[serde(default)]
    pub on_circle: OnCircle,
    /// The number of sides. The rebuild lays the sides again from the evaluated count, keeping the ids of the corners
    /// that stay.
    pub sides: Value,
    /// The turn of the first corner from the sketch's X axis, in degrees; `None` leaves the turn to the geometry.
    pub turn: Option<Value>,
}

/// An editable pattern of a sketch, or a mirror: source curves and layout values produce the copies. The copies are
/// real curves and reach profiles; this record ties them back to their source so the pattern stays editable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternRec {
    /// The id.
    pub id: Id<PatternRec>,
    /// The curves copied.
    pub source: Vec<Id<EntityRec>>,
    /// The layout.
    pub kind: PatternKind,
    /// The copies laid from the evaluated layout; laid again when a count or a step changes.
    pub copies: Vec<Id<EntityRec>>,
    /// The points standing alone copied: a point drawn alone is a shape of its own, patterned as a curve is.
    #[serde(default)]
    pub points: Vec<Id<SketchPointRec>>,
    /// The free points laid at the images of `points`, laid again with the copies.
    #[serde(default)]
    pub point_copies: Vec<Id<SketchPointRec>>,
    /// The ties it laid: those a pattern carried onto its copies from its source, which the pattern holds as its own,
    /// and those a mirror laid that name no copy (a point of the source left on the mirror's line, held there); taken
    /// away with the copies when it is laid again or deleted. A tie laid by hand is never one of them.
    #[serde(default)]
    pub ties: Vec<Id<ConstraintRec>>,
    /// Where each point of a copy of a pattern stands: the image of a point of the source by the map of its instance.
    /// The solve holds every image there, so the copies follow their source and a size given to a copy sizes the
    /// source. Empty for a mirror, whose copies its ties of symmetry hold.
    #[serde(default)]
    pub images: Vec<PointImage>,
}

/// THE NUMBERS A PATTERN IS LAID BY, once its values are worked out: what its layout says the maps of its instances
/// are ([`pattern_maps`]). Kept as it is by a pattern of operations of the Machining, which lays its copies by the same
/// numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternNumbers {
    /// Copies in a row, or in a grid of rows.
    Linear {
        /// The first direction.
        first: RowNumbers,
        /// The second direction; `None` for a single row.
        second: Option<RowNumbers>,
    },
    /// Copies turned about a centre.
    Circular {
        /// The centre.
        centre: Point2,
        /// How many, the source counted.
        count: usize,
        /// The angle the instances spread over.
        total: Angle,
    },
}

/// One direction of a linear pattern in numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RowNumbers {
    /// How many along it, the source counted.
    pub count: usize,
    /// The step from one to the next.
    pub step: qymcad_math::Vec2,
}

/// THE RIGID MAP OF EVERY INSTANCE OF A PATTERN, the source (the identity) first: a grid row by row, the columns of a
/// row in order; a turn spread over the count, the last instance standing one step short of the angle when it is not
/// a whole turn, as the released program spread it.
#[must_use]
pub fn pattern_maps(numbers: &PatternNumbers) -> Vec<qymcad_curve2::Map2> {
    use qymcad_curve2::Map2;
    let real = qymcad_value::real;
    match *numbers {
        PatternNumbers::Linear { first, second } => {
            let across = second.unwrap_or(RowNumbers { count: 1, step: qymcad_math::Vec2::ZERO });
            let mut maps = Vec::with_capacity(first.count * across.count);
            for row in 0..across.count {
                for column in 0..first.count {
                    maps.push(Map2::shift(first.step * real(column) + across.step * real(row)));
                }
            }
            maps
        }
        PatternNumbers::Circular { centre, count, total } => {
            let total = total.to_radians();
            // a whole turn spreads the instances over n places, a part of one over as many steps of it: the last stands
            // one step short of its end
            let step = if (total.abs() - core::f64::consts::TAU).abs() <= qymcad_math::tol::DIRECTION {
                total / real(count.max(1))
            } else {
                total / real(count.max(2))
            };
            (0..count).map(|k| Map2::turn(centre, Angle::radians(step * real(k)))).collect()
        }
    }
}

/// How a tie of a copy is read back to its twin in the source ([`twin_in_source`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwinBy {
    /// The same tie exactly: a pattern that only shifts its copies keeps every tie as it was.
    Same,
    /// The one tie of that kind on those points: a pattern that turns its copies turns the axis of a distance, so the
    /// same tie of the source may be another one; two alike tell nothing.
    Alike,
}

impl TwinBy {
    /// How the copies of a pattern of `kind` read their ties back: a turning pattern by the one alike, any other by the
    /// same.
    #[must_use]
    pub fn of(kind: &PatternKind) -> TwinBy {
        match kind {
            PatternKind::Circular(_) | PatternKind::Path(PathPattern { turn: PathTurn::AlongPath, .. }) => {
                TwinBy::Alike
            }
            PatternKind::Linear(_)
            | PatternKind::Mirror(_)
            | PatternKind::Path(PathPattern { turn: PathTurn::Kept, .. }) => TwinBy::Same,
        }
    }
}

/// THE TIE OF THE SOURCE A TIE OF A COPY STANDS FOR: among `among`, the tie on the points of the source the copy's
/// points are the images of by `images`, all of one instance - the same exactly ([`TwinBy::Same`]), or the one of
/// that kind there ([`TwinBy::Alike`]). `None` for a tie with no point, one a point of which is no image, one across
/// two instances (a tie laid by hand between two copies), or one the source holds no twin of.
#[must_use]
pub fn twin_in_source<'c>(
    images: &[PointImage],
    copy: &ConstraintRec,
    among: impl IntoIterator<Item = &'c ConstraintRec>,
    by: TwinBy,
) -> Option<Id<ConstraintRec>> {
    let mut onto = copy.kind.clone();
    let mut every = true;
    let mut instance = None;
    onto.each_point_mut(&mut |point| match images.iter().find(|i| i.image == *point) {
        Some(image) if instance.is_none_or(|at| at == image.instance) => {
            instance = Some(image.instance);
            *point = image.source;
        }
        Some(_) | None => every = false,
    });
    if !every || instance.is_none() {
        return None;
    }
    let points_of = |kind: &super::ConstraintKind| {
        let mut points = Vec::new();
        kind.each_point(&mut |p| points.push(p));
        points
    };
    let wanted = points_of(&onto);
    let alike: Vec<&ConstraintRec> = among
        .into_iter()
        .filter(|c| {
            c.id != copy.id
                && core::mem::discriminant(&c.kind) == core::mem::discriminant(&onto)
                && points_of(&c.kind) == wanted
        })
        .collect();
    // the same tie exactly - a level distance and an upright one on one pair of points, a radius and a diameter of
    // one circle told apart; failing that, for a turning pattern, the one alike only
    // a shift keeps the tie the same - a level distance and an upright one on one pair of points, a radius and a
    // diameter of one circle told apart; a turn may make it another, and only the one alike tells which
    match by {
        TwinBy::Same => alike.iter().find(|c| c.kind == onto).map(|c| c.id),
        TwinBy::Alike => match alike.as_slice() {
            [only] => Some(only.id),
            _ => None,
        },
    }
}

/// A point of a copy of a pattern as the image of a point of its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointImage {
    /// The point of the source.
    pub source: Id<SketchPointRec>,
    /// The point of the copy.
    pub image: Id<SketchPointRec>,
    /// The instance the copy is of, the source being 0.
    pub instance: u32,
}

/// What curves are mirrored about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MirrorAbout {
    /// A line of the sketch.
    Line(Id<EntityRec>),
    /// An axis of the sketch.
    Axis(crate::Axis2),
    /// A point of the sketch.
    Point(Id<SketchPointRec>),
}

/// The layout of a pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternKind {
    /// Copies in a row, or in a grid of rows and columns. Boxed: two rows of values are many times the size of a
    /// circular pattern.
    Linear(Box<LinearPattern>),
    /// Copies turned about a centre.
    Circular(CircularPattern),
    /// Copies laid along a path of curves of the sketch.
    Path(PathPattern),
    /// The one copy a mirror lays, reflected about a line, an axis or a point and held to its source by ties of
    /// symmetry: it has no numbers, and its copies are laid by the mirror itself, never again from a layout.
    Mirror(MirrorAbout),
}

/// A linear pattern: copies along a first direction and, optionally, rows of them along a second.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinearPattern {
    /// The first direction.
    pub first: PatternRow,
    /// The second direction; `None` for a single row.
    pub second: Option<PatternRow>,
}

/// One direction of a linear pattern: how many copies, how far apart, and which way they run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternRow {
    /// How many copies along it, the source counted.
    pub count: Value,
    /// The distance from one copy to the next, in sketch units.
    pub spacing: Value,
    /// The way the copies run.
    pub direction: RowDirection,
}

/// THE WAY A ROW OF A LINEAR PATTERN RUNS: an angle, counter-clockwise, from an axis of the sketch or from a line of
/// it, and which way along that. A row along a line turns with the line. The way is a switch of its own, not the sign
/// of the spacing as a side of a feature is: the box of the row offers it as a switch beside a spacing that is a
/// length, and a spacing typed as a formula keeps its sign out of the way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RowDirection {
    /// What the angle is measured from.
    pub from: RowFrom,
    /// The angle from it, in degrees, counter-clockwise.
    pub angle: Value,
    /// Which way along it.
    pub way: RowWay,
}

/// What the angle of a row of a linear pattern is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowFrom {
    /// The sketch's first axis.
    AxisX,
    /// The sketch's second axis.
    AxisY,
    /// A line of the sketch, from its start to its end.
    Line(Id<EntityRec>),
}

/// Which way a row of a linear pattern runs along its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowWay {
    /// Along it.
    Along,
    /// Against it.
    Against,
}

/// A circular pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CircularPattern {
    /// The centre the copies turn about.
    pub centre: Point2,
    /// How many copies, the source counted.
    pub count: Value,
    /// The angle the copies are spread over, in degrees.
    pub total_angle: Value,
}

/// A PATTERN ALONG A PATH: the copies stand along a chain of curves of the sketch, from the place of the path nearest
/// the source, one spacing apart or spread over the whole path, kept as they are or turned as the path turns. The
/// path is read as it stands, so the copies follow it when it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathPattern {
    /// The curves of the path, joined end to end in any order.
    pub path: Vec<Id<EntityRec>>,
    /// How many copies, the source counted.
    pub count: Value,
    /// The distance along the path from one copy to the next, in sketch units; read only when [`PathFill::Spacing`].
    pub spacing: Value,
    /// How the copies are spread.
    pub fill: PathFill,
    /// Whether the copies turn as the path does.
    pub turn: PathTurn,
    /// Which way along the path they run.
    pub way: RowWay,
}

/// How the copies of a pattern along a path are spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathFill {
    /// One spacing apart.
    Spacing,
    /// Evenly over the path from the source to its end; round a closed path, evenly round it.
    Whole,
}

/// Whether the copies of a pattern along a path turn as the path does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathTurn {
    /// Each copy turned as much as the path turns from the source to it.
    AlongPath,
    /// Each copy carried, never turned.
    Kept,
}

/// A text whose glyph outlines are geometry for profiles and toolpaths. It stays one selectable, movable, editable
/// object, unlike loose contours from a one-way conversion.
///
/// The outlines travel with the string because fonts are not part of the document: they are traced once from the font
/// when the text is typed and are what the rebuild extrudes. They are kept for a height of 1 mm in the text's own
/// frame, so a change of the height or the turn needs no font: the rebuild scales them by the evaluated height, turns
/// them and moves them to `at`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextRec {
    /// The id.
    pub id: Id<TextRec>,
    /// Where the baseline of the first character starts.
    pub at: Point2,
    /// The height of an em, in sketch units.
    pub height: Value,
    /// The turn of the baseline from the sketch's X axis.
    pub turn: Angle,
    /// What it says.
    pub text: String,
    /// Whether its outlines are geometry or a construction aid.
    pub usage: EntityUse,
    /// The traced outlines: every loop of every glyph.
    pub outlines: Vec<GlyphLoop>,
    /// The font the outlines were traced from; `None` when it was not recorded.
    pub font: Option<FontRef>,
}

/// One loop of a glyph outline (an outer loop, or an inner one of letters such as O and A).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GlyphLoop {
    /// The place of its character in the text, counted in characters: the faces made from it are named by it.
    pub character: u32,
    /// The exact curves of the loop, in order, for a height of 1 mm at the origin of the text.
    pub curves: Vec<Curve>,
}

/// Where the outlines of a text came from. Kept beside the outlines because tracing again without it uses whatever
/// font happens to be loaded. Measured: a label written in Liberation Sans came back in Cantarell, 1.201 wide for its
/// height against 1.379. Both the name and the path: the name survives a move to another machine, the path finds the
/// file at once on this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontRef {
    /// The family name.
    pub family: String,
    /// The path of the font file on the machine that traced it.
    pub path: String,
    /// The face inside the file: a `.ttc` collection holds several, a variable font its instances.
    pub face: u32,
}

/// A note in a sketch: an annotation, never geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteRec {
    /// The id.
    pub id: Id<NoteRec>,
    /// Where it stands.
    pub at: Point2,
    /// What it says.
    pub text: String,
}

/// A projection of body geometry into a sketch: driven curves that cannot be dragged by hand and are laid again from
/// the body on every rebuild, while constraints and dimensions may refer to them. The ids of its points and curves
/// stay as long as the source keeps its structure, so a constraint on a corner of the projection does not fall off on
/// every rebuild of the body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionRec {
    /// The id.
    pub id: Id<ProjectionRec>,
    /// What is projected.
    pub source: ProjectionSource,
    /// Whether the curves follow the body on every rebuild or were laid once as plain geometry.
    pub follow: ProjectionFollow,
    /// The points of the curves: driven while the projection follows its body, plain points of the sketch once it
    /// is fixed.
    pub points: Vec<Id<SketchPointRec>>,
    /// The curves, each with the edge it came from.
    pub curves: Vec<ProjectedCurve>,
    /// What its curves are laid as when it was made: an edge it gains later (a projection that held none, the body
    /// not yet built) lays alike, so a construction projection laid later is construction too.
    #[serde(default)]
    pub usage: EntityUse,
}

/// Whether a projection follows its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectionFollow {
    /// Laid again from the body on every rebuild; its points are driven, never moved by a solve or by hand.
    Associative,
    /// Laid once, as plain geometry the person may move and constrain; the record keeps where it came from.
    Fixed,
}

/// What a projection takes from a body, by topological name so it survives edits higher up the timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ProjectionSource {
    /// One edge.
    Edge {
        /// The body the edge belongs to.
        body: BodyRef,
        /// The edge.
        edge: TopoRef,
    },
    /// A whole face: its entire outline. The list of its edges is not stored, since a fillet or a cut changes which
    /// edges there are and a stored list would silently fall behind the part.
    Face {
        /// The body the face belongs to.
        body: BodyRef,
        /// The face.
        face: TopoRef,
    },
}

/// A curve of a projection and the edge of the body it came from: a rebuild matches the curves by their edge, so the
/// ids - and the dimensions and ties on them - stay with the edge whatever order the kernel gives the edges in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectedCurve {
    /// The driven curve.
    pub entity: Id<EntityRec>,
    /// The edge it is projected from.
    pub edge: EdgeName,
}

/// A curve offset from a curve of the sketch and held to it: an ellipse, an arc of one or a spline, whose offset is
/// none of them. Its copies are splines through points of the true offset, laid again from the source after every
/// solve at the distance its dimension holds (a [`crate::ConstraintKind::CurveDistance`] from the source to the first copy,
/// edited as any dimension). The copies are driven, as a projection is: their points are given to the solver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffsetRec {
    /// The id.
    pub id: Id<OffsetRec>,
    /// The curve offset.
    pub source: Id<EntityRec>,
    /// The dimension that drives the offset distance: a [`crate::ConstraintKind::CurveDistance`] from the source to the first
    /// copy. It is held by id, never searched for among the constraints. `None` for an offset of a released file whose
    /// dimension was deleted: the released program kept such an offset, its copies held where they stand and never
    /// laid again (the sketch of one sample: 163 degrees of freedom held so, 1 539 with the copy let go as a plain
    /// curve).
    pub dimension: Option<Id<ConstraintRec>>,
    /// The side of the source the copies lie on.
    pub side: CurveSide,
    /// The splines the offset is laid as: one, or more where loops of the true offset are cut away.
    pub copies: Vec<Id<EntityRec>>,
    /// Where a copy meets the copy of a line of the same chain that crosses it: cut there, the end of the line on it.
    pub cuts: Vec<OffsetCut>,
}

/// A side of a curve, looking along it as it runs: the side of its source an offset lies on, the side of its line a
/// point measured from it stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CurveSide {
    /// To the left.
    #[default]
    Left,
    /// To the right.
    Right,
}

impl CurveSide {
    /// The side of `line` that `point` stands on: a point within [`qymcad_math::tol::SAME_POINT`] of the line counts
    /// as on its left, as the released dimension of a point from a line read a distance of nought as positive.
    #[must_use]
    pub fn of(line: Segment2, point: Point2) -> CurveSide {
        let along = line.to - line.from;
        if along.cross(point - line.from) < -qymcad_math::tol::SAME_POINT.mm * along.length() {
            CurveSide::Right
        } else {
            CurveSide::Left
        }
    }

    /// The other side.
    #[must_use]
    pub fn other(self) -> CurveSide {
        match self {
            CurveSide::Left => CurveSide::Right,
            CurveSide::Right => CurveSide::Left,
        }
    }

    /// The sign of a distance to this side: +1 to the left, -1 to the right.
    #[must_use]
    pub fn sign(self) -> f64 {
        match self {
            CurveSide::Left => 1.0,
            CurveSide::Right => -1.0,
        }
    }
}

/// An end of an offset copy cut where the copy of a line of the chain crosses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffsetCut {
    /// Which end of the copies.
    pub end: CopyEnd,
    /// The line crossing it.
    pub line: Id<EntityRec>,
    /// The end of the line held at the crossing.
    pub point: Id<SketchPointRec>,
}

/// Which end of an offset copy: of its first piece, or of its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CopyEnd {
    /// The start of the first piece.
    Start,
    /// The end of the last piece.
    Finish,
}
