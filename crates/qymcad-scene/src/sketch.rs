//! The sketches shown in the 3D view, each on its plane in the world, with what of it a person sees and clicks there:
//! its curves, its points, its closed contours and its texts. The one job owned here is "a sketch as the 3D view shows
//! it", so the drawing and the pick read the same points, outlines and letters.
//!
//! Reported behaviour: the outline of a sketch on a moved part stood where the part had been. The plane of a sketch is
//! its part's frame placed by the document's one door of world placements, so it moves with the part.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::OnceLock;

use qymcad_curve2::text::{TextPlace, placed_loop};
use qymcad_curve2::{Closure, Contour, Curve, TaggedEdge};
use qymcad_doc::{
    AnyId, ComponentRec, ContourAsked, ContourRec, EntityKind, EntityRec, EntityUse, Id, ItemRef, SketchPointRec,
    SketchRec, TextRec, world_by,
};
use qymcad_math::{AxisLine, Box2, Frame3, Point2, Point3, Span2, Span3, tol};
use qymcad_scheme::Role;

use crate::datum::{PlaneMet, plane_met};
use crate::look::{asked, look_of};
use crate::region::RegionsCut;
use crate::shown::Rules;
use crate::{Look, Shown};

/// One sketch shown in the 3D view.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The component it belongs to.
    pub owner: Id<ComponentRec>,
    /// Its plane in the world: its part's frame placed by the door of world placements, so it moves with the part.
    pub frame: Frame3,
    /// Its curves, in the coordinates of the sketch, in the order of their ids: [`SceneSketch::curve`] finds one by it.
    pub curves: Vec<SceneCurve>,
    /// Its points, the origin among them, in the order of their ids; the anchor and the guides of its frame are no
    /// points a person sees.
    pub points: Vec<ScenePoint>,
    /// Its closed contours, the letters of its texts among them.
    pub contours: Vec<SceneContour>,
    /// Its texts, by the outlines of their letters.
    pub texts: Vec<SceneText>,
    /// The guides of its frame the axes of its sheet run through: an axis selected is held as its guide.
    pub guides: AxisGuides,
    /// How it looks.
    pub look: Look,
    /// The regions of its contours cut into triangles so far ([`SceneSketch::region`]).
    pub(crate) regions: RegionsCut,
    /// The box of what it draws, once asked ([`crate::scene_bounds`]).
    pub(crate) drawn: DrawnBox,
}

/// The box of what a sketch shown draws, found at the first asking. A clone starts with none: it may be placed
/// elsewhere.
#[derive(Default)]
pub(crate) struct DrawnBox {
    found: OnceLock<Option<Span3>>,
}

impl DrawnBox {
    /// The box, found by `find` the first time.
    pub(crate) fn of(&self, find: impl FnOnce() -> Option<Span3>) -> Option<Span3> {
        *self.found.get_or_init(find)
    }
}

impl Clone for DrawnBox {
    fn clone(&self) -> DrawnBox {
        DrawnBox::default()
    }
}

impl PartialEq for DrawnBox {
    /// What was found so far is no part of what a sketch shows.
    fn eq(&self, _other: &DrawnBox) -> bool {
        true
    }
}

impl fmt::Debug for DrawnBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

/// The guides of the frame of a sketch, the points the axes of its sheet run through from the anchor: no points a
/// person sees, so an axis of the sheet selected is held in the selection as its guide (the released sketch selected
/// an axis as a line for the constraint or the dimension taken after).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AxisGuides {
    /// The guide of the X axis, at (1, 0).
    pub x: Id<SketchPointRec>,
    /// The guide of the Y axis, at (0, 1).
    pub y: Id<SketchPointRec>,
}

impl AxisGuides {
    /// The guides of `sketch`'s frame.
    #[must_use]
    pub fn of(sketch: &SketchRec) -> AxisGuides {
        AxisGuides { x: sketch.frame.x_guide, y: sketch.frame.y_guide }
    }
}

impl SceneSketch {
    /// The curve shown of the stored curve `entity`; `None` where it shows none.
    #[must_use]
    pub fn curve(&self, entity: Id<EntityRec>) -> Option<&SceneCurve> {
        let at = self.curves.binary_search_by_key(&entity, |curve| curve.entity).ok()?;
        self.curves.get(at)
    }

    /// The point shown of the stored point `id`; `None` where it shows none.
    #[must_use]
    pub fn point(&self, id: Id<SketchPointRec>) -> Option<&ScenePoint> {
        let at = self.points.binary_search_by_key(&id, |point| point.id).ok()?;
        self.points.get(at)
    }

    /// A point of the sketch in the world.
    #[must_use]
    pub fn lift(&self, p: Point2) -> Point3 {
        self.frame.lift(p)
    }

