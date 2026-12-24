//! The records of a sketch: the sketch itself, its points, curves, constraints and dimensions, figures, patterns,
//! texts, notes, projections, offsets and closed contours. Authored data only: what the last solve did not reach,
//! drag state, check memos and id-place tables are derived and live with their owners. The one thing a sketch
//! remembers of itself is the regions of its curves ([`RememberedRegions`]), not saved and not compared.
//!
//! Every reference is a typed id given at creation; a point is an `Id<SketchPointRec>`, a curve an `Id<EntityRec>`.
//! Ids are allocated by the document's one allocator, so a point id is unique in the whole document, not only in its
//! sketch.

use serde::{Deserialize, Serialize};

use qymcad_math::{Angle, Frame3, Point2, Point3, SeatRule, Unit3};

use crate::records::BodyRef;
use crate::records::{PlaneRec, SourceRec, TopoRef};
use crate::{AnyId, Id, Name, Store};

mod anchors;
mod arranged;
mod constraint;
mod contour;
mod curves;
mod entity;
mod items;

pub use anchors::*;
pub use arranged::*;
pub use constraint::*;
pub use contour::*;
pub use curves::*;
pub use entity::*;
pub use items::*;

/// A sketch: plane geometry placed on a plane of the world, a datum plane or a face of a body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchRec {
    /// The id.
    pub id: Id<SketchRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// Where the sketch lies in 3D. The 2D geometry is lifted through the frame of this plane.
    pub plane: SketchPlane,
    /// The points of the frame of reference (origin, anchor, axis guides) and the shift of the origin in the plane.
    pub frame: SketchFrame,
    /// The embedded original when the sketch was imported from a file.
    pub source: Option<Id<SourceRec>>,
    /// The points, shared between curves: moving a point moves every curve standing on it, which is what dimensions
    /// and constraints act on.
    pub points: Store<SketchPointRec>,
    /// The curves, each standing on points of [`SketchRec::points`].
    pub entities: Store<EntityRec>,
    /// The constraints and dimensions, solved by the sketch solver.
    pub constraints: Store<ConstraintRec>,
    /// The figures kept as one shape: rectangles, regular polygons, slots.
    pub figures: Store<FigureRec>,
    /// The editable patterns: a source, the layout values and the copies made from them.
    pub patterns: Store<PatternRec>,
    /// The texts whose glyph outlines are geometry (they reach profiles and toolpaths).
    pub texts: Store<TextRec>,
    /// The notes: annotations that never reach a profile or a toolpath.
    pub notes: Store<NoteRec>,
    /// The projections of body geometry: driven curves that follow their source on every rebuild.
    pub projections: Store<ProjectionRec>,
    /// The curves offset from a curve of the sketch and held to it.
    pub offsets: Store<OffsetRec>,
    /// The contours the curves enclose, with ids that stay stable across edits so operations can refer to them.
    pub contours: Store<ContourRec>,
    /// The regions of the curves remembered once found ([`SketchRec::arranged`]): never part of what the sketch is.
    #[serde(skip)]
    pub remembered: RememberedRegions,
}

