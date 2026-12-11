//! The constraints and dimensions of a sketch, and the figures that hold themselves by some of them.
//!
//! Schema 2 kept a constraint without an id - a dimension carried its number, its formula and its label in the
//! constraint itself - and a figure kept copies of the constraints it holds itself by. Schema 3 gives every constraint
//! an id, a dimension its value, mode and label, and a figure the ids of its own constraints. The ids are handed out
//! here; a figure's own constraints are found among the sketch's by kind and points, as the program that wrote the
//! file found them; a named dimension by the set of the points (and curves) it ties.

use qymcad_doc::{
    ArcPoints, ConstraintKind, ConstraintRec, CurveRef, CurveSide, DimLabel, DimMode, Dimension, DistanceAxis, EdgeEnd,
    EdgeSide, EllipseFrame, EllipseSpan, FigureRec, FigureShape, Id, LabelAlong, LabelStand, LinePoints, OnCircle,
    PolygonFrame, RectAnchor, RectCorners, RectDiagonals, RectFrame, RectSides, RoundSize, SketchFrame, Touch,
    TouchPlaces, Turning, Value, ValueInput,
};
use qymcad_math::{Angle, Length, Relative};

use super::super::old::shape::IdFour;
use super::super::old::sketch::{
    Constraint as Old, CurveRef as OldCurve, EntityKind as OldEntity, FigureShape as OldShape, RectAnchor as OldAnchor,
    Sketch, SketchOffset,
};
use super::sketch::turning;
use super::{Ctx, id};
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// A dimension of a sketch by the points and curves it ties, for the names given to dimensions.
pub(crate) struct DimensionAt {
    /// The sketch.
    pub(crate) sketch: u64,
    /// The ids it ties, ascending.
    pub(crate) key: Vec<u64>,
    /// The dimension.
    pub(crate) constraint: Id<ConstraintRec>,
}

/// The constraints of a sketch made, each beside the old constraint it is.
pub(crate) struct Constraints {
    /// The records, in the order of the old list.
    pub(crate) records: Vec<ConstraintRec>,
    /// For every old constraint, its record's id, when it was kept.
    by_old: Vec<Option<Id<ConstraintRec>>>,
}

/// Where the label of a dimension stands, from the offset and the share along its line schema 2 kept.
fn label(off: f64, at: Option<f64>) -> DimLabel {
    let stand = if off.abs() > 0.0 { LabelStand::Off(Length::mm(off)) } else { LabelStand::Default };
    let along = at.map_or(LabelAlong::Default, |share| LabelAlong::Share(Relative::of(share)));
    DimLabel { stand, along }
}

/// What a dimension of schema 2 held: its number, its formula, whether it drove, where its label stood.
struct OldDimension<'d> {
    number: f64,
    expr: &'d str,
    driven: bool,
    off: f64,
    at: Option<f64>,
}

/// What the number of a dimension of a kind may be: a length is above zero, an opening between lines in (0, 180),
/// an angle at a vertex in (0, 360). A number of schema 2 outside is brought in: a length or a distance from a line
/// is its size (the sign of a distance from a line was its side, kept by the kind), an angle taken in its turn.
fn within(kind: &ConstraintKind, number: f64) -> Option<f64> {
    let number = if matches!(kind, ConstraintKind::AngleLines { .. }) {
        number.rem_euclid(180.0)
    } else if matches!(kind, ConstraintKind::Angle { .. }) {
        number.rem_euclid(360.0)
    } else {
        number.abs()
    };
    (number.is_finite() && number > 0.0).then_some(number)
}

/// A dimension of schema 3. A reference stands at the number it measured and keeps the formula it was typed as for
/// when it drives again, as the released dimension kept its `expr` beside its number.
fn dimension(cx: &mut Ctx<'_>, kind: &ConstraintKind, old: &OldDimension<'_>) -> Option<Dimension> {
    let number = within(kind, old.number)?;
    let typed = cx.typed(old.expr, number);
    let (value, kept) = if old.driven {
        let kept = match typed.input() {
            ValueInput::Formula(formula) => Some(formula.clone()),
            ValueInput::Literal(_) => None,
        };
        (Value::literal(number), kept)
    } else {
        (typed, None)
    };
    Some(Dimension {
        value,
        mode: if old.driven { DimMode::Driven } else { DimMode::Driving },
        label: label(old.off, old.at),
        kept,
    })
}

