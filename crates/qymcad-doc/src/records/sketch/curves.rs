//! A sketch read as exact plane curves: THE door that turns a stored curve into the [`Curve`] it is, and the curves
//! and the outline of a contour built from it. Every reader of stored curves - the operations, the rebuild, the scene,
//! the export - takes a curve through here, so a trim, a profile, the outline drawn and the drawing written agree on
//! what a stored curve is.
//!
//! A curve of a projection that follows its body is laid again from the body by every rebuild and may stand elsewhere
//! than its points say until the points are written back; a reader holding those laid curves passes them as
//! [`LaidCurves`], and they are read in place of the stored points.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::arrange::{Pieces, Region, TaggedCurve};
use qymcad_curve2::weld::chains;
use qymcad_curve2::{
    Arc2, BSpline, Closure, Contour, Curve, EllipseArc2, Ends2, NodeTangents, Segment2, SplineThrough, Sweep,
    TaggedEdge, Winding,
};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Point2, each_once, tol};

use crate::StoreEdit;

use super::{
    ArcPoints, ArriveTangent, ContourAsked, ContourClosure, ContourRec, ContourUse, EllipseFrame, EllipseSpan,
    EntityKind, EntityRec, EntityUse, Id, LeaveTangent, LinePoints, LostWhy, RegionMark, SketchPointRec, SketchRec,
    SplineEnds, SplineNode, Turning, curves_of,
};

/// The curves of a sketch laid over its stored points: the curves of its projections that follow their body, as the
/// last rebuild laid them from the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaidCurves<'a> {
    /// No curve is laid: every curve is read as its points stand.
    Nothing,
    /// The curves laid, each by the stored curve it stands for; a curve not in the map is read as its points stand.
    Over(&'a BTreeMap<Id<EntityRec>, Curve>),
}

impl<'a> LaidCurves<'a> {
    /// The curve laid over the stored curve `entity`; `None` where it is read as its points stand.
    #[must_use]
    pub(super) fn over(self, entity: Id<EntityRec>) -> Option<&'a Curve> {
        match self {
            LaidCurves::Nothing => None,
            LaidCurves::Over(laid) => laid.get(&entity),
        }
    }

    /// Whether the curves laid are those of `kept`, what [`LaidCurves::kept`] made before.
    pub(super) fn same_as(self, kept: &BTreeMap<Id<EntityRec>, Curve>) -> bool {
        match self {
            LaidCurves::Nothing => kept.is_empty(),
            LaidCurves::Over(laid) => laid == kept,
        }
    }

    /// The curves laid, to be kept with what was worked out from them.
    pub(super) fn kept(self) -> BTreeMap<Id<EntityRec>, Curve> {
        match self {
            LaidCurves::Nothing => BTreeMap::new(),
            LaidCurves::Over(laid) => laid.clone(),
        }
    }
}

impl<'a> From<Option<&'a BTreeMap<Id<EntityRec>, Curve>>> for LaidCurves<'a> {
    fn from(laid: Option<&'a BTreeMap<Id<EntityRec>, Curve>>) -> LaidCurves<'a> {
        laid.map_or(LaidCurves::Nothing, LaidCurves::Over)
    }
}

impl SketchRec {
    /// The exact curve `entity` is, as the points of the sketch stand; `None` when a point is missing or the shape has
    /// no size (a line shorter than [`tol::SAME_POINT`], a circle of no radius).
    #[must_use]
    pub fn curve(&self, entity: &EntityRec) -> Option<Curve> {
        match &entity.kind {
            EntityKind::Line(line) => self.segment(*line).map(Curve::Line),
            EntityKind::Arc(arc) => self.arc(*arc).map(Curve::Round),
            EntityKind::Circle { centre, radius } => {
                let at = self.point_at(*centre)?;
                (radius.mm > tol::SAME_POINT.mm).then_some(Curve::Round(Arc2 {
                    centre: at,
                    radius: radius.mm,
                    start: Angle::ZERO,
                    sweep: Sweep::Whole,
                }))
            }
            EntityKind::Ellipse { frame, span, values: _ } => self.oval(*frame, span.as_ref()).map(Curve::Oval),
            EntityKind::Spline { nodes, ends } => self.spline(nodes, *ends).map(Curve::Spline),
        }
    }

    /// The curve `entity` is read as: the one `laid` holds for it, else [`SketchRec::curve`].
    #[must_use]
    pub fn curve_as_laid(&self, entity: &EntityRec, laid: LaidCurves<'_>) -> Option<Curve> {
        did(WorkKind::CurveRead, 1);
        laid.over(entity.id).cloned().or_else(|| self.curve(entity))
    }