impl SketchRec {
    /// WHETHER `id` IS AN ITEM OF THIS SKETCH: a point, a curve, a constraint, a figure, a pattern, a text, a note, a
    /// projection, an offset or a contour it holds; `false` for a record of any other kind.
    #[must_use]
    pub fn holds_item(&self, id: AnyId) -> bool {
        match id {
            AnyId::SketchPoint(id) => self.points.contains(id),
            AnyId::Entity(id) => self.entities.contains(id),
            AnyId::Constraint(id) => self.constraints.contains(id),
            AnyId::Figure(id) => self.figures.contains(id),
            AnyId::Pattern(id) => self.patterns.contains(id),
            AnyId::Text(id) => self.texts.contains(id),
            AnyId::Note(id) => self.notes.contains(id),
            AnyId::Projection(id) => self.projections.contains(id),
            AnyId::Offset(id) => self.offsets.contains(id),
            AnyId::Contour(id) => self.contours.contains(id),
            AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Node(_)
            | AnyId::Plane(_)
            | AnyId::Point(_)
            | AnyId::Axis(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => false,
        }
    }

    /// WHAT THE POINTS OF THE SKETCH MEASURE FOR `item`, a value the geometry holds where its place stands empty (a
    /// turn left to the geometry reads as a reference): the turn of a polygon from its centre to its first corner, the
    /// width and the height of an ellipse twice its semi-axes, its turn that of its major axis, in degrees - as the
    /// released turn of a polygon and axes of an ellipse were measured at every reading (`polygon_value`,
    /// `ellipse_value`). `None` for a value no point measures (the sides of a polygon, the numbers of a pattern, the
    /// height of a text) or an item not in the sketch.
    #[must_use]
    pub fn measured(&self, item: crate::SketchItem) -> Option<f64> {
        use crate::SketchItem;
        let at = |point: Id<SketchPointRec>| self.point_at(point);
        let heading = |from: Point2, to: Point2| (to - from).heading().to_radians().to_degrees();
        let ellipse = |entity: Id<EntityRec>| match &self.entities.get(entity)?.kind {
            EntityKind::Ellipse { frame, .. } => Some(*frame),
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => None,
        };
        match item {
            SketchItem::PolygonTurn(figure) => {
                let figure = self.figures.get(figure)?;
                let FigureShape::Polygon(polygon) = &figure.shape else { return None };
                let centre = match &self.entities.get(polygon.circle)?.kind {
                    EntityKind::Circle { centre, .. } => at(*centre)?,
                    EntityKind::Line(_)
                    | EntityKind::Arc(_)
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => {
                        return None;
                    }
                };
                let first = figure.curves.iter().find_map(|curve| match &self.entities.get(*curve)?.kind {
                    EntityKind::Line(line) => at(line.start),
                    EntityKind::Arc(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })?;
                Some(heading(centre, first))
            }
            SketchItem::EllipseWidth(entity) => {
                let frame = ellipse(entity)?;
                Some(2.0 * at(frame.centre)?.distance(at(frame.major)?))
            }
            SketchItem::EllipseHeight(entity) => {
                let frame = ellipse(entity)?;
                Some(2.0 * at(frame.centre)?.distance(at(frame.minor)?))
            }
            SketchItem::EllipseTurn(entity) => {
                let frame = ellipse(entity)?;
                Some(heading(at(frame.centre)?, at(frame.major)?))
            }
            SketchItem::Pattern(_) | SketchItem::TextHeight(_) | SketchItem::PolygonSides(_) => None,
        }
    }

    /// THE PATTERN OR THE MIRROR A RECORD OF THE SKETCH IS OR BELONGS TO: the record itself, the one a curve or a point
    /// is a copy of, or the one whose source it is - the first so found. `None` for a record of none.
    #[must_use]
    pub fn pattern_of(&self, item: AnyId) -> Option<&PatternRec> {
        match item {
            AnyId::Pattern(pattern) => self.patterns.get(pattern),
            AnyId::Entity(curve) => {
                self.patterns.iter().find(|p| p.copies.contains(&curve) || p.source.contains(&curve))
            }
            AnyId::SketchPoint(point) => {
                self.patterns.iter().find(|p| p.point_copies.contains(&point) || p.points.contains(&point))
            }
            AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_)
            | AnyId::Node(_)
            | AnyId::Plane(_)
            | AnyId::Point(_)
            | AnyId::Axis(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => None,
        }
    }

    /// THE FIGURE A RECORD OF THE SKETCH IS OR BELONGS TO: the figure itself, the figure one of whose curves it is, or
    /// the polygon whose construction circle a round dimension sizes (the released double click on that dimension
    /// opened the box of the polygon, `open_dim_box`). `None` for a record of no figure.
    #[must_use]
    pub fn figure_of(&self, item: AnyId) -> Option<&FigureRec> {
        if let AnyId::Figure(figure) = item {
            return self.figures.get(figure);
        }
        if let AnyId::Entity(curve) = item {
            return self.figures.iter().find(|figure| figure.curves.contains(&curve));
        }
        let AnyId::Constraint(constraint) = item else { return None };
        let ConstraintKind::Diameter { centre, .. } = self.constraints.get(constraint)?.kind else { return None };
        self.figures.iter().find(|figure| {
            let FigureShape::Polygon(frame) = &figure.shape else { return false };
            self.entities
                .get(frame.circle)
                .is_some_and(|circle| matches!(circle.kind, EntityKind::Circle { centre: at, .. } if at == centre))
        })
    }

    /// Whether an offset holds the curve `entity` as one of its copies: laid again from the curve offset after every
    /// change of it, so nothing of it is handled by hand (its handles, the inner nodes of a spline).
    #[must_use]
    pub fn held_by_offset(&self, entity: Id<EntityRec>) -> bool {
        self.offsets.iter().any(|offset| offset.copies.contains(&entity))
    }

    /// Whether a pattern laid the curve `entity` as one of its copies: laid again with new ids when a count or a source
    /// changes, so nothing may refer to it for long (a direction, a path).
    #[must_use]
    pub fn laid_by_pattern(&self, entity: Id<EntityRec>) -> bool {
        self.patterns.iter().any(|pattern| pattern.copies.contains(&entity))
    }

    /// Whether nothing was drawn in the sketch: no point but the four of its frame ([`SketchFrame::points`]), no
    /// curve, text, note, projection, offset, figure or pattern. A constraint stands only on what was drawn, so a
    /// sketch with none of these holds none that counts.
    #[must_use]
    pub fn drawn_nothing(&self) -> bool {
        self.points.iter().all(|point| self.frame.holds(point.id))
            && self.entities.is_empty()
            && self.texts.is_empty()
            && self.notes.is_empty()
            && self.projections.is_empty()
            && self.offsets.is_empty()
            && self.figures.is_empty()
            && self.patterns.is_empty()
    }

    /// THE CHAINS THE CURVES `curves` MAKE, joined by their ends welded within [`qymcad_math::tol::WELD`]
    /// ([`qymcad_curve2::weld::chains`]), each edge tagged with its curve; a curve the sketch does not hold is left out.
    #[must_use]
    pub fn chains_of(&self, curves: &[Id<EntityRec>]) -> qymcad_curve2::weld::Chains<Id<EntityRec>> {
        let edges = curves
            .iter()
            .filter_map(|id| self.entities.get(*id))
            .filter_map(|e| self.curve(e).map(|curve| qymcad_curve2::TaggedEdge { curve, tag: e.id }))
            .collect();
        qymcad_curve2::weld::chains(edges, qymcad_math::tol::WELD)
    }

    /// THE POINTS A PERSON NEVER SEES AS POINTS of the sketch: the points of its frame but the origin, the inner
    /// nodes of the splines an offset holds ([`SketchRec::held_copy_nodes`]) and the points the dimensions stand on by
    /// themselves ([`SketchRec::dimension_anchors`]). The view neither dots nor numbers them, as the released sheet did
    /// not (`unseen_points`); the origin is seen, drawn as itself.
    #[must_use]
    pub fn unseen_points(&self) -> std::collections::BTreeSet<Id<SketchPointRec>> {
        let mut unseen = self.held_copy_nodes();
        unseen.extend(self.dimension_anchors().points);
        unseen.extend(self.frame.points().filter(|point| *point != self.frame.origin));
        unseen
    }

    /// THE INNER NODES OF THE SPLINES AN OFFSET HOLDS: every node of a closed one, every node but its ends of an open
    /// one, laid again from the curve offset.
    #[must_use]
    pub fn held_copy_nodes(&self) -> std::collections::BTreeSet<Id<SketchPointRec>> {
        let mut inner = std::collections::BTreeSet::new();
        for entity in self.entities.iter().filter(|entity| self.held_by_offset(entity.id)) {
            let EntityKind::Spline { nodes, ends } = &entity.kind else { continue };
            let held = match ends {
                SplineEnds::Closed => nodes.as_slice(),
                SplineEnds::Open => nodes.get(1..nodes.len().saturating_sub(1)).unwrap_or_default(),
            };
            inner.extend(held.iter().map(|node| node.point));
        }
        inner
    }

    /// The lone points of the sketch: every point no curve stands on ([`EntityKind::points`]), the four points of its
    /// frame and the points the dimensions stand on by themselves ([`SketchRec::dimension_anchors`]) left out. THE
    /// door for "the points a hole at a sketch's points drills at": the check of a hole by a sketch refuses a sketch
    /// with none, and the rebuild drills one hole at each.
    pub fn lone_points(&self) -> impl Iterator<Item = &SketchPointRec> + '_ {
        let mut used: Vec<Id<SketchPointRec>> = self.dimension_anchors().points.into_iter().collect();
        self.entities.iter().for_each(|e| e.kind.each_point(|point| used.push(point)));
        used.sort_unstable();
        self.points.iter().filter(move |p| used.binary_search(&p.id).is_err() && !self.frame.holds(p.id))
    }

    /// THE RADIUS OF THE ROUND CURVE `entity` as the sketch stands: the radius of the exact curve the document lays for
    /// it ([`SketchRec::curve`]) - a circle's own, an arc's the distance from its centre to its start. `None` for a
    /// curve that is not round, or one the document does not lay (a radius at or under the size of a point). The one
    /// reading of a radius the labels of dimensions, their measures, a dimension switched and a touching read.
    #[must_use]
    pub fn radius_of(&self, entity: &EntityRec) -> Option<qymcad_math::Length> {
        match &entity.kind {
            EntityKind::Circle { .. } | EntityKind::Arc(_) => match self.curve(entity)? {
                qymcad_curve2::Curve::Round(round) => Some(qymcad_math::Length::mm(round.radius)),
                qymcad_curve2::Curve::Line(_) | qymcad_curve2::Curve::Oval(_) | qymcad_curve2::Curve::Spline(_) => None,
            },
            EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        }
    }

    /// The radius ([`SketchRec::radius_of`]) of the first circle or arc whose centre is `centre`.
    #[must_use]
    pub fn radius_about(&self, centre: Id<SketchPointRec>) -> Option<qymcad_math::Length> {
        self.rounds_about(centre).find_map(|e| self.radius_of(e))
    }

    /// THE CIRCLES AND ARCS ON THE CENTRE `centre`, in the order of the records: one for a curve drawn, more for the
    /// pieces of one circle cut apart, which keep one centre.
    pub fn rounds_about(&self, centre: Id<SketchPointRec>) -> impl Iterator<Item = &EntityRec> {
        self.entities.iter().filter(move |e| match &e.kind {
            EntityKind::Circle { centre: about, .. } => *about == centre,
            EntityKind::Arc(arc) => arc.centre == centre,
            EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => false,
        })
    }
}

/// Where a sketch lies in 3D.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SketchPlane {
    /// A base plane of the world.
    World(BasePlane),
    /// A datum plane.
    Datum(Id<PlaneRec>),
    /// A planar face of a body, held by its topological name so it survives rebuilds above it. A face of another
    /// component is held the same way; the cross-component dependency is the document's external reference record.
    Face {
        /// The body the face belongs to.
        body: BodyRef,
        /// The face.
        face: TopoRef,
    },
}