/// The ids a dimension of schema 2 was named by: the ids of the points it ties and of the curves it measures to,
/// ascending.
fn key(old: &Old) -> Option<Vec<u64>> {
    let mut ids = match old {
        Old::Distance { a, b, .. } => vec![*a, *b],
        Old::Angle { a, b, c, .. } | Old::DistancePL { p: a, a: b, b: c, .. } => vec![*a, *b, *c],
        Old::ArcLength { c, a, b, .. } => vec![*c, *a, *b],
        Old::AngleLines { a, b, c, d, .. } => vec![*a, *b, *c, *d],
        Old::Diameter { c, .. } => vec![*c],
        Old::EdgeDistance { c1, c2, .. } => vec![*c1, *c2],
        Old::CurveDistance { from, to, .. } => {
            let mut v = curve_points(from);
            v.extend(curve_points(to));
            v.extend(curve_id(from));
            v.extend(curve_id(to));
            v
        }
        Old::Fixed { .. }
        | Old::Horizontal { .. }
        | Old::Vertical { .. }
        | Old::Orientation { .. }
        | Old::Coincident { .. }
        | Old::Parallel { .. }
        | Old::Perpendicular { .. }
        | Old::Equal { .. }
        | Old::Collinear { .. }
        | Old::Midpoint { .. }
        | Old::Tangent { .. }
        | Old::CircleTangent { .. }
        | Old::Symmetric { .. }
        | Old::PointOnLine { .. }
        | Old::EqualRadius { .. }
        | Old::PointOnCircle { .. }
        | Old::PointOnEllipse { .. }
        | Old::PointOnCurve { .. }
        | Old::TangentCurves { .. }
        | Old::Concentric { .. } => return None,
    };
    ids.sort_unstable();
    Some(ids)
}

/// The points a curve reference stands on.
fn curve_points(curve: &OldCurve) -> Vec<u64> {
    match curve {
        OldCurve::Point { p } => vec![*p],
        OldCurve::Line { a, b } => vec![*a, *b],
        OldCurve::Round { c } => vec![*c],
        OldCurve::Arc { c, a, b, .. } => vec![*c, *a, *b],
        OldCurve::Oval { c, ma, mi, span } => {
            let mut v = vec![*c, *ma, *mi];
            if let Some(s) = span {
                v.extend([s.from, s.to]);
            }
            v
        }
        OldCurve::Spline { .. } => Vec::new(),
    }
}

/// The curve a reference names by id: a spline.
fn curve_id(curve: &OldCurve) -> Option<u64> {
    match curve {
        OldCurve::Spline { curve } => Some(*curve),
        OldCurve::Point { .. }
        | OldCurve::Line { .. }
        | OldCurve::Round { .. }
        | OldCurve::Arc { .. }
        | OldCurve::Oval { .. } => None,
    }
}

/// The two end points of an old segment or arc, by their numbers.
#[derive(Clone, Copy)]
struct OldEnds {
    a: u64,
    b: u64,
}

/// A segment by its ends.
fn line(ends: OldEnds) -> Result<LinePoints, UpgradeRefusal> {
    Ok(LinePoints { start: id(ends.a)?, end: id(ends.b)? })
}

/// A curve as a constraint of schema 3 names it.
fn curve(old: &OldCurve) -> Result<CurveRef, UpgradeRefusal> {
    Ok(match old {
        OldCurve::Point { p } => CurveRef::Point { point: id(*p)? },
        OldCurve::Line { a, b } => CurveRef::Line(line(OldEnds { a: *a, b: *b })?),
        OldCurve::Round { c } => CurveRef::Round { centre: id(*c)? },
        OldCurve::Arc { c, a, b, winding } => {
            CurveRef::Arc(ArcPoints { centre: id(*c)?, start: id(*a)?, end: id(*b)?, turning: turning(*winding) })
        }
        OldCurve::Oval { c, ma, mi, span } => CurveRef::Oval {
            ellipse: EllipseFrame { centre: id(*c)?, major: id(*ma)?, minor: id(*mi)? },
            span: match span {
                Some(s) => Some(EllipseSpan { from: id(s.from)?, to: id(s.to)?, turning: turning(s.winding) }),
                None => None,
            },
        },
        OldCurve::Spline { curve } => CurveRef::Spline { curve: id(*curve)? },
    })
}