    /// The segment between the two points of `line`; `None` when a point is missing or they stand closer than
    /// [`tol::SAME_POINT`]. Also reads the axis lines of the frame, which are no stored curves.
    #[must_use]
    pub fn segment(&self, line: LinePoints) -> Option<Segment2> {
        let from = self.point_at(line.start)?;
        let to = self.point_at(line.end)?;
        (from.distance(to) > tol::SAME_POINT.mm).then_some(Segment2 { from, to })
    }

    /// THE AXIS A LINE OF THE SKETCH STANDS ON, laid by `frame` (the plane the sketch stands on): from the line's start
    /// toward its end. THE one reading of a line of a sketch as an axis, for the rebuild (a revolve, a circular array,
    /// a pattern of components) and for the tools that pick one. `None` for a curve no line, one gone, and a line of no
    /// size.
    #[must_use]
    pub fn line_axis(&self, line: Id<EntityRec>, frame: qymcad_math::Frame3) -> Option<qymcad_math::AxisLine> {
        let EntityKind::Line(points) = self.entities.get(line)?.kind else { return None };
        let ends = self.segment(points)?;
        let origin = frame.lift(ends.from);
        let direction = (frame.lift(ends.to) - origin).unit()?;
        Some(qymcad_math::AxisLine { origin, direction })
    }

    /// WHAT BECAME OF THE CONTOUR `contour` this sketch holds, for a record asking `asked` of it: the one rule of a
    /// contour still usable, for the rebuild that builds from the contours still usable, the tools that offer them,
    /// put them back on a record reopened and leave out the lost, and the operations that check them. A contour is
    /// lost when it waits for its region ([`ContourRec::waits`]), a curve of its boundary is gone or a construction
    /// aid, a region is asked and it does not close, or it is the loop of a letter whose text is a construction aid
    /// or holds the loop no more. Whether its curves still bound a region where they now stand is the arrangement's
    /// to say ([`RegionsByCurves::of_contour`]). Reported behaviour: a feature whose sketch lost contours, reopened,
    /// kept them taken, said a contour did not close and offered no Apply.
    #[must_use]
    pub fn contour_use(&self, contour: Id<ContourRec>, asked: ContourAsked) -> ContourUse {
        let Some(record) = self.contours.get(contour) else { return ContourUse::Gone };
        let why = if record.waits() {
            Some(LostWhy::Waits)
        } else if asked == ContourAsked::Region && record.closure == ContourClosure::Open {
            Some(LostWhy::Opens)
        } else if let Some(glyph) = record.glyph {
            let text = self.texts.get(glyph.text).filter(|text| text.usage == EntityUse::Geometry);
            let held = usize::try_from(glyph.outline).ok().and_then(|at| text?.outlines.get(at)).is_some();
            (!held).then_some(LostWhy::Letter)
        } else if record.boundary.iter().all(|curve| self.draws(*curve)) {
            None
        } else {
            Some(LostWhy::NotDrawn)
        };
        why.map_or(ContourUse::Usable, |why| ContourUse::Lost { why })
    }