    /// Where `line` meets the plane of the sketch; `None` when it runs along it. The point of the sketch there is
    /// `self.frame.project(met.at)`.
    #[must_use]
    pub fn meet(&self, line: AxisLine) -> Option<PlaneMet> {
        plane_met(self.frame, line)
    }
}

/// One curve of a sketch shown.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneCurve {
    /// The stored curve.
    pub entity: Id<EntityRec>,
    /// Geometry or a construction aid (drawn dashed).
    pub usage: EntityUse,
    /// Drawn by the person, or laid by a projection that follows its body.
    pub source: CurveSource,
    /// The exact curve.
    pub curve: Curve,
    /// The points it stands on (its ends, its centre, its middle): drawn with it while it is lit.
    pub points: Vec<Id<SketchPointRec>>,
}

/// Where a curve of a sketch comes from, as its colour tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveSource {
    /// Drawn, or laid by a projection laid once: the person's own.
    Own,
    /// Laid by a projection that follows its body: the body sets it at every rebuild.
    FollowsBody,
}

/// What a point of a sketch is to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SketchPointRole {
    /// A point the person drew, or one a projection drives.
    Drawn,
    /// The origin of the sketch: a point geometry may be tied to, which yields to a drawn point in the same place.
    Origin,
}

/// One point of a sketch shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenePoint {
    /// The point.
    pub id: Id<SketchPointRec>,
    /// Where it stands, in the coordinates of the sketch.
    pub at: Point2,
    /// What it is to a person.
    pub role: SketchPointRole,
    /// Whether a curve stands on it.
    pub stands: PointStands,
}

/// Whether a curve of the sketch stands on a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointStands {
    /// No curve: a point standing alone.
    Alone,
    /// A curve stands on it: an end, a middle.
    OnCurve,
    /// The centre of a circle, an arc or an ellipse (a polygon's too, the centre of its circle): off the curve, drawn
    /// always, the handle a round shape is led by.
    Centre,
}

/// What an edge of a contour shown is cut from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContourEdge {
    /// A curve of the sketch.
    Curve(Id<EntityRec>),
    /// The outline of a letter of a text.
    Letter(Id<TextRec>),
}

/// One closed contour of a sketch shown.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneContour {
    /// The contour.
    pub id: Id<ContourRec>,
    /// Its exact outline, in the coordinates of the sketch.
    pub outline: Contour<ContourEdge>,
    /// The contour it lies directly inside, as the document keeps the nesting ([`ContourRec::parent`]); `None` for an
    /// outermost one. Its region is the area inside it less the contours whose parent it is, so a painter filling the
    /// region reads the nesting the profile is built by and never guesses it from the outlines.
    pub parent: Option<Id<ContourRec>>,
}

/// One text of a sketch shown.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneText {
    /// The text.
    pub id: Id<TextRec>,
    /// Whether its outlines are geometry or a construction aid.
    pub usage: EntityUse,
    /// The curves of the outlines of its letters where the text stands, at its evaluated height.
    pub outlines: Vec<Curve>,
    /// The box of its outlines, in the coordinates of the sketch: where a click takes the text.
    pub bounds: Span2,
}

/// The sketches shown, each on its plane in the world.
pub(crate) fn sketches_of(rules: &Rules<'_>) -> Vec<SceneSketch> {
    let input = rules.input;
    let view = rules.view;
    let mut out = Vec::new();
    for sketch in view.sketches().iter() {
        let item = ItemRef::Record(AnyId::Sketch(sketch.id));
        let Shown::Yes(standing) = rules.item(item) else { continue };
        let Some(plane) = input.derived.sketch(sketch.id) else { continue };
        let Ok(world) = world_by(&view, item, input.derived.assembly()) else { continue };
        // a sketch a gizmo drags stands carried on its plane before the move is applied, as a body does
        // ([`crate::Carried`]); what is built on it stands where the document has it until then
        let world = crate::input::carried_world(input.carried, item, world);
        let Some(owner) = rules.holder(AnyId::Sketch(sketch.id)).and_then(|n| view.node(n)).map(|n| n.part) else {
            continue;
        };
        let above = view.components().ancestry(owner);
        let wanted = asked(input.tool_looks, &|asked| {
            asked == item || matches!(asked, ItemRef::Record(AnyId::Component(c)) if above.contains(&c))
        });
        let mut laid = input.curves.geometry(sketch).into_iter().peekable();
        let curves = sketch
            .entities
            .iter()
            .filter_map(|e| {
                // both run in the order of the records; a construction aid is no geometry curve and is laid here
                let known = laid.next_if(|curve| curve.tag == e.id).map(|laid| laid.curve);
                known.or_else(|| input.curves.curve(sketch, e)).map(|curve| SceneCurve {
                    entity: e.id,
                    usage: e.usage,
                    source: if qymcad_ops::curve_follows_body(sketch, e.id) {
                        CurveSource::FollowsBody
                    } else {
                        CurveSource::Own
                    },
                    curve,
                    points: e.kind.points(),
                })
            })
            .collect();
        let places = text_places(rules, sketch);
        // a sketch of a neighbour drawn as a ghost, as the neighbour's bodies are
        let look = look_of(input.palette.colour(Role::SketchEdge3d), standing, &wanted);
        out.push(SceneSketch {
            sketch: sketch.id,
            owner,
            frame: plane.frame.moved(world),
            curves,
            points: points_of(sketch),
            contours: contours_of(rules, sketch, &places),
            texts: texts_of(sketch, &places),
            guides: AxisGuides::of(sketch),
            look,
            regions: RegionsCut::default(),
            drawn: DrawnBox::default(),
        });
    }
    out
}