/// The arc of `sketch` running between points `a` and `b`, when there is one and no line does.
fn arc_between(sketch: &Sketch, ends: OldEnds) -> Option<ArcPoints> {
    let OldEnds { a, b } = ends;
    let line = sketch
        .entities
        .iter()
        .any(|e| matches!(e.kind, OldEntity::Line { a: x, b: y } if (x == a && y == b) || (x == b && y == a)));
    if line {
        return None;
    }
    sketch.entities.iter().find_map(|e| match e.kind {
        OldEntity::Arc { center, a: x, b: y, ccw } if (x == a && y == b) || (x == b && y == a) => Some(ArcPoints {
            centre: id(center).ok()?,
            start: id(x).ok()?,
            end: id(y).ok()?,
            turning: if ccw { Turning::CounterClockwise } else { Turning::Clockwise },
        }),
        OldEntity::Line { .. }
        | OldEntity::Arc { .. }
        | OldEntity::Circle { .. }
        | OldEntity::Ellipse { .. }
        | OldEntity::Spline { .. } => None,
    })
}

/// A constraint of schema 3 and its dimension.
struct Made {
    kind: ConstraintKind,
    dimension: Option<Dimension>,
}

/// A constraint of schema 3 and its dimension, the points it ties taken through `pt`.
fn convert(
    cx: &mut Ctx<'_>,
    sketch: &Sketch,
    old: &Old,
    pt: &dyn Fn(u64) -> u64,
) -> Result<Option<Made>, UpgradeRefusal> {
    let kind = kind_of(sketch, old, pt)?;
    let Some(held) = held_of(old) else { return Ok(Some(Made { kind, dimension: None })) };
    let Some(made) = dimension(cx, &kind, &held) else {
        cx.left(LeftWhat::Dimension);
        return Ok(None);
    };
    Ok(Some(Made { kind, dimension: Some(made) }))
}