/// A base plane of the world coordinate system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BasePlane {
    /// The XY plane.
    Xy,
    /// The XZ plane.
    Xz,
    /// The YZ plane.
    Yz,
}

impl BasePlane {
    /// Every base plane, XY, XZ, YZ.
    pub const ALL: [BasePlane; 3] = [BasePlane::Xy, BasePlane::Xz, BasePlane::Yz];

    /// The word of the base plane (`XY`), as the tree and the cards write it.
    #[must_use]
    pub fn word(self) -> qymcad_phrase::Key {
        match self {
            BasePlane::Xy => qymcad_phrase::key!("pp-base-xy"),
            BasePlane::Xz => qymcad_phrase::key!("pp-base-xz"),
            BasePlane::Yz => qymcad_phrase::key!("pp-base-yz"),
        }
    }

    /// The frame of the base plane in the frame of its component: XY looks along +Z (X along X, Y along Y), XZ along
    /// -Y (X along X, Y along Z), YZ along +X (X along Y, Y along Z). THE door for these frames: a sketch on a base
    /// plane, a datum offset from one, a connector anchored on one and the square the view draws all stand on it, so
    /// a sketch drawn on XZ lies where its plane is drawn.
    #[must_use]
    pub fn frame(self) -> Frame3 {
        match self {
            BasePlane::Xy => Frame3::WORLD,
            BasePlane::Xz => Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z },
            BasePlane::Yz => Frame3 { origin: Point3::ORIGIN, x: Unit3::Y, y: Unit3::Z },
        }
    }

    /// The positive axis across the base plane: +Z from XY, +Y from XZ, +X from YZ. THE side a datum offset from the
    /// plane goes to and a section of the view is shifted along. It is not the normal of [`BasePlane::frame`], which
    /// for XZ is X x Z = -Y, kept so a sketch on XZ is seen from the front. Reported behaviour: an offset of 100 from
    /// XZ was previewed on one side, and Enter put the plane on the other.
    #[must_use]
    pub fn across(self) -> Unit3 {
        match self {
            BasePlane::Xy => Unit3::Z,
            BasePlane::Xz => Unit3::Y,
            BasePlane::Yz => Unit3::X,
        }
    }
}

