//! The sketches: their plane and frame, points and curves, figures, patterns, texts, notes, projections and offsets.
//! The constraints are [`super::constraint`]'s, the contours [`super::contour`]'s.
//!
//! Schema 2 made the frame of reference of a sketch lazily: its origin, anchor and axis guides are 0 until a
//! constraint needed them. Schema 3 holds all four always; the ones never made are made here, where they stand by
//! definition (the anchor and the origin at zero, the guides at one along each axis), and a constraint that named the
//! origin together with a guide - an axis of the sketch as schema 2 first drew it - is put on the anchor, as the
//! program that wrote the file did when it opened it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ArcPoints, ArriveTangent, BasePlane, ConstraintKind, ConstraintRec, ContourRec, CopyEnd, CurveSide, EllipseFrame,
    EllipseSpan, EllipseValues, EntityKind, EntityRec, EntityUse, FontRef, FrameShift, GlyphLoop, Id, LeaveTangent,
    LinePoints, NameKind, NoteRec, OffsetCut, OffsetRec, PatternKind, PatternRec, ProjectedCurve, ProjectionFollow,
    ProjectionRec, ProjectionSource, SketchFrame, SketchPlane, SketchPointRec, SketchRec, SplineEnds, SplineNode,
    TextRec, Turning,
};
use qymcad_kernel_port::{EdgeName, EndFaces, FacePair, NameId};
use qymcad_math::{Angle, Length, Point2, Vec2};

use super::super::old::feature::{FeatureKind as OldKind, FeatureNode};
use super::super::old::sketch::{
    BasePlane as OldBase, Ends, EntityKind as OldEntity, OffsetSide as OldSide, PatternKind as OldPattern, ProjSource,
    Sketch, SketchPlane as OldPlane, SketchText, Winding,
};
use super::constraint::Constraints;
use super::pattern_row::{FIRST_KEYS, OldRow, SECOND_KEYS, row_of};
use super::timeline::Kept;
use super::topo::{Picks, Print, RefOf, seen};
use super::{Ctx, Ordinals, id, name_of};
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// The sketches made, and what the rest of the step reads of them.
pub(crate) struct Sketches {
    /// The sketches.
    pub(crate) records: BTreeMap<Id<SketchRec>, SketchRec>,
    /// The sketch each contour was kept in.
    contours: BTreeMap<u64, u64>,
    /// Every curve kept, by its old id.
    entities: BTreeSet<u64>,
    /// The dimensions, by the points each ties, for the names given to them.
    pub(crate) dimensions: Vec<super::constraint::DimensionAt>,
}

impl Sketches {
    /// The contour of schema 3 old contour `contour` is, when it was kept.
    pub(crate) fn contour(&self, contour: u64) -> Option<Id<ContourRec>> {
        self.contours.get(&contour).and_then(|_| id(contour).ok())
    }

    /// Whether old curve `entity` was kept.
    pub(crate) fn has_entity(&self, entity: u64) -> bool {
        self.entities.contains(&entity)
    }
}

/// The way an arc runs.
pub(crate) fn turning(winding: Winding) -> Turning {
    match winding {
        Winding::Ccw => Turning::CounterClockwise,
        Winding::Cw => Turning::Clockwise,
    }
}

/// A base plane of schema 3.
pub(crate) fn base_plane(base: OldBase) -> BasePlane {
    match base {
        OldBase::XY => BasePlane::Xy,
        OldBase::XZ => BasePlane::Xz,
        OldBase::YZ => BasePlane::Yz,
    }
}

/// THE SKETCHES of the old document.
pub(crate) fn sketches(cx: &mut Ctx<'_>, _kept: &Kept) -> Result<Sketches, UpgradeRefusal> {
    let old = cx.old;
    let mut made = Sketches {
        records: BTreeMap::new(),
        contours: BTreeMap::new(),
        entities: BTreeSet::new(),
        dimensions: Vec::new(),
    };
    let mut ordinals = Ordinals::default();
    for sketch in &old.sketches {
        let ordinal = ordinals.next(NameKind::Sketch);
        let record = one(cx, sketch, ordinal, &mut made)?;
        made.records.insert(record.id, record);
    }
    Ok(made)
}