/// The kind of schema 3 an old constraint is, the points it ties taken through `pt`.
fn kind_of(sketch: &Sketch, old: &Old, pt: &dyn Fn(u64) -> u64) -> Result<ConstraintKind, UpgradeRefusal> {
    let i = |raw: u64| id(pt(raw));
    let l = |a: u64, b: u64| line(OldEnds { a: pt(a), b: pt(b) });
    Ok(match old {
        Old::Fixed { p } => ConstraintKind::Fixed { point: i(*p)? },
        Old::Horizontal { a, b } => ConstraintKind::Horizontal { first: i(*a)?, second: i(*b)? },
        Old::Vertical { a, b } => ConstraintKind::Vertical { first: i(*a)?, second: i(*b)? },
        Old::Orientation { a, b, deg } => ConstraintKind::Orientation { side: l(*a, *b)?, turn: Angle::degrees(*deg) },
        Old::Coincident { a, b } => ConstraintKind::Coincident { first: i(*a)?, second: i(*b)? },
        Old::Distance { a, b, axis, .. } => {
            ConstraintKind::Distance { first: i(*a)?, second: i(*b)?, axis: distance_axis(*axis) }
        }
        Old::Parallel { a, b, c, d } => ConstraintKind::Parallel { first: l(*a, *b)?, second: l(*c, *d)? },
        Old::Perpendicular { a, b, c, d } => ConstraintKind::Perpendicular { first: l(*a, *b)?, second: l(*c, *d)? },
        Old::Equal { a, b, c, d } => ConstraintKind::Equal { first: l(*a, *b)?, second: l(*c, *d)? },
        Old::Angle { a, b, c, .. } => ConstraintKind::Angle { from: i(*a)?, vertex: i(*b)?, to: i(*c)? },
        Old::Collinear { a, b, c, d } => ConstraintKind::Collinear { first: l(*a, *b)?, second: l(*c, *d)? },
        Old::Midpoint { p, a, b } => match arc_between(sketch, OldEnds { a: *a, b: *b }) {
            Some(arc) => ConstraintKind::MidpointOnArc { point: i(*p)?, of: arc },
            None => ConstraintKind::Midpoint { point: i(*p)?, of: l(*a, *b)? },
        },
        Old::Tangent { a, b, c, r } => {
            ConstraintKind::Tangent { line: l(*a, *b)?, centre: i(*c)?, fallback_radius: Length::mm(*r) }
        }
        Old::CircleTangent { c1, c2, external } => ConstraintKind::CircleTangent {
            first_centre: i(*c1)?,
            second_centre: i(*c2)?,
            touch: if *external { Touch::External } else { Touch::Internal },
        },
        Old::Symmetric { a, b, la, lb } => {
            ConstraintKind::Symmetric { first: i(*a)?, second: i(*b)?, axis: l(*la, *lb)? }
        }
        Old::PointOnLine { p, a, b } => ConstraintKind::PointOnLine { point: i(*p)?, line: l(*a, *b)? },
        Old::EqualRadius { c1, c2 } => ConstraintKind::EqualRadius { first_centre: i(*c1)?, second_centre: i(*c2)? },
        Old::PointOnCircle { p, c } => ConstraintKind::PointOnCircle { point: i(*p)?, centre: i(*c)? },
        Old::PointOnEllipse { p, c, ma, mi } => ConstraintKind::PointOnEllipse {
            point: i(*p)?,
            ellipse: EllipseFrame { centre: i(*c)?, major: i(*ma)?, minor: i(*mi)? },
        },
        Old::PointOnCurve { p, on } => ConstraintKind::PointOnCurve { point: i(*p)?, curve: curve(on)? },
        Old::TangentCurves { one, other, near, end } => ConstraintKind::TangentCurves {
            first: curve(one)?,
            second: curve(other)?,
            near: near.as_ref().map(|n| TouchPlaces { first: n.u, second: n.v }),
            // the end the two curves touch at: the released program kept it after the point was deleted, and a point
            // that is gone is no end; the curves stay tangent
            at_end: end.filter(|end| sketch.points.iter().any(|point| point.id == *end)).map(i).transpose()?,
        },
        Old::Concentric { c1, c2 } => ConstraintKind::Concentric { first_centre: i(*c1)?, second_centre: i(*c2)? },
        Old::AngleLines { a, b, c, d, .. } => ConstraintKind::AngleLines { first: l(*a, *b)?, second: l(*c, *d)? },
        Old::Diameter { c, diam, .. } => ConstraintKind::Diameter {
            centre: i(*c)?,
            size: if *diam { RoundSize::Diameter } else { RoundSize::Radius },
        },
        Old::DistancePL { p, a, b, d, .. } => {
            ConstraintKind::DistancePL { point: i(*p)?, line: l(*a, *b)?, side: side_of_sign(*d) }
        }
        Old::EdgeDistance { c1, c2, m1, m2, .. } => ConstraintKind::EdgeDistance {
            first: EdgeEnd { centre: i(*c1)?, side: edge_side(*m1) },
            second: EdgeEnd { centre: i(*c2)?, side: edge_side(*m2) },
        },
        Old::CurveDistance { from, to, .. } => ConstraintKind::CurveDistance { from: curve(from)?, to: curve(to)? },
        Old::ArcLength { c, a, b, ccw, .. } => ConstraintKind::ArcLength {
            arc: ArcPoints {
                centre: i(*c)?,
                start: i(*a)?,
                end: i(*b)?,
                turning: if *ccw { Turning::CounterClockwise } else { Turning::Clockwise },
            },
        },
    })
}

/// What an old dimension held besides its points; `None` for a constraint that measures nothing.
fn held_of(old: &Old) -> Option<OldDimension<'_>> {
    match old {
        Old::Distance { d, off, expr, driven, at, .. }
        | Old::DistancePL { d, off, expr, driven, at, .. }
        | Old::EdgeDistance { d, off, expr, driven, at, .. }
        | Old::CurveDistance { d, off, expr, driven, at, .. } => {
            Some(OldDimension { number: *d, expr, driven: *driven, off: *off, at: *at })
        }
        Old::Angle { deg, expr, driven, off, at, .. } | Old::AngleLines { deg, expr, driven, off, at, .. } => {
            Some(OldDimension { number: *deg, expr, driven: *driven, off: *off, at: *at })
        }
        Old::Diameter { d, expr, driven, at, .. } => {
            Some(OldDimension { number: *d, expr, driven: *driven, off: 0.0, at: *at })
        }
        Old::ArcLength { len, off, expr, driven, .. } => {
            Some(OldDimension { number: *len, expr, driven: *driven, off: *off, at: None })
        }
        Old::Fixed { .. }
        | Old::Horizontal { .. }
        | Old::Vertical { .. }
        | Old::Orientation { .. }
        | Old::Coincident { .. }
        | Old::Parallel { .. }
        | Old::Perpendicular { .. }
        | Old::Equal { .. }
        | Old::Collinear { .. }
        | Old::Midpoint { .. }
        | Old::Tangent { .. }
        | Old::CircleTangent { .. }
        | Old::Symmetric { .. }
        | Old::PointOnLine { .. }
        | Old::EqualRadius { .. }
        | Old::PointOnCircle { .. }
        | Old::PointOnEllipse { .. }
        | Old::PointOnCurve { .. }
        | Old::TangentCurves { .. }
        | Old::Concentric { .. } => None,
    }
}