/// The frame of reference of a sketch: four fixed points and the shift of the origin within the plane.
///
/// The anchor and the origin are separate points on purpose. The origin is a point a person may snap geometry to, and
/// welding glues a point landing on it into it, so the centre of a circle drawn at zero becomes the origin itself. If
/// the axes stood on the origin, moving that circle would move both axes. Reported behaviour: "a dimension to the X or
/// Y axis comes out crooked" (the origin stood at (-23.45, 18.70), the axes had become diagonals), and then "I cannot
/// move a circle away from the origin". The anchor is nobody's geometry: never picked, never welded, never moved; both
/// axis lines run from it to their guides.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchFrame {
    /// The anchor of the axes at (0, 0).
    pub anchor: Id<SketchPointRec>,
    /// The origin at (0, 0): a point geometry may be tied to.
    pub origin: Id<SketchPointRec>,
    /// The guide of the X axis at (1, 0).
    pub x_guide: Id<SketchPointRec>,
    /// The guide of the Y axis at (0, 1).
    pub y_guide: Id<SketchPointRec>,
    /// Where the origin lies within the plane.
    pub shift: FrameShift,
    /// The rule the sketch is seated on a face or a datum plane by; a file that holds none reads
    /// [`SeatRule::PositiveAxes`].
    #[serde(default)]
    pub seat: SeatRule,
}