    /// THE CONTOURS OF THE SKETCH STILL USABLE as `asked` ([`SketchRec::contour_use`]), in the order the sketch holds
    /// them: what a tool offers to pick, what the view shows as regions, what the card of the sketch counts.
    pub fn usable_contours(&self, asked: ContourAsked) -> impl Iterator<Item = &ContourRec> + '_ {
        self.contours.iter().filter(move |c| self.contour_use(c.id, asked) == ContourUse::Usable)
    }

    /// Whether the sketch holds the curve `curve` as geometry: there, and no construction aid - a curve a contour, a
    /// profile or a corner can be made of.
    #[must_use]
    pub fn draws(&self, curve: Id<EntityRec>) -> bool {
        self.entities.get(curve).is_some_and(|e| e.usage == EntityUse::Geometry)
    }

    /// The curves the boundary of `contour` is cut from, each once, in the order the boundary names them, read through
    /// [`SketchRec::curve_as_laid`]; a curve gone or of no size is left out. Empty for the contour of a letter, whose
    /// loop is the text's, not curves of the sketch.
    #[must_use]
    pub fn contour_curves(&self, contour: &ContourRec, laid: LaidCurves<'_>) -> Vec<TaggedCurve<Id<EntityRec>>> {
        each_once(contour.boundary.iter().copied())
            .into_iter()
            .filter_map(|id| {
                let entity = self.entities.get(id)?;
                self.curve_as_laid(entity, laid).map(|curve| TaggedCurve { curve, tag: id })
            })
            .collect()
    }

    /// The exact outline of a contour of curves, each edge tagged with the curve it is cut from. A closed contour is
    /// the outer loop of the region of [`SketchRec::geometry_curves`] whose boundary is cut from exactly its curves
    /// ([`RegionsByCurves::of_contour`]); an open one is the one chain its curves make, end to end. `None` when the
    /// curves no longer make it, and for the contour of a letter.
    #[must_use]
    pub fn contour_outline(&self, contour: &ContourRec, laid: LaidCurves<'_>) -> Option<Contour<Id<EntityRec>>> {
        self.contour_outlines(&[contour], laid, Pieces::Joined).pop().flatten()
    }

    /// THE OUTLINES OF MANY CONTOURS of the sketch, each as [`SketchRec::contour_outline`] gives it, found from one
    /// arrangement of the curves, the edges of a closed contour made of pieces as `pieces` says: joined back into one
    /// edge for each stretch of a curve along it, or a piece between every two places something meets a line, an arc or
    /// a circle - what the released drawing of a sketch wrote (the propeller's hub circle met by two blade lines, two
    /// halves). Every reader of more than one contour asks here, for the arrangement is most of the
    /// work of one outline and the same for all of them.
    #[must_use]
    pub fn contour_outlines(
        &self,
        contours: &[&ContourRec],
        laid: LaidCurves<'_>,
        pieces: Pieces,
    ) -> Vec<Option<Contour<Id<EntityRec>>>> {
        let closes = |c: &ContourRec| c.glyph.is_none() && c.closure == ContourClosure::Closed;
        let arranged = contours.iter().any(|c| closes(c)).then(|| self.arranged(laid, pieces));
        let list = arranged.as_ref().map_or(&[][..], |arranged| arranged.regions.list.as_slice());
        let regions = RegionsByCurves::of(list);
        contours
            .iter()
            .map(|contour| match contour.closure {
                ContourClosure::Closed => regions.of_contour(contour).map(|region| region.outer.clone()),
                ContourClosure::Open => self.open_outline(contour, laid),
            })
            .collect()
    }

    /// The one chain the curves of an open contour make, end to end.
    fn open_outline(&self, contour: &ContourRec, laid: LaidCurves<'_>) -> Option<Contour<Id<EntityRec>>> {
        if contour.glyph.is_some() {
            return None;
        }
        let edges =
            self.contour_curves(contour, laid).into_iter().map(|c| TaggedEdge { curve: c.curve, tag: c.tag }).collect();
        let found = chains(edges, tol::WELD);
        if !found.left.is_empty() {
            return None;
        }
        let mut contours = found.contours.into_iter();
        let one = contours.next()?;
        (contours.next().is_none() && one.closure() == Closure::Open).then_some(one)
    }

    /// Where a point of the sketch stands; `None` when the sketch holds no such point.
    #[must_use]
    pub fn point_at(&self, point: Id<SketchPointRec>) -> Option<Point2> {
        self.points.get(point).map(|p| p.at)
    }

    /// The arc of a circle a stored arc is ([`Arc2::from_ends`]): its radius is the distance of its start from the
    /// centre, ends at one place make the whole circle; `None` for a radius within [`tol::SAME_POINT`].
    fn arc(&self, arc: ArcPoints) -> Option<Arc2> {
        let centre = self.point_at(arc.centre)?;
        let ends = Ends2 { start: self.point_at(arc.start)?, end: self.point_at(arc.end)? };
        Arc2::from_ends(centre, ends, arc.turning.winding())
    }

    /// The ellipse, or arc of one, a stored ellipse is.
    fn oval(&self, frame: EllipseFrame, span: Option<&EllipseSpan>) -> Option<EllipseArc2> {
        let centre = self.point_at(frame.centre)?;
        let major = self.point_at(frame.major)? - centre;
        let minor = self.point_at(frame.minor)? - centre;
        if major.length() <= tol::SAME_POINT.mm || minor.length() <= tol::SAME_POINT.mm {
            return None;
        }
        let whole = EllipseArc2 { centre, major, minor, start: Angle::ZERO, sweep: Sweep::Whole };
        let Some(span) = span else {
            return Some(whole);
        };
        let ends = Ends2 { start: self.point_at(span.from)?, end: self.point_at(span.to)? };
        whole.between_ends(ends, span.turning.winding())
    }

    /// The spline through the nodes of a stored spline.
    fn spline(&self, nodes: &[SplineNode], ends: SplineEnds) -> Option<BSpline> {
        let points: Option<Vec<Point2>> = nodes.iter().map(|n| self.point_at(n.point)).collect();
        let spec = SplineThrough {
            nodes: points?,
            handles: nodes.iter().map(SplineNode::tangents).collect(),
            closure: match ends {
                SplineEnds::Open => Closure::Open,
                SplineEnds::Closed => Closure::Closed,
            },
        };
        BSpline::through(&spec).ok()
    }
}