/// The frame of a sketch: the four points schema 3 holds, the ones schema 2 never made added where they stand.
struct FramePoints {
    frame: SketchFrame,
    added: Vec<SketchPointRec>,
}

/// The frame of `sketch`.
fn frame(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<FramePoints, UpgradeRefusal> {
    let mut added = Vec::new();
    let mut point = |cx: &mut Ctx<'_>, raw: u64, at: Point2| -> Result<Id<SketchPointRec>, UpgradeRefusal> {
        if raw != 0 && sketch.points.iter().any(|p| p.id == raw) {
            return id(raw);
        }
        let made: Id<SketchPointRec> = cx.fresh()?;
        added.push(SketchPointRec::drawn(made, at));
        Ok(made)
    };
    let zero = Point2 { x: 0.0, y: 0.0 };
    let anchor = point(cx, sketch.frame, zero)?;
    let origin = point(cx, sketch.origin, zero)?;
    let x_guide = point(cx, sketch.axis_pts.first, Point2 { x: 1.0, y: 0.0 })?;
    let y_guide = point(cx, sketch.axis_pts.second, Point2 { x: 0.0, y: 1.0 })?;
    let shift = match sketch.origin_uv {
        Some(at) => FrameShift::Shifted(Point2 { x: at.x, y: at.y }),
        None => FrameShift::Projected,
    };
    Ok(FramePoints {
        frame: SketchFrame { anchor, origin, x_guide, y_guide, shift, seat: qymcad_math::SeatRule::PositiveAxes },
        added,
    })
}

