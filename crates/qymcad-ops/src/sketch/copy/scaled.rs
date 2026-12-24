//! A SCALE ABOUT A POINT. The one job owned here: what of a sketch goes with the points a scale takes, and is taken as
//! many times its size with them - the circles, the lengths typed as numbers, the spacings and the centres of patterns,
//! the stands of the labels of dimensions - and which ties to what stays hold all the same.
//!
//! What a scale is about stands: the zero of the sheet under a circle drawn on it, a pinned corner. A length measured
//! from it is a length of the shape as any other, so a point the scale leaves where it is goes with the shape, and so
//! does an axis of the sheet the scale is about a point of.

use super::super::carry::{each_line_mut, each_point_held};
use super::super::geometry::off_line;
use super::super::translate::layer_curves;
use super::{
    AnyId, BTreeMap, BTreeSet, ConstraintKind, ConstraintRec, DimMode, Dimension, DimensionValue, Edit, EntityKind,
    EntityRec, Id, LabelStand, Length, PatternField, PatternKind, PatternNumber, PatternRec, Point2, Refusal,
    SketchItem, SketchItemValue, SketchPointRec, Specs, StoreEdit, Value, ValueInput, ValueKey, Work,
    measures_a_length, set_value, take_tangents, tol,
};
use crate::held_points;
use qymcad_doc::SketchRec;

/// A scale about a point.
#[derive(Clone, Copy)]
pub(super) struct Scaling {
    /// The point that stays.
    pub(super) about: Point2,
    /// The factor.
    pub(super) factor: f64,
}

impl Scaling {
    /// Where the point `at` goes.
    pub(super) fn point(self, at: Point2) -> Point2 {
        self.about.lerp(at, self.factor)
    }

    /// A length taken along.
    fn length(self, length: Length) -> Length {
        Length::mm(length.mm * self.factor)
    }
}

/// WHAT GOES WITH A SCALE of a sketch: the points it takes, those that stand where it would take them, and the curves
/// and patterns taken whole.
pub(super) struct Scaled {
    scaling: Scaling,
    /// The points the scale writes.
    taken: BTreeSet<Id<SketchPointRec>>,
    /// The points it does not write and that go all the same: a point held still where the scale leaves it, and the
    /// points an offset lays its copies on, the curve offset and its copies both taken.
    along: BTreeSet<Id<SketchPointRec>>,
    /// The points no solve moves.
    held: BTreeSet<Id<SketchPointRec>>,
    /// The curves every point of which goes, a circle only where it is picked itself: a circle about a centre shared
    /// with another keeps its radius.
    curves: BTreeSet<Id<EntityRec>>,
    /// The curve whose radius a centre stands for: the first about it, as the solver reads it.
    rounds: BTreeMap<Id<SketchPointRec>, Id<EntityRec>>,
    /// The patterns taken whole: the source, the copies and the path.
    patterns: Vec<Id<PatternRec>>,
}

impl Scaled {
    /// What goes with the points `taken` a scale of the curves `picked` of `sketch` writes.
    pub(super) fn of(
        sketch: &SketchRec,
        picked: &[Id<EntityRec>],
        taken: BTreeSet<Id<SketchPointRec>>,
        scaling: Scaling,
    ) -> Scaled {
        let held = held_points(sketch);
        let stands = |at: Point2| scaling.point(at).distance(at) <= tol::SAME_POINT.mm;
        let along = held.iter().copied().filter(|p| sketch.point_at(*p).is_some_and(stands)).collect();
        let picked: BTreeSet<Id<EntityRec>> = picked.iter().copied().collect();
        let mut rounds = BTreeMap::new();
        for curve in sketch.entities.iter() {
            if let Some(centre) = curve.kind.round_centre() {
                rounds.entry(centre).or_insert(curve.id);
            }
        }
        let (curves, patterns) = (BTreeSet::new(), Vec::new());
        let mut going = Scaled { scaling, taken, along, held, curves, rounds, patterns };
        // laid by a projection or an offset, or its radius pinned: its size is not the scale's
        let mut kept = layer_curves(sketch);
        kept.extend(sketch.constraints.iter().filter_map(|one| {
            let ConstraintKind::FixedRadius { centre } = &one.kind else { return None };
            going.rounds.get(centre).copied()
        }));
        going.curves = sketch
            .entities
            .iter()
            .filter(|curve| !kept.contains(&curve.id) && going.sizes(curve, &picked))
            .map(|curve| curve.id)
            .collect();
        let offsets = sketch.offsets.iter().filter(|offset| {
            going.curves.contains(&offset.source) && offset.copies.iter().all(|copy| picked.contains(copy))
        });
        let copies = offsets.flat_map(|offset| &offset.copies).filter_map(|copy| sketch.entities.get(*copy));
        let their_points: Vec<Id<SketchPointRec>> = copies.flat_map(|copy| copy.kind.points()).collect();
        going.along.extend(their_points);
        going.patterns = sketch.patterns.iter().filter(|p| going.takes_pattern(p)).map(|p| p.id).collect();
        going
    }