impl SketchFrame {
    /// The four points of the frame: the anchor, the origin and the two guides. THE door for "the frame's points":
    /// what nothing moves and nothing deletes, what no drawn curve counts as standing on, what a pasted sketch maps
    /// onto the frame of the sketch it lands in.
    pub fn points(&self) -> impl Iterator<Item = Id<SketchPointRec>> + use<> {
        [self.anchor, self.origin, self.x_guide, self.y_guide].into_iter()
    }

    /// Whether `point` is one of the four points of the frame ([`SketchFrame::points`]).
    #[must_use]
    pub fn holds(&self, point: Id<SketchPointRec>) -> bool {
        self.points().any(|p| p == point)
    }
}

/// Where the origin of a sketch lies within its plane, and how its axes are turned there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FrameShift {
    /// At the projection of the plane's own origin.
    Projected,
    /// Shifted along the plane's axes by this much (snapped to an edge or a vertex when the plane was chosen). It
    /// travels with the plane frame, so it does not depend on where the body is placed.
    Shifted(Point2),
    /// Shifted along the plane's axes by `at` and the axes turned about the origin there by `turn`, counter-clockwise
    /// seen from the side the normal points to: the sketch moved within its plane, never off it.
    Turned {
        /// The shift along the plane's axes.
        at: Point2,
        /// The turn of the axes about the normal.
        turn: Angle,
    },
}