/// The points of `sketch` a person sees ([`SketchRec::unseen_points`] left out).
fn points_of(sketch: &SketchRec) -> Vec<ScenePoint> {
    let frame = sketch.frame;
    let alone: BTreeSet<Id<SketchPointRec>> = sketch.lone_points().map(|p| p.id).collect();
    let centres: BTreeSet<Id<SketchPointRec>> = sketch
        .entities
        .iter()
        .filter_map(|entity| match &entity.kind {
            EntityKind::Arc(arc) => Some(arc.centre),
            EntityKind::Circle { centre, .. } => Some(*centre),
            EntityKind::Ellipse { frame, .. } => Some(frame.centre),
            EntityKind::Line(_) | EntityKind::Spline { .. } => None,
        })
        .collect();
    let unseen = sketch.unseen_points();
    sketch
        .points
        .iter()
        .filter(|p| !unseen.contains(&p.id))
        .map(|p| ScenePoint {
            id: p.id,
            at: p.at,
            role: if p.id == frame.origin { SketchPointRole::Origin } else { SketchPointRole::Drawn },
            stands: if alone.contains(&p.id) {
                PointStands::Alone
            } else if centres.contains(&p.id) {
                PointStands::Centre
            } else {
                PointStands::OnCurve
            },
        })
        .collect()
}

/// Where every text of `sketch` with an evaluated height stands: its height, its turn and its start.
fn text_places(rules: &Rules<'_>, sketch: &SketchRec) -> BTreeMap<Id<TextRec>, TextPlace> {
    let evaluation = &rules.input.doc.evaluation;
    sketch.texts.iter().filter_map(|text| Some((text.id, qymcad_ops::text_place(sketch, text, evaluation)?))).collect()
}

/// The texts of `sketch` whose height is evaluated, by the outlines of their letters laid by the one text door.
fn texts_of(sketch: &SketchRec, places: &BTreeMap<Id<TextRec>, TextPlace>) -> Vec<SceneText> {
    sketch
        .texts
        .iter()
        .filter_map(|text| {
            let place = *places.get(&text.id)?;
            let outlines: Vec<Curve> = text.outlines.iter().flat_map(|l| placed_loop(&l.curves, place)).collect();
            let laid = outlines.iter().flat_map(|c| c.polyline(tol::SAG_MAX));
            let Box2::Spanned(bounds) = Box2::of_points(laid) else { return None };
            Some(SceneText { id: text.id, usage: text.usage, outlines, bounds })
        })
        .collect()
}

/// The closed contours of `sketch` a region can still be made of ([`SketchRec::contour_use`]): a contour of curves as
/// the door of stored curves lays it, a contour of a letter as the one text door lays its loop where its text stands.
/// A contour waiting for its region, lost, or whose outline does not close is not shown.
fn contours_of(rules: &Rules<'_>, sketch: &SketchRec, places: &BTreeMap<Id<TextRec>, TextPlace>) -> Vec<SceneContour> {
    let closed: Vec<&ContourRec> = sketch.usable_contours(ContourAsked::Region).collect();
    let of_curves: Vec<&ContourRec> = closed.iter().copied().filter(|c| c.glyph.is_none()).collect();
    let mut outlines = rules.input.curves.outlines(sketch, &of_curves).into_iter();
    closed
        .into_iter()
        .filter_map(|contour| {
            let edges = if let Some(glyph) = contour.glyph {
                let place = *places.get(&glyph.text)?;
                let text = sketch.texts.get(glyph.text)?;
                let at = usize::try_from(glyph.outline).ok()?;
                placed_loop(&text.outlines.get(at)?.curves, place)
                    .into_iter()
                    .map(|curve| TaggedEdge { curve, tag: ContourEdge::Letter(text.id) })
                    .collect()
            } else {
                let laid = outlines.next().flatten()?;
                laid.edges()
                    .iter()
                    .map(|e| TaggedEdge { curve: e.curve.clone(), tag: ContourEdge::Curve(e.tag) })
                    .collect()
            };
            let outline = Contour::new(edges).ok()?;
            (outline.closure() == Closure::Closed).then_some(SceneContour {
                id: contour.id,
                outline,
                parent: contour.parent,
            })
        })
        .collect()
}