impl ContourRec {
    /// Whether the contour waits for its region or chain: cut from no curve any more and no loop of a text, kept
    /// because a node reads it, until a region drawn again at its place takes it.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.boundary.is_empty() && self.glyph.is_none()
    }

    /// THE CONTOUR WAITING FOR ITS REGION, the one way a contour comes to wait: no curve, no parent, no letter left in
    /// it - only what tells a region drawn again in its place (whether it closed, where it stood, its mark). A contour
    /// a node still reads whose curves, or whose text, are gone. Reported behaviour: the contour of a letter deleted
    /// kept its text, and the project saved did not open again.
    #[must_use]
    pub fn waiting(self) -> ContourRec {
        ContourRec { boundary: Vec::new(), parent: None, glyph: None, ..self }
    }
}

/// THE REGIONS OF A SKETCH BY THE CURVES THEIR OUTER LOOPS ARE CUT FROM: made once for all the contours looked up, each
/// found among the regions of its own curves. Every reader of more than one contour asks here: looked up in the list,
/// every contour reads the curves of every region, and an extrusion of a thousand contours read a million.
#[derive(Clone, Debug)]
pub struct RegionsByCurves<'r> {
    /// The regions, in the order the arrangement lists them.
    list: &'r [Region<Id<EntityRec>>],
    /// The regions of each set of curves, in that order.
    of_curves: BTreeMap<BTreeSet<Id<EntityRec>>, Vec<&'r Region<Id<EntityRec>>>>,
}

impl<'r> RegionsByCurves<'r> {
    /// The regions of `list`.
    #[must_use]
    pub fn of(list: &'r [Region<Id<EntityRec>>]) -> RegionsByCurves<'r> {
        did(WorkKind::RegionSought, list.len());
        let mut of_curves: BTreeMap<BTreeSet<Id<EntityRec>>, Vec<&'r Region<Id<EntityRec>>>> = BTreeMap::new();
        for region in list {
            of_curves.entry(curves_of(region)).or_default().push(region);
        }
        RegionsByCurves { list, of_curves }
    }

    /// THE REGION `contour` STANDS FOR: the one whose outer loop is cut from exactly the curves of its boundary: the
    /// rule the contours of a sketch are kept by, so a profile and the outline drawn are the same region. Where several
    /// regions are cut from those curves (the two pieces a chord cuts off a circle), the one whose mark stands nearest
    /// that of the contour ([`RegionMark::apart`]); without a mark, the first of them. `None` when no region is, and
    /// for the contour of a letter.
    ///
    /// Where no loop is cut from exactly those curves, the region whose loop runs along all of them and, besides,
    /// round closed curves touching it at one point (a circle tangent to an edge from inside) is taken with those
    /// excursions cut out of its loop: the loop finder of schema 2 left a touching curve out of the loop and out of
    /// the nesting, so the area it bounds belonged to the region. Measured on a sample: an extrusion of a plate with
    /// a circle of r 5 tangent to its edge was refused, and 15 nodes after it went unbuilt.
    #[must_use]
    pub fn of_contour(&self, contour: &ContourRec) -> Option<Cow<'r, Region<Id<EntityRec>>>> {
        if contour.glyph.is_some() {
            return None;
        }
        let wanted: BTreeSet<Id<EntityRec>> = contour.boundary.iter().copied().collect();
        let exact = self.of_curves.get(&wanted).map(Vec::as_slice).unwrap_or_default();
        let found = match contour.mark {
            Some(mark) if exact.len() > 1 => {
                let apart =
                    |r: &Region<Id<EntityRec>>| RegionMark::among(r, exact).map_or(f64::INFINITY, |m| m.apart(&mark));
                exact.iter().copied().min_by(|a, b| apart(a).total_cmp(&apart(b)))
            }
            Some(_) | None => exact.first().copied(),
        };
        if let Some(exact) = found {
            return Some(Cow::Borrowed(exact));
        }
        did(WorkKind::RegionSought, self.list.len());
        self.list.iter().filter(|r| curves_of(r).is_superset(&wanted)).find_map(|r| {
            let kept = r.outer.edges().iter().filter(|e| wanted.contains(&e.tag)).cloned().collect();
            let outer = Contour::new(kept).ok()?;
            let closes = outer.closure() == Closure::Closed && outer.signed_area() > 0.0;
            closes.then(|| Cow::Owned(Region { outer, holes: r.holes.clone() }))
        })
    }