/// The axis of an old distance by its code: 1 level, 2 upright, any other aligned.
fn distance_axis(code: u8) -> DistanceAxis {
    match code {
        1 => DistanceAxis::Horizontal,
        2 => DistanceAxis::Vertical,
        _ => DistanceAxis::Aligned,
    }
}

/// The side of a point-line distance by the sign schema 2 kept: below nought the point stands to the right of the
/// line.
fn side_of_sign(d: f64) -> CurveSide {
    if d < 0.0 { CurveSide::Right } else { CurveSide::Left }
}

/// Where on a circle an edge distance is taken, by the sign schema 2 kept.
fn edge_side(sign: i8) -> EdgeSide {
    match sign.signum() {
        -1 => EdgeSide::Near,
        1 => EdgeSide::Far,
        _ => EdgeSide::Centre,
    }
}

impl Constraints {
    /// The constraints of `sketch`, a constraint naming the origin with an axis guide put on the anchor of `frame`.
    pub(crate) fn of(cx: &mut Ctx<'_>, sketch: &Sketch, frame: &SketchFrame) -> Result<Constraints, UpgradeRefusal> {
        let origin = frame.origin.raw();
        let anchor = frame.anchor.raw();
        let guides = [frame.x_guide.raw(), frame.y_guide.raw()];
        let mut records = Vec::with_capacity(sketch.constraints.len());
        let mut by_old = Vec::with_capacity(sketch.constraints.len());
        for old in &sketch.constraints {
            let points = old_points(old);
            let on_axis = points.contains(&origin) && guides.iter().any(|g| points.contains(g));
            let pt = |raw: u64| if on_axis && raw == origin { anchor } else { raw };
            match convert(cx, sketch, old, &pt)? {
                Some(Made { kind, dimension }) => {
                    let made: Id<ConstraintRec> = cx.fresh()?;
                    records.push(ConstraintRec { id: made, kind, dimension });
                    by_old.push(Some(made));
                }
                None => by_old.push(None),
            }
        }
        Ok(Constraints { records, by_old })
    }

    /// The dimensions of the sketch `sketch` by the ids each was named by.
    pub(crate) fn dimensions_of(&self, sketch: &Sketch) -> Vec<DimensionAt> {
        sketch
            .constraints
            .iter()
            .zip(&self.by_old)
            .filter_map(|(old, made)| Some(DimensionAt { sketch: sketch.id, key: key(old)?, constraint: (*made)? }))
            .collect()
    }

    /// The id of the constraint at `place` of the old list, when it was kept.
    fn at(&self, place: usize) -> Option<Id<ConstraintRec>> {
        self.by_old.get(place).copied().flatten()
    }