/// Where a sketch lies; a face of a body that is gone leaves it on XY, counted.
fn plane(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<SketchPlane, UpgradeRefusal> {
    Ok(match &sketch.plane {
        OldPlane::World(base) => SketchPlane::World(base_plane(*base)),
        OldPlane::Datum(plane) if cx.old.planes.iter().any(|p| p.id == *plane) => SketchPlane::Datum(id(*plane)?),
        OldPlane::Face(body, face) if cx.bodies.contains_key(body) => {
            let body = cx.body(*body)?;
            let old = cx.old;
            let node = body.node.raw();
            let hint = seen(Print { at: &face.centroid, way: &face.normal });
            let face = RefOf { node, hint, names: &mut cx.names, picks: Picks::Any }.one(old, face.id);
            SketchPlane::Face { body, face }
        }
        OldPlane::Datum(_) | OldPlane::Face(..) => {
            cx.left(LeftWhat::SketchWithoutFace);
            SketchPlane::World(BasePlane::Xy)
        }
    })
}

/// The points of the sketch, then those of the frame schema 2 never made.
fn points_of(sketch: &Sketch, added: Vec<SketchPointRec>) -> Result<Vec<SketchPointRec>, UpgradeRefusal> {
    let mut points: Vec<SketchPointRec> = Vec::with_capacity(sketch.points.len() + added.len());
    for p in &sketch.points {
        points.push(SketchPointRec::drawn(id(p.id)?, Point2 { x: p.x, y: p.y }));
    }
    points.extend(added);
    Ok(points)
}

/// The curves of the sketch, each noted among the old entities kept.
fn entities_of(cx: &mut Ctx<'_>, sketch: &Sketch, kept: &mut BTreeSet<u64>) -> Result<Vec<EntityRec>, UpgradeRefusal> {
    let mut entities = Vec::with_capacity(sketch.entities.len());
    for e in &sketch.entities {
        let usage = if e.construction { EntityUse::Construction } else { EntityUse::Geometry };
        entities.push(EntityRec { id: id(e.id)?, kind: entity(cx, &e.kind)?, usage });
        kept.insert(e.id);
    }
    Ok(entities)
}

/// The notes of the sketch, each with a fresh id.
fn notes_of(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Vec<NoteRec>, UpgradeRefusal> {
    let mut notes = Vec::with_capacity(sketch.notes.len());
    for note in &sketch.notes {
        notes.push(NoteRec { id: cx.fresh()?, at: Point2 { x: note.x, y: note.y }, text: note.text.clone() });
    }
    Ok(notes)
}

/// One sketch.
fn one(cx: &mut Ctx<'_>, sketch: &Sketch, ordinal: u32, made: &mut Sketches) -> Result<SketchRec, UpgradeRefusal> {
    let FramePoints { frame, added } = frame(cx, sketch)?;
    let plane = plane(cx, sketch)?;
    let mut points = points_of(sketch, added)?;
    let mut entities = entities_of(cx, sketch, &mut made.entities)?;
    let freed = off_the_frame(cx, &frame, &mut points, &mut entities)?;
    let mut constraints = Constraints::of(cx, sketch, &frame)?;
    constraints.records.extend(freed);
    let figures = constraints.figures(cx, sketch)?;
    let offsets = offsets(sketch, &constraints)?;
    let contours = super::contour::contours(cx, sketch)?;
    for contour in &contours.records {
        made.contours.insert(contour.id.raw(), sketch.id);
    }
    made.dimensions.extend(constraints.dimensions_of(sketch));
    let notes = notes_of(cx, sketch)?;
    let mut patterns = patterns(cx, sketch)?;
    let converted =
        super::held::Converted { points: &points, entities: &entities, constraints: &mut constraints.records };
    super::held::hold_copies(cx, sketch, converted, &mut patterns)?;
    let mut record = SketchRec {
        id: id(sketch.id)?,
        name: name_of(&sketch.name, NameKind::Sketch, ordinal),
        plane,
        frame,
        source: sketch.source.filter(|s| cx.old.sources.iter().any(|f| f.id == *s)).map(id).transpose()?,
        points: points.into_iter().collect(),
        entities: entities.into_iter().collect(),
        constraints: constraints.records.into_iter().collect(),
        figures: figures.into_iter().collect(),
        patterns: patterns.into_iter().collect(),
        texts: texts(cx, sketch)?.into_iter().collect(),
        notes: notes.into_iter().collect(),
        projections: projections(cx, sketch)?.into_iter().collect(),
        offsets: offsets.into_iter().collect(),
        contours: contours.records.into_iter().collect(),
        remembered: qymcad_doc::RememberedRegions::default(),
    };
    record.mark_by_loops(&contours.loops);
    Ok(record)
}

/// THE CURVES TAKEN OFF THE FRAME: schema 2 let a curve stand on a point of the frame itself (the released drawing
/// welded an end drawn at zero into the origin), and schema 3 keeps the frame the sketch's reference and the curves
/// the person's. Each point of the frame a curve stands on gets a point of its own at its place, the curves standing
/// on that one instead, tied to the point of the frame by a coincidence - what the drawing of schema 3 lays for an end
/// put on the origin. Answers the coincidences.
fn off_the_frame(
    cx: &mut Ctx<'_>,
    frame: &SketchFrame,
    points: &mut Vec<SketchPointRec>,
    entities: &mut [EntityRec],
) -> Result<Vec<ConstraintRec>, UpgradeRefusal> {
    let of_frame = [frame.anchor, frame.origin, frame.x_guide, frame.y_guide];
    let mut swap: BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>> = BTreeMap::new();
    let mut ties = Vec::new();
    for e in entities.iter() {
        for held in e.kind.points().into_iter().filter(|p| of_frame.contains(p)) {
            if swap.contains_key(&held) {
                continue;
            }
            let own: Id<SketchPointRec> = cx.fresh()?;
            let at = points.iter().find(|p| p.id == held).map_or(Point2 { x: 0.0, y: 0.0 }, |p| p.at);
            points.push(SketchPointRec::drawn(own, at));
            let _swapped = swap.insert(held, own);
            ties.push(ConstraintRec {
                id: cx.fresh()?,
                kind: ConstraintKind::Coincident { first: own, second: held },
                dimension: None,
            });
        }
    }
    let moved = |p: &mut Id<SketchPointRec>| {
        if let Some(own) = swap.get(p) {
            *p = *own;
        }
    };
    for e in entities.iter_mut() {
        rewired(&mut e.kind, &moved);
    }
    Ok(ties)
}

/// Every point `kind` stands on passed through `moved`.
fn rewired(kind: &mut EntityKind, moved: &dyn Fn(&mut Id<SketchPointRec>)) {
    match kind {
        EntityKind::Line(l) => {
            moved(&mut l.start);
            moved(&mut l.end);
        }
        EntityKind::Arc(arc) => {
            moved(&mut arc.centre);
            moved(&mut arc.start);
            moved(&mut arc.end);
        }
        EntityKind::Circle { centre, .. } => moved(centre),
        EntityKind::Ellipse { frame, span, .. } => {
            moved(&mut frame.centre);
            moved(&mut frame.major);
            moved(&mut frame.minor);
            if let Some(span) = span {
                moved(&mut span.from);
                moved(&mut span.to);
            }
        }
        EntityKind::Spline { nodes, .. } => {
            for node in nodes {
                moved(&mut node.point);
            }
        }
    }
}

/// A curve of schema 3.
fn entity(cx: &mut Ctx<'_>, kind: &OldEntity) -> Result<EntityKind, UpgradeRefusal> {
    Ok(match kind {
        OldEntity::Line { a, b } => EntityKind::Line(LinePoints { start: id(*a)?, end: id(*b)? }),
        OldEntity::Arc { center, a, b, ccw } => EntityKind::Arc(ArcPoints {
            centre: id(*center)?,
            start: id(*a)?,
            end: id(*b)?,
            turning: if *ccw { Turning::CounterClockwise } else { Turning::Clockwise },
        }),
        OldEntity::Circle { center, r } => EntityKind::Circle { centre: id(*center)?, radius: Length::mm(*r) },
        OldEntity::Ellipse { c, ma, mi, span } => {
            let values =
                EllipseValues { width: cx.formula(*c, "w"), height: cx.formula(*c, "h"), turn: cx.formula(*c, "turn") };
            EntityKind::Ellipse {
                frame: EllipseFrame { centre: id(*c)?, major: id(*ma)?, minor: id(*mi)? },
                span: match span {
                    Some(s) => Some(EllipseSpan { from: id(s.from)?, to: id(s.to)?, turning: turning(s.winding) }),
                    None => None,
                },
                values: Box::new(values),
            }
        }
        OldEntity::Spline { nodes, handles, ends } => {
            let mut made = Vec::with_capacity(nodes.len());
            for (place, node) in nodes.iter().enumerate() {
                let handle = handles.get(place).cloned().unwrap_or_default();
                let arrive =
                    handle.arrive.map_or(ArriveTangent::Automatic, |t| ArriveTangent::Given(Vec2 { x: t.u, y: t.v }));
                let leave =
                    handle.leave.map_or(LeaveTangent::AsArrived, |t| LeaveTangent::Given(Vec2 { x: t.u, y: t.v }));
                made.push(SplineNode { point: id(*node)?, arrive, leave });
            }
            let ends = match ends {
                Ends::Open => SplineEnds::Open,
                Ends::Closed => SplineEnds::Closed,
            };
            EntityKind::Spline { nodes: made, ends }
        }
    })
}

/// The patterns of a sketch, their counts, steps and angle by the formulas kept for them.
fn patterns(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Vec<PatternRec>, UpgradeRefusal> {
    let mut out = Vec::with_capacity(sketch.patterns.len());
    let held = |e: &u64| sketch.entities.iter().any(|curve| curve.id == *e);
    for p in &sketch.patterns {
        // The released program kept a pattern whose curves were deleted and drew its copies where they stood. A
        // pattern lays its copies from its curves: with one of them gone it cannot, and its copies stay as plain
        // curves of the sketch.
        if !p.source.iter().all(held) {
            cx.left(LeftWhat::PatternWithoutSource);
            continue;
        }
        let n = p.id;
        let count = |cx: &mut Ctx<'_>, key: &str, count: u32| cx.value(n, key, f64::from(count.max(1)));
        let kind = match p.kind {
            OldPattern::Linear { dx, dy, count: c1, dx2, dy2, count2 } => {
                let c = count(cx, "count", c1);
                let first = row_of(cx, c, OldRow { pattern: n, step: Vec2 { x: dx, y: dy }, keys: FIRST_KEYS });
                let second = if count2 > 1 || cx.formula_text(n, "count2").is_some() {
                    let c = count(cx, "count2", count2);
                    Some(row_of(cx, c, OldRow { pattern: n, step: Vec2 { x: dx2, y: dy2 }, keys: SECOND_KEYS }))
                } else {
                    None
                };
                PatternKind::Linear(Box::new(qymcad_doc::LinearPattern { first, second }))
            }
            OldPattern::Circular { cx: x, cy: y, count: c, total_deg } => {
                PatternKind::Circular(qymcad_doc::CircularPattern {
                    centre: Point2 { x, y },
                    count: count(cx, "count", c),
                    total_angle: cx.value(n, "angle", total_deg),
                })
            }
        };
        let source = p.source.iter().map(|e| id(*e)).collect::<Result<Vec<_>, _>>()?;
        let copies = p.instances.iter().filter(|e| held(e)).map(|e| id(*e)).collect::<Result<Vec<_>, _>>()?;
        // schema 2 patterned curves only
        out.push(PatternRec {
            id: id(n)?,
            source,
            kind,
            copies,
            ties: Vec::new(),
            images: Vec::new(),
            points: Vec::new(),
            point_copies: Vec::new(),
        });
    }
    Ok(out)
}

/// The texts of a sketch: their outlines taken into the text's own frame for a height of 1 mm.
fn texts(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Vec<TextRec>, UpgradeRefusal> {
    let mut out = Vec::with_capacity(sketch.texts.len());
    for t in &sketch.texts {
        let font = (!t.font.family.is_empty() || !t.font.path.is_empty()).then(|| FontRef {
            family: t.font.family.clone(),
            path: t.font.path.clone(),
            face: t.font.index,
        });
        out.push(TextRec {
            id: id(t.id)?,
            at: Point2 { x: t.x, y: t.y },
            height: cx.value(t.id, "height", t.height),
            turn: Angle::degrees(t.angle),
            text: t.text.clone(),
            usage: if t.construction { EntityUse::Construction } else { EntityUse::Geometry },
            outlines: outlines(t),
            font,
        });
    }
    Ok(out)
}

/// The outlines of a text, each loop of its glyphs moved to the text's origin, turned back and scaled to a height of
/// 1 mm; a loop's character is its place among the loops, the one count schema 2 kept.
fn outlines(text: &SketchText) -> Vec<GlyphLoop> {
    let scale = if text.height.abs() > f64::EPSILON { 1.0 / text.height } else { 1.0 };
    let turn = Angle::degrees(-text.angle).to_radians();
    let (sin, cos) = turn.sin_cos();
    let local = |x: f64, y: f64| {
        let (dx, dy) = (x - text.x, y - text.y);
        Point2 { x: (dx * cos - dy * sin) * scale, y: (dx * sin + dy * cos) * scale }
    };
    let mut out = Vec::with_capacity(text.glyphs.len());
    for (place, glyph) in text.glyphs.iter().enumerate() {
        let corners: Vec<Point2> = glyph.iter().map(|p| local(p.x, p.y)).collect();
        let curves = qymcad_curve2::text::loop_lines(&corners);
        out.push(GlyphLoop { character: qymcad_value::count32(place), curves });
    }
    out
}

/// A body's maker asked about against a sketch, by their old numbers.
#[derive(Clone, Copy)]
struct Asked {
    /// The sketch.
    sketch: u64,
    /// The node that makes the body.
    maker: u64,
}

/// Whether the node `maker` stands at or after the node of `sketch` in the old timeline: a body it makes is not built
/// yet where the sketch is.
fn made_later(old: &super::OldDocument, asked: Asked) -> bool {
    let Asked { sketch, maker } = asked;
    let place = |found: &dyn Fn(&FeatureNode) -> bool| old.timeline.iter().position(found);
    let of_sketch = place(&|n| matches!(n.kind, OldKind::Sketch { sketch: s } if s == sketch));
    let of_maker = place(&|n| n.id == maker);
    matches!((of_sketch, of_maker), (Some(here), Some(there)) if there >= here)
}

/// The projections of a sketch whose body the step keeps; one whose body is gone, or is built at or after the sketch
/// (the released program laid it again from wherever the body stood; schema 3 builds in order and a projection reads
/// only what stands before it), leaves its curves as plain curves.
fn projections(cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Vec<ProjectionRec>, UpgradeRefusal> {
    let mut out = Vec::with_capacity(sketch.projections.len());
    for p in &sketch.projections {
        let Some(at) = cx.bodies.get(&p.body).copied() else {
            cx.left(LeftWhat::ProjectionWithoutBody);
            continue;
        };
        if made_later(cx.old, Asked { sketch: sketch.id, maker: at.node }) {
            cx.left(LeftWhat::ProjectionOfLaterBody);
            continue;
        }
        let body = at.body_ref()?;
        let old = cx.old;
        let mut refs = RefOf { node: at.node, hint: None, names: &mut cx.names, picks: Picks::Any };
        let source = match p.src {
            ProjSource::Edge(edge) => ProjectionSource::Edge { body, edge: refs.one(old, edge) },
            ProjSource::Face(face) => ProjectionSource::Face { body, face: refs.one(old, face) },
        };
        let mut curves = Vec::with_capacity(p.entities.len());
        for (place, entity) in p.entities.iter().enumerate() {
            let edge =
                p.edges.get(place).and_then(|e| cx.names.edge_name(old, *e)).unwrap_or_else(|| unnamed_edge(*entity));
            curves.push(ProjectedCurve { entity: id(*entity)?, edge });
        }
        let points = p.points.iter().map(|q| id(*q)).collect::<Result<Vec<_>, _>>()?;
        // The released program kept no usage on a projection; its curves carry it, and one with none was geometry.
        let first = p.entities.first().and_then(|e| sketch.entities.iter().find(|held| held.id == *e));
        let usage = match first {
            Some(held) if held.construction => EntityUse::Construction,
            Some(_) | None => EntityUse::Geometry,
        };
        out.push(ProjectionRec { id: id(p.id)?, source, follow: ProjectionFollow::Associative, points, curves, usage });
    }
    Ok(out)
}

/// The edge a projected curve came from when the old table holds no name for it: a name of its own made from the
/// curve, which no body wears, so the rebuild lays the curve by its place in the projection.
fn unnamed_edge(entity: u64) -> EdgeName {
    let face = qymcad_kernel_port::FaceName::whole(
        qymcad_kernel_port::NodeKey::from_bits(0),
        qymcad_kernel_port::FaceRole::Placed,
        qymcad_kernel_port::NameSource::Place { key: entity },
    );
    let face = NameId::of_face(&face);
    EdgeName { faces: FacePair::of([face, face]), ends: EndFaces::default(), index: 0 }
}

/// The offsets of a sketch, each with the driving dimension the step finds. One whose dimension the person deleted is
/// kept without one, as the released program kept it: its copies held where they stand, never laid again.
fn offsets(sketch: &Sketch, constraints: &Constraints) -> Result<Vec<OffsetRec>, UpgradeRefusal> {
    let mut out = Vec::with_capacity(sketch.offsets.len());
    for o in &sketch.offsets {
        let dimension = constraints.offset_dimension(sketch, o);
        let mut cuts = Vec::with_capacity(o.cuts.len());
        for cut in &o.cuts {
            let end = match cut.end {
                super::super::old::sketch::CopyEnd::Start => CopyEnd::Start,
                super::super::old::sketch::CopyEnd::Finish => CopyEnd::Finish,
            };
            cuts.push(OffsetCut { end, line: id(cut.line)?, point: id(cut.point)? });
        }
        out.push(OffsetRec {
            id: id(o.id)?,
            source: id(o.source)?,
            dimension,
            side: match o.side {
                OldSide::Left => CurveSide::Left,
                OldSide::Right => CurveSide::Right,
            },
            copies: o.copies.iter().map(|c| id(*c)).collect::<Result<Vec<_>, _>>()?,
            cuts,
        });
    }
    Ok(out)
}