    /// Whether every point of `curve` goes, one of them written or the curve a circle picked.
    fn sizes(&self, curve: &EntityRec, picked: &BTreeSet<Id<EntityRec>>) -> bool {
        let points = curve.kind.points();
        let written = match &curve.kind {
            EntityKind::Circle { .. } => picked.contains(&curve.id),
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                points.iter().any(|point| self.taken.contains(point))
            }
        };
        written && points.iter().all(|point| self.goes(*point))
    }

    /// Whether the point `point` goes: written, or standing where the scale would take it.
    fn goes(&self, point: Id<SketchPointRec>) -> bool {
        self.taken.contains(&point) || self.along.contains(&point)
    }

    /// Whether `pattern` goes whole, so that its copies stand as many times further apart.
    fn takes_pattern(&self, pattern: &PatternRec) -> bool {
        let path: &[Id<EntityRec>] = match &pattern.kind {
            PatternKind::Path(path) => &path.path,
            PatternKind::Linear(_) | PatternKind::Circular(_) | PatternKind::Mirror(_) => &[],
        };
        let curves = [pattern.source.as_slice(), pattern.copies.as_slice(), path].concat();
        let points = [pattern.points.as_slice(), pattern.point_copies.as_slice()].concat();
        curves.iter().all(|curve| self.curves.contains(curve)) && points.iter().all(|point| self.goes(*point))
    }

    /// WHETHER `constraint` HOLDS AMONG WHAT GOES ALONE, so that it holds after the scale as it did before, a length of
    /// it taken along: every point it stands on goes, or is an end of a held line the scale is about a point of; the
    /// curve whose radius it reads is sized; and something of it is written.
    pub(super) fn takes(&self, sketch: &SketchRec, constraint: &ConstraintRec) -> bool {
        let straights = self.straights(sketch, &constraint.kind);
        let (mut every, mut some) = (true, false);
        each_point_held(sketch, &constraint.kind, &mut |point| {
            every &= self.goes(point) || straights.contains(&point);
            some |= self.taken.contains(&point);
            if !reads_radii(&constraint.kind) {
                return;
            }
            if let Some(round) = self.rounds.get(&point) {
                every &= self.curves.contains(round);
                some |= self.curves.contains(round);
            }
        });
        every && some
    }

    /// The ends of the held lines `kind` names that run through the point scaled about: such a line, an axis of the
    /// sheet through its zero, is the same straight after the scale, its ends taken along it.
    fn straights(&self, sketch: &SketchRec, kind: &ConstraintKind) -> BTreeSet<Id<SketchPointRec>> {
        let mut ends = BTreeSet::new();
        let mut named = kind.clone();
        each_line_mut(&mut named, &mut |line| {
            let held = self.held.contains(&line.start) && self.held.contains(&line.end);
            if held && off_line(sketch, self.scaling.about, *line).is_some_and(|off| off <= tol::SAME_POINT.mm) {
                ends.extend([line.start, line.end]);
            }
        });
        ends
    }

    /// The ties among `lifted` that do not hold after the scale.
    pub(super) fn broken(&self, sketch: &SketchRec, lifted: Vec<AnyId>) -> Vec<AnyId> {
        let holds = |tie: &AnyId| {
            matches!(tie, AnyId::Constraint(id)
                if sketch.constraints.get(*id).is_some_and(|tie| self.takes(sketch, tie)))
        };
        lifted.into_iter().filter(|tie| !holds(tie)).collect()
    }

    /// THE LENGTHS TYPED AS NUMBERS OF WHAT GOES - the driving length dimensions, the width and the height of an
    /// ellipse, the spacings of a pattern -, with their numbers: a scale takes them along, or the solve would pull the
    /// scaled curves back to them. A length a formula holds is the formula's.
    pub(super) fn lengths(&self, sketch: &SketchRec) -> Vec<TypedLength> {
        let dimensions = sketch.constraints.iter().filter(|c| measures_a_length(c)).filter_map(|c| {
            let Dimension { value, mode, .. } = c.dimension.as_ref()?;
            let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: c.id });
            (*mode == DimMode::Driving && self.takes(sketch, c)).then(|| TypedLength::of(key, value)).flatten()
        });
        let item = |item: SketchItem, value: &Value| {
            TypedLength::of(ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item }), value)
        };
        let mut lengths: Vec<TypedLength> = dimensions.collect();
        for curve in self.curves.iter().filter_map(|curve| sketch.entities.get(*curve)) {
            let EntityKind::Ellipse { values, .. } = &curve.kind else { continue };
            lengths.extend(values.width.as_ref().and_then(|width| item(SketchItem::EllipseWidth(curve.id), width)));
            lengths.extend(values.height.as_ref().and_then(|height| item(SketchItem::EllipseHeight(curve.id), height)));
        }
        for pattern in self.patterns.iter().filter_map(|pattern| sketch.patterns.get(*pattern)) {
            let number = |field| SketchItem::Pattern(PatternNumber { pattern: pattern.id, field });
            match &pattern.kind {
                PatternKind::Linear(linear) => {
                    lengths.extend(item(number(PatternField::Spacing), &linear.first.spacing));
                    let second = linear.second.as_ref().map(|row| &row.spacing);
                    lengths.extend(second.and_then(|spacing| item(number(PatternField::SecondSpacing), spacing)));
                }
                PatternKind::Path(path) => lengths.extend(item(number(PatternField::Spacing), &path.spacing)),
                PatternKind::Circular(_) | PatternKind::Mirror(_) => {}
            }
        }
        lengths
    }

    /// Writes what goes into the sketch of `work`: the points and the tangents given at them, the radii of the circles,
    /// the stands of the labels of dimensions, the centres circular patterns turn about.
    pub(super) fn write(&self, work: &mut Work<'_, '_>) {
        let scaling = self.scaling;
        let labelled: Vec<Id<ConstraintRec>> = work
            .sketch
            .constraints
            .iter()
            .filter(|c| c.dimension.as_ref().is_some_and(|d| matches!(d.label.stand, LabelStand::Off(_))))
            .filter(|c| self.takes(&work.sketch, c))
            .map(|c| c.id)
            .collect();
        for point in &self.taken {
            if let Some(at) = work.at(*point) {
                work.move_point(*point, scaling.point(at));
            }
        }
        take_tangents(work, &self.taken, &|v| v * scaling.factor);
        let mut curves = StoreEdit::over(&mut work.sketch.entities);
        for curve in &self.curves {
            if let Some(EntityKind::Circle { radius, .. }) = curves.get_mut(*curve).map(|curve| &mut curve.kind) {
                *radius = scaling.length(*radius);
            }
        }
        let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
        for id in labelled {
            if let Some(dimension) = constraints.get_mut(id).and_then(|c| c.dimension.as_mut())
                && let LabelStand::Off(off) = &mut dimension.label.stand
            {
                *off = scaling.length(*off);
            }
        }
        let mut patterns = StoreEdit::over(&mut work.sketch.patterns);
        for id in &self.patterns {
            if let Some(PatternKind::Circular(circular)) = patterns.get_mut(*id).map(|pattern| &mut pattern.kind) {
                circular.centre = scaling.point(circular.centre);
            }
        }
    }
}

/// Whether a constraint reads the radius of the curve about a centre it names.
fn reads_radii(kind: &ConstraintKind) -> bool {
    matches!(
        kind,
        ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
    )
}

/// A length to take along and its number.
pub(super) struct TypedLength {
    /// Where it is kept.
    key: ValueKey,
    /// Its number before the scale.
    number: f64,
}

impl TypedLength {
    /// The length kept under `key` as `value`; `None` for one a formula holds.
    pub(super) fn of(key: ValueKey, value: &Value) -> Option<TypedLength> {
        match value.input() {
            ValueInput::Literal(number) => Some(TypedLength { key, number: *number }),
            ValueInput::Formula(_) => None,
        }
    }
}

/// Writes the lengths `typed` taken `factor` times.
pub(super) fn write_lengths(edit: &mut Edit<'_>, typed: Vec<TypedLength>, factor: f64) -> Result<(), Refusal> {
    for TypedLength { key, number } in typed {
        set_value(edit, key, &ValueInput::Literal(number * factor), &Specs)?;
    }
    Ok(())
}