    /// The ids of the constraints of `sketch` a figure holds itself by: those `holds` picks among the old list.
    fn own(&self, sketch: &Sketch, holds: &dyn Fn(&Old) -> bool) -> Vec<Id<ConstraintRec>> {
        sketch
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| holds(c))
            .filter_map(|(place, _)| self.at(place))
            .collect()
    }

    /// The figures of `sketch`.
    pub(crate) fn figures(&self, cx: &mut Ctx<'_>, sketch: &Sketch) -> Result<Vec<FigureRec>, UpgradeRefusal> {
        let mut out = Vec::with_capacity(sketch.figures.len());
        let held_curve = |e: &u64| sketch.entities.iter().any(|curve| curve.id == *e);
        let held_point = |p: &u64| sketch.points.iter().any(|point| point.id == *p);
        for figure in &sketch.figures {
            // The released program kept a figure whose points or curves were deleted. A figure holds its curves by
            // its points: with one of them gone it holds nothing, and its curves that stay are plain curves.
            let frame_held = match &figure.shape {
                OldShape::Rectangle(frame) => {
                    let IdFour { first, second, third, fourth } = frame.corners;
                    let corner = match frame.anchor {
                        OldAnchor::Corner(corner) => Some(corner),
                        OldAnchor::Centre => None,
                    };
                    [first, second, third, fourth, frame.centre].iter().chain(corner.iter()).all(held_point)
                        && frame.diagonals.iter().all(|d| held_curve(&d.first) && held_curve(&d.second))
                }
                OldShape::Polygon | OldShape::Slot => true,
            };
            if !(frame_held && figure.curves.iter().all(held_curve)) {
                cx.left(LeftWhat::FigureWithoutCurves);
                continue;
            }
            let mut curves = figure.curves.iter().map(|c| id(*c)).collect::<Result<Vec<_>, _>>()?;
            let (shape, own) = match &figure.shape {
                OldShape::Rectangle(frame) => {
                    let corners = &frame.corners;
                    let side = |place: usize| figure.curves.get(place).copied().ok_or_else(|| super::broken(figure.id));
                    let sides = RectSides {
                        first: id(side(0)?)?,
                        second: id(side(1)?)?,
                        third: id(side(2)?)?,
                        fourth: id(side(3)?)?,
                    };
                    let diagonals = match &frame.diagonals {
                        Some(d) => {
                            let made = RectDiagonals { first_third: id(d.first)?, second_fourth: id(d.second)? };
                            for diagonal in [made.first_third, made.second_fourth] {
                                if !curves.contains(&diagonal) {
                                    curves.push(diagonal);
                                }
                            }
                            Some(made)
                        }
                        None => None,
                    };
                    let rect = RectFrame {
                        corners: RectCorners {
                            first: id(corners.first)?,
                            second: id(corners.second)?,
                            third: id(corners.third)?,
                            fourth: id(corners.fourth)?,
                        },
                        sides,
                        centre: id(frame.centre)?,
                        diagonals,
                        anchor: match frame.anchor {
                            OldAnchor::Corner(corner) => RectAnchor::Corner(id(corner)?),
                            OldAnchor::Centre => RectAnchor::Centre,
                        },
                    };
                    let holds = |c: &Old| rect_holds(c, frame);
                    (FigureShape::Rectangle(rect), self.own(sketch, &holds))
                }
                OldShape::Polygon => {
                    let polygon = polygon(cx, sketch, &figure.curves)?;
                    let holds = |c: &Old| figure.own.iter().any(|o| same_constraint(Compared { held: o, asked: c }));
                    let Some(polygon) = polygon else { continue };
                    (FigureShape::Polygon(polygon), self.own(sketch, &holds))
                }
                OldShape::Slot => {
                    let holds = |c: &Old| figure.own.iter().any(|o| same_constraint(Compared { held: o, asked: c }));
                    (FigureShape::Slot, self.own(sketch, &holds))
                }
            };
            out.push(FigureRec { id: id(figure.id)?, shape, curves, own });
        }
        Ok(out)
    }

    /// The dimension that drives an offset: a curve distance from its source to its first copy.
    pub(crate) fn offset_dimension(&self, sketch: &Sketch, offset: &SketchOffset) -> Option<Id<ConstraintRec>> {
        let first = *offset.copies.first()?;
        let source = sketch.entities.iter().find(|e| e.id == offset.source)?;
        let names_source = |c: &OldCurve| {
            matches!(c, OldCurve::Spline { curve } if *curve == offset.source)
                || matches!((c, &source.kind), (OldCurve::Oval { c: centre, .. }, OldEntity::Ellipse { c, .. }) if centre == c)
        };
        let names_copy = |c: &OldCurve| matches!(c, OldCurve::Spline { curve } if *curve == first);
        let place = sketch
            .constraints
            .iter()
            .position(|c| matches!(c, Old::CurveDistance { from, to, .. } if names_source(from) && names_copy(to)))?;
        self.at(place)
    }
}