    /// Every region whose outer loop is cut from the curves that of `region` is, itself among them, in the order the
    /// arrangement lists them.
    #[must_use]
    pub fn of_same_curves(&self, region: &Region<Id<EntityRec>>) -> &[&'r Region<Id<EntityRec>>] {
        self.of_curves.get(&curves_of(region)).map(Vec::as_slice).unwrap_or_default()
    }
}

impl SketchRec {
    /// Marks each contour named in `stored` with the mark of the region of its curves whose outer loop stands nearest
    /// the loop given for it, by the centre and the area of each ([`RegionMark::apart`], from the origin of the
    /// sketch): for the reader of a file that told the regions of one set of curves apart by the loop it kept of each.
    /// A contour whose curves bound no region keeps the mark it had.
    pub fn mark_by_loops(&mut self, stored: &BTreeMap<Id<ContourRec>, Contour<()>>) {
        if stored.is_empty() {
            return;
        }
        let arranged = self.arranged(LaidCurves::Nothing, Pieces::Joined);
        let list = &arranged.regions.list;
        let marks = RegionMark::of_all(list);
        let mut contours = StoreEdit::over(&mut self.contours);
        for (id, outline) in stored {
            let (Some(contour), Some(near)) = (contours.get_mut(*id), from_origin(outline)) else {
                continue;
            };
            let wanted: BTreeSet<Id<EntityRec>> = contour.boundary.iter().copied().collect();
            let apart = |r: &Region<Id<EntityRec>>| from_origin(&r.outer).map_or(f64::INFINITY, |m| m.apart(&near));
            let nearest = list
                .iter()
                .zip(&marks)
                .filter(|(r, _)| curves_of(r) == wanted)
                .min_by(|a, b| apart(a.0).total_cmp(&apart(b.0)));
            if let Some((_, Some(mark))) = nearest {
                contour.mark = Some(*mark);
            }
        }
    }
}

/// Where a closed loop stands from the origin of its sketch, as a mark: the centre of its area and its area.
fn from_origin<T: Copy>(outline: &Contour<T>) -> Option<RegionMark> {
    let centre = outline.centroid()?;
    Some(RegionMark { offset: centre - Point2::ORIGIN, area: outline.signed_area().abs() })
}

impl SplineNode {
    /// The tangents the node holds the curve by, or `None` when it follows its neighbours (both automatic). A node
    /// given only one tangent holds the curve by it on both sides.
    #[must_use]
    pub fn tangents(&self) -> Option<NodeTangents> {
        match (self.arrive, self.leave) {
            (ArriveTangent::Given(arrive), LeaveTangent::AsArrived) => Some(NodeTangents { arrive, leave: arrive }),
            (ArriveTangent::Given(arrive), LeaveTangent::Given(leave)) => Some(NodeTangents { arrive, leave }),
            (ArriveTangent::Automatic, LeaveTangent::Given(leave)) => Some(NodeTangents { arrive: leave, leave }),
            (ArriveTangent::Automatic, LeaveTangent::AsArrived) => None,
        }
    }
}

impl Turning {
    /// THE WAY AN ARC TURNS BY A SIGNED TURN - a sweep, the cross product of its spokes or of its chords - read as
    /// [`Winding::of_signed`] reads it: counter-clockwise for zero or more, clockwise below.
    #[must_use]
    pub fn of_signed(turn: f64) -> Turning {
        match Winding::of_signed(turn) {
            Winding::CounterClockwise => Turning::CounterClockwise,
            Winding::Clockwise => Turning::Clockwise,
        }
    }

    /// The way of the plane an arc turning so runs.
    #[must_use]
    pub fn winding(self) -> Winding {
        match self {
            Turning::CounterClockwise => Winding::CounterClockwise,
            Turning::Clockwise => Winding::Clockwise,
        }
    }
}