impl FrameShift {
    /// THE SHIFT `at` AND THE TURN `turn` AS THE PLAINEST SHIFT THAT SAYS THEM: none at all at the plane's own origin
    /// unturned, a shift alone unturned. THE door every writer of a sketch's place within its plane takes.
    #[must_use]
    pub fn of(at: Point2, turn: Angle) -> FrameShift {
        if turn.to_radians().abs() > qymcad_math::tol::PARALLEL.to_radians() {
            return FrameShift::Turned { at, turn };
        }
        let still = qymcad_math::tol::SAME_POINT.mm;
        if at.x.abs() <= still && at.y.abs() <= still { FrameShift::Projected } else { FrameShift::Shifted(at) }
    }

    /// Where the origin stands along the plane's axes.
    #[must_use]
    pub fn at(self) -> Point2 {
        match self {
            FrameShift::Projected => Point2::ORIGIN,
            FrameShift::Shifted(at) | FrameShift::Turned { at, .. } => at,
        }
    }

    /// The turn of the axes about the normal.
    #[must_use]
    pub fn turn(self) -> Angle {
        match self {
            FrameShift::Projected | FrameShift::Shifted(_) => Angle::ZERO,
            FrameShift::Turned { turn, .. } => turn,
        }
    }

    /// THE FRAME OF A SKETCH SHIFTED SO ON `plane`: the origin moved along the plane's axes by [`FrameShift::at`] and
    /// the axes turned about the normal there by [`FrameShift::turn`]. The one rule of where a sketch stands on its
    /// plane, for the rebuild that seats it and the tool that shows where a move puts it alike.
    #[must_use]
    pub fn laid_on(self, plane: Frame3) -> Frame3 {
        match self {
            FrameShift::Projected => plane,
            FrameShift::Shifted(by) => Frame3 { origin: plane.lift(by), ..plane },
            FrameShift::Turned { at, turn } => {
                let about = qymcad_math::Rotation3::about(plane.normal(), turn);
                Frame3 { origin: plane.lift(at), x: about.apply_unit(plane.x), y: about.apply_unit(plane.y) }
            }
        }
    }

    /// The plane a frame laid by this shift stands on ([`FrameShift::laid_on`] undone): the axes turned back by the
    /// turn, the origin stepped back along them by the shift.
    #[must_use]
    pub fn plane_of(self, frame: Frame3) -> Frame3 {
        let back = qymcad_math::Rotation3::about(frame.normal(), Angle::radians(-self.turn().to_radians()));
        let axes = Frame3 { origin: frame.origin, x: back.apply_unit(frame.x), y: back.apply_unit(frame.y) };
        let at = self.at();
        Frame3 { origin: axes.lift(Point2 { x: -at.x, y: -at.y }), ..axes }
    }
}

/// A point of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchPointRec {
    /// The id.
    pub id: Id<SketchPointRec>,
    /// Where it stands, in sketch units.
    pub at: Point2,
    /// Who made it: the person, or a dimension standing on a place of a curve ([`SketchRec::dimension_anchors`]).
    #[serde(default, skip_serializing_if = "PointMade::is_drawn")]
    pub made: PointMade,
}

impl SketchPointRec {
    /// A point the person drew, or one laid as drawn: `id` standing at `at`.
    #[must_use]
    pub fn drawn(id: Id<SketchPointRec>, at: Point2) -> SketchPointRec {
        SketchPointRec { id, at, made: PointMade::Drawn }
    }
}

/// Who made a point of a sketch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointMade {
    /// The person, a tool laying it as theirs, or a file read.
    #[default]
    Drawn,
    /// A dimension from a middle or a quadrant of a curve, made there for it to stand on: the dimension's own.
    ForDimension,
}

impl PointMade {
    /// Whether the point is drawn: the shape the file leaves out.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        *self == PointMade::Drawn
    }
}