/// The frame of a regular polygon: its construction circle among its curves, the count of its sides, and the turn
/// and sides by the formulas kept under its centre.
fn polygon(cx: &mut Ctx<'_>, sketch: &Sketch, curves: &[u64]) -> Result<Option<PolygonFrame>, UpgradeRefusal> {
    let mut circle = None;
    let mut centre = 0;
    let mut sides = 0u32;
    for c in curves {
        match sketch.entities.iter().find(|e| e.id == *c).map(|e| &e.kind) {
            Some(OldEntity::Circle { center, .. }) => {
                circle = Some(*c);
                centre = *center;
            }
            Some(OldEntity::Line { .. }) => sides = sides.saturating_add(1),
            Some(OldEntity::Arc { .. } | OldEntity::Ellipse { .. } | OldEntity::Spline { .. }) | None => {}
        }
    }
    let Some(circle) = circle else { return Ok(None) };
    // the released polygon always stood with its corners on its circle
    Ok(Some(PolygonFrame {
        circle: id(circle)?,
        on_circle: OnCircle::Corners,
        sides: cx.value(centre, "sides", f64::from(sides.max(3))),
        turn: cx.formula(centre, "turn"),
    }))
}

/// The points an old constraint ties.
fn old_points(old: &Old) -> Vec<u64> {
    match old {
        Old::Fixed { p } => vec![*p],
        Old::Horizontal { a, b }
        | Old::Vertical { a, b }
        | Old::Orientation { a, b, .. }
        | Old::Coincident { a, b }
        | Old::Distance { a, b, .. } => vec![*a, *b],
        Old::Parallel { a, b, c, d }
        | Old::Perpendicular { a, b, c, d }
        | Old::Equal { a, b, c, d }
        | Old::Collinear { a, b, c, d }
        | Old::AngleLines { a, b, c, d, .. } => vec![*a, *b, *c, *d],
        Old::Angle { a, b, c, .. }
        | Old::Midpoint { p: a, a: b, b: c }
        | Old::PointOnLine { p: a, a: b, b: c }
        | Old::DistancePL { p: a, a: b, b: c, .. }
        | Old::ArcLength { c: a, a: b, b: c, .. }
        | Old::Tangent { a, b, c, .. } => vec![*a, *b, *c],
        Old::CircleTangent { c1, c2, .. }
        | Old::EqualRadius { c1, c2 }
        | Old::Concentric { c1, c2 }
        | Old::EdgeDistance { c1, c2, .. } => vec![*c1, *c2],
        Old::Symmetric { a, b, la, lb } => vec![*a, *b, *la, *lb],
        Old::PointOnCircle { p, c } => vec![*p, *c],
        Old::PointOnEllipse { p, c, ma, mi } => vec![*p, *c, *ma, *mi],
        Old::PointOnCurve { p, on } => core::iter::once(*p).chain(curve_points(on)).collect(),
        Old::TangentCurves { one, other, .. } | Old::CurveDistance { from: one, to: other, .. } => {
            curve_points(one).into_iter().chain(curve_points(other)).collect()
        }
        Old::Diameter { c, .. } => vec![*c],
    }
}

/// Two old constraints compared: one a figure holds and one asked about.
#[derive(Clone, Copy)]
struct Compared<'o> {
    held: &'o Old,
    asked: &'o Old,
}

/// Whether two old constraints are of one kind on the same points in the same order.
fn same_constraint(pair: Compared<'_>) -> bool {
    let Compared { held, asked } = pair;
    core::mem::discriminant(held) == core::mem::discriminant(asked) && old_points(held) == old_points(asked)
}

/// Whether old constraint `c` is one the rectangle `frame` holds itself by: the turns of its sides, or its parallel
/// and square sides, and its centre on the middle of a diagonal.
fn rect_holds(c: &Old, frame: &super::super::old::sketch::RectFrame) -> bool {
    let corners = &frame.corners;
    let (c0, c1, c2, c3) = (corners.first, corners.second, corners.third, corners.fourth);
    let side =
        |a: u64, b: u64| (a == c0 && b == c1) || (a == c3 && b == c2) || (a == c1 && b == c2) || (a == c0 && b == c3);
    matches!(*c, Old::Orientation { a, b, .. } if side(a, b))
        || matches!(*c, Old::Parallel { a, b, c, d } if (a, b, c, d) == (c0, c1, c3, c2) || (a, b, c, d) == (c0, c3, c1, c2))
        || matches!(*c, Old::Perpendicular { a, b, c, d } if (a, b, c, d) == (c0, c1, c0, c3))
        || matches!(*c, Old::Midpoint { p, a, b } if (p, a, b) == (frame.centre, c0, c2))
}
