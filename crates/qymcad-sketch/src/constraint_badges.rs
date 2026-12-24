//! The badges of the constraints of the open sketch, laid once on the sheet and both drawn and hit from that one value.
//! The one job owned here: which constraint shows which badge where (one per line a constraint ties, beside the point
//! it holds or over the middle of the line), in what standing, coloured by what the person does with it; the pick's
//! [`ConstraintBadges::lay`] places them on the screen and hides those the "show constraints" switch hides, and the
//! drawing paints exactly the elements that layout shows, each by the one badge door ([`crate::badge`]).
//!
//! A constraint the person did not lay shows no badge: a pin of the frame of the sketch, one a figure holds itself by,
//! the turn of a rectangle (the rule the card lists constraints by). A dimension shows its own label, not a badge.
//! A badge stands on the points as the last solve left them, read off the sketch record.

use std::cell::LazyCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_curve2::Segment2;
use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, CurveRef, EntityKind, Evaluation, Id, ItemRef, LinePoints, SketchPointRec,
    SketchRec,
};
use qymcad_math::{Point2, Point3, tol};
use qymcad_ops::{ConstraintStanding, SketchStandings, StandingOf, TrialProbe, sketch_standings};
use qymcad_pick::{
    BadgeAnchor, BadgeGlyph, BadgeLayout, BadgeRow, BadgeStanding, ConstraintBadges, Hit, HitLayout, Hover,
    LayoutElement, LayoutId, ShowConstraints, Showing, SketchHit,
};
use qymcad_raster::{Anchor, Dash, DrawLayout, GlyphPiece, GlyphShape, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_select::Picked;
use qymcad_tool::{Lit, PathSwitches};
use qymcad_view::{ScreenVec, Sheet};

use crate::badge::{BadgeLook, BadgeSize, BadgeTone, badge};
use crate::card::is_listed;
use crate::common::SHOW_CONSTRAINTS;

/// The number of the layout of the badges of the sketch's constraints among the layouts drawn over the view: the tool's
/// handles are 1.
pub const CONSTRAINT_BADGES: LayoutId = LayoutId { number: 2 };

/// The standing of the constraints of a sketch as the solve judged them: those that argue with the others and those
/// the others hold already. A constraint in both argues: a conflict outranks a repeat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standings {
    conflicts: BTreeSet<Id<ConstraintRec>>,
    redundant: BTreeSet<Id<ConstraintRec>>,
}

/// The constraints of a sketch the solve judged, by what it found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    /// The constraints that argue with the others: they cannot all hold.
    pub conflicts: BTreeSet<Id<ConstraintRec>>,
    /// The constraints the others hold already.
    pub redundant: BTreeSet<Id<ConstraintRec>>,
}

impl Standings {
    /// The standings of `judged`; a constraint judged both arguing and repeated argues.
    #[must_use]
    pub fn of(judged: Judged) -> Standings {
        let Judged { conflicts, redundant } = judged;
        let redundant = redundant.difference(&conflicts).copied().collect();
        Standings { conflicts, redundant }
    }

    /// The standings of `sketch` as the solve judges them ([`sketch_standings`]: one solve by `probe`, the values read
    /// from `evaluation`, each constraint by the rank of the rows at the solution, the rule a new constraint is refused
    /// by). `None` for a sketch no solve answered for (the threads busy, no solver behind the probe): it shows every
    /// badge holding, as it stands before its first solve.
    #[must_use]
    pub fn judged(sketch: &SketchRec, evaluation: &Evaluation, probe: &dyn TrialProbe) -> Option<Standings> {
        let SketchStandings::Judged(judged) = sketch_standings(sketch, evaluation, probe) else {
            return None;
        };
        let mut found = Judged::default();
        for StandingOf { constraint, standing } in judged.iter() {
            match standing {
                ConstraintStanding::Conflict => {
                    found.conflicts.insert(constraint);
                }
                ConstraintStanding::Redundant => {
                    found.redundant.insert(constraint);
                }
                ConstraintStanding::Holds => {}
            }
        }
        Some(Standings::of(found))
    }

    /// Whether `constraint` argues with the others: what the pick shows whatever the switch says, and what draws a
    /// dimension red.
    pub(crate) fn standing(&self, constraint: Id<ConstraintRec>) -> BadgeStanding {
        if self.conflicts.contains(&constraint) { BadgeStanding::Conflict } else { BadgeStanding::Plain }
    }

    /// The tone of the badge of `constraint` by its standing alone: the mark of its row in the panel too.
    pub(crate) fn tone(&self, constraint: Id<ConstraintRec>) -> BadgeTone {
        if self.conflicts.contains(&constraint) {
            BadgeTone::Conflict
        } else if self.redundant.contains(&constraint) {
            BadgeTone::Redundant
        } else {
            BadgeTone::Holds
        }
    }
}

/// Where a badge of a constraint stands, before the pick spreads it among the others: beside a point or over the
/// middle of a line between two points.
#[derive(Clone, Copy)]
enum At {
    /// Beside the point.
    Beside(Id<SketchPointRec>),
    /// Over the middle of the line between the two points.
    Over(Ends),
}

/// A badge a constraint shows: its drawing and where it stands.
#[derive(Clone, Copy)]
struct Shows {
    /// The drawing.
    glyph: BadgeGlyph,
    /// Where it stands.
    at: At,
}

/// The two points a badge stands over the middle of.
#[derive(Clone, Copy)]
struct Ends {
    from: Id<SketchPointRec>,
    to: Id<SketchPointRec>,
}

impl Ends {
    /// The ends of a line.
    fn of(line: LinePoints) -> Ends {
        Ends { from: line.start, to: line.end }
    }
}

/// The badges a constraint of `kind` shows: what each shows and where it stands. One per line a constraint ties (a
/// parallel two, a level one), none for a dimension or the turn of a rectangle; `sketch` names the first points of the
/// curves two touching curves are, where they touch at no end.
fn badges_of(sketch: &SketchRec, kind: &ConstraintKind) -> Vec<Shows> {
    let over = |from, to| At::Over(Ends { from, to });
    match kind {
        ConstraintKind::Fixed { point } => vec![Shows { glyph: BadgeGlyph::Fixed, at: At::Beside(*point) }],
        ConstraintKind::Horizontal { first, second } => {
            vec![Shows { glyph: BadgeGlyph::Horizontal, at: over(*first, *second) }]
        }
        ConstraintKind::Vertical { first, second } => {
            vec![Shows { glyph: BadgeGlyph::Vertical, at: over(*first, *second) }]
        }
        ConstraintKind::Coincident { first, .. } => {
            vec![Shows { glyph: BadgeGlyph::Coincident, at: At::Beside(*first) }]
        }
        ConstraintKind::Parallel { first, second } => {
            over_each(BadgeGlyph::Parallel, TwoLines { first: *first, second: *second })
        }
        ConstraintKind::Perpendicular { first, second } => {
            over_each(BadgeGlyph::Perpendicular, TwoLines { first: *first, second: *second })
        }
        ConstraintKind::Equal { first, second } => {
            over_each(BadgeGlyph::Equal, TwoLines { first: *first, second: *second })
        }
        ConstraintKind::Collinear { first, second } => {
            over_each(BadgeGlyph::Collinear, TwoLines { first: *first, second: *second })
        }
        ConstraintKind::Midpoint { point, .. } | ConstraintKind::MidpointOnArc { point, .. } => {
            vec![Shows { glyph: BadgeGlyph::Midpoint, at: At::Beside(*point) }]
        }
        ConstraintKind::Tangent { line, .. } => {
            vec![Shows { glyph: BadgeGlyph::Tangent, at: At::Over(Ends::of(*line)) }]
        }
        ConstraintKind::CircleTangent { first_centre, second_centre, .. } => {
            vec![Shows { glyph: BadgeGlyph::Tangent, at: over(*first_centre, *second_centre) }]
        }
        ConstraintKind::Symmetric { first, second, .. } => {
            vec![Shows { glyph: BadgeGlyph::Symmetric, at: over(*first, *second) }]
        }
        ConstraintKind::PointOnLine { point, .. } => {
            vec![Shows { glyph: BadgeGlyph::PointOnLine, at: At::Beside(*point) }]
        }
        ConstraintKind::EqualRadius { first_centre, second_centre } => vec![
            Shows { glyph: BadgeGlyph::Equal, at: At::Beside(*first_centre) },
            Shows { glyph: BadgeGlyph::Equal, at: At::Beside(*second_centre) },
        ],
        ConstraintKind::PointOnCircle { point, .. }
        | ConstraintKind::PointOnEllipse { point, .. }
        | ConstraintKind::PointOnCurve { point, .. } => {
            vec![Shows { glyph: BadgeGlyph::PointOnCurve, at: At::Beside(*point) }]
        }
        ConstraintKind::TangentCurves { at_end: Some(end), .. } => {
            vec![Shows { glyph: BadgeGlyph::Tangent, at: At::Beside(*end) }]
        }
        ConstraintKind::TangentCurves { first, second, at_end: None, .. } => {
            match (first_point(sketch, first), first_point(sketch, second)) {
                (Some(one), Some(other)) => vec![Shows { glyph: BadgeGlyph::Tangent, at: over(one, other) }],
                (Some(_) | None, _) => Vec::new(),
            }
        }
        ConstraintKind::Concentric { first_centre, .. } => {
            vec![Shows { glyph: BadgeGlyph::Concentric, at: At::Beside(*first_centre) }]
        }
        // a fixed circle shows the lock of its centre once: its radius held beside it draws no second one
        ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => Vec::new(),
    }
}

/// The two lines a constraint between lines ties.
#[derive(Clone, Copy)]
struct TwoLines {
    first: LinePoints,
    second: LinePoints,
}

/// A badge over each of two lines.
fn over_each(glyph: BadgeGlyph, lines: TwoLines) -> Vec<Shows> {
    vec![Shows { glyph, at: At::Over(Ends::of(lines.first)) }, Shows { glyph, at: At::Over(Ends::of(lines.second)) }]
}

/// The first point a curve a constraint refers to stands on: the first point the curve holds.
fn first_point(sketch: &SketchRec, curve: &CurveRef) -> Option<Id<SketchPointRec>> {
    match curve {
        CurveRef::Point { point } => Some(*point),
        CurveRef::Line(line) => Some(line.start),
        CurveRef::Round { centre } => Some(*centre),
        CurveRef::Arc(arc) => Some(arc.centre),
        CurveRef::Oval { ellipse, .. } => Some(ellipse.centre),
        CurveRef::Spline { curve } => sketch.entities.get(*curve).and_then(|e| e.kind.points().first().copied()),
    }
}

/// THE ROWS OF THE BADGES of the constraints of `sketch`, in the order it lists them: one per line a constraint the
/// person laid ties, its glyph by its kind, standing where the last solve left its points, in conflict where
/// `standings` says so. A badge whose point is gone is not laid.
#[must_use]
pub fn badge_rows(sketch: &SketchRec, standings: &Standings) -> Vec<BadgeRow> {
    let point = |id: Id<SketchPointRec>| sketch.point_at(id);
    let mut rows = Vec::new();
    // the points curves stand on, and the centre a rectangle holds: points of the drawing, never the sharp of a cut
    // corner. Reported behaviour: the centre of a rectangle drawn from its centre tied on a line showed no badge.
    let centres = sketch.figures.iter().filter_map(|figure| match &figure.shape {
        qymcad_doc::FigureShape::Rectangle(frame) => Some(frame.centre),
        qymcad_doc::FigureShape::Polygon(_) | qymcad_doc::FigureShape::Slot => None,
    });
    // listed for the first constraint that asks: an imported drawing may hold none on thousands of curves
    let drawn: LazyCell<BTreeSet<Id<SketchPointRec>>, _> =
        LazyCell::new(|| sketch.entities.iter().flat_map(|e| e.kind.points()).chain(centres).collect());
    let shown =
        |c: &&ConstraintRec| is_listed(sketch, c) && !holds_a_corner(sketch, &|point| drawn.contains(&point), &c.kind);
    for constraint in sketch.constraints.iter().filter(shown) {
        for Shows { glyph, at } in badges_of(sketch, &constraint.kind) {
            let anchor = match at {
                At::Beside(p) => point(p).map(BadgeAnchor::Beside),
                At::Over(ends) => {
                    point(ends.from).zip(point(ends.to)).map(|(from, to)| BadgeAnchor::Over(Segment2 { from, to }))
                }
            };
            if let Some(anchor) = anchor {
                rows.push(BadgeRow {
                    constraint: constraint.id,
                    glyph,
                    anchor,
                    standing: standings.standing(constraint.id),
                });
            }
        }
    }
    rows
}

/// WHETHER A CONSTRAINT IS ONE A CUT CORNER HOLDS ITSELF BY, drawn as no badge: the sharp of the corner - a point no
/// curve stands on any more - held on a side past the side's end, or on the round side it was cut from; the arc of a
/// rounding touching a side it ends on. Reported behaviour: two "=" and a point-on-line badge stood out in the air
/// beside the cut of a chamfer, and a fillet carried a tangency badge on each line.
fn holds_a_corner(sketch: &SketchRec, drawn: &dyn Fn(Id<SketchPointRec>) -> bool, kind: &ConstraintKind) -> bool {
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    match kind {
        ConstraintKind::PointOnLine { point, line } => {
            let past = at(*point).zip(at(line.start)).zip(at(line.end)).is_some_and(|((p, a), b)| {
                let along = Segment2 { from: a, to: b };
                past_the_ends(p, along)
            });
            !drawn(*point) && past
        }
        ConstraintKind::PointOnCircle { point, .. } | ConstraintKind::PointOnCurve { point, .. } => !drawn(*point),
        ConstraintKind::Tangent { line, centre, .. } => sketch.entities.iter().any(|e| match &e.kind {
            EntityKind::Arc(arc) => {
                arc.centre == *centre && [arc.start, arc.end].iter().any(|end| *end == line.start || *end == line.end)
            }
            EntityKind::Line(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => false,
        }),
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => false,
    }
}

/// Whether `p` stands on the line through `side` beyond its ends, by more than a millionth of its length: where the
/// sharp of a corner stands from a side cut back from it, and where a point a person put on a line does not.
fn past_the_ends(p: Point2, side: Segment2) -> bool {
    let run = side.to - side.from;
    let length = run.length();
    if length <= tol::SAME_POINT.mm {
        return false;
    }
    let along = ((p.x - side.from.x) * run.x + (p.y - side.from.y) * run.y) / (length * length);
    let slack = PAST_THE_END;
    !(-slack..=1.0 + slack).contains(&along)
}

/// How far past an end of a side, as a share of its length, a point stands before it is past the end: a millionth, the
/// noise of a solve of points standing on the end.
const PAST_THE_END: f64 = 1e-6;

/// What the "show constraints" switch of the Sketch's path bar says: every badge, or only the conflicts. A program
/// whose path bar does not hold the switch shows every badge, as the switch stands before the person sets it.
#[must_use]
pub fn shown_constraints(switches: &PathSwitches) -> ShowConstraints {
    let lit = crate::common::path_switch(SHOW_CONSTRAINTS).ok().and_then(|switch| switches.lit(&switch));
    match lit {
        Some(Lit::Off) => ShowConstraints::ConflictsOnly,
        Some(Lit::On) | None => ShowConstraints::All,
    }
}

/// What the person does with the constraints right now: those selected and what the pointer is over.
#[derive(Clone, Copy)]
pub struct Marked<'a> {
    /// The selection.
    pub picked: &'a [Picked],
    /// What the pointer is over, as the last frame found it.
    pub hover: &'a Hover,
    /// The record the row of a list under the pointer stands for: its constraint lit as under the pointer.
    pub listed: Option<AnyId>,
}

impl Marked<'_> {
    /// Whether the row of `constraint` in the list of the panel is under the pointer.
    pub(crate) fn listed(&self, constraint: Id<ConstraintRec>) -> bool {
        self.listed == Some(AnyId::Constraint(constraint))
    }
}

/// What the badges of the open sketch are laid from.
#[derive(Clone, Copy)]
pub struct BadgesAsk<'a> {
    /// The sketch open, its points where the last solve left them.
    pub sketch: &'a SketchRec,
    /// What the solve judged of its constraints.
    pub standings: &'a Standings,
    /// The rows of its badges, found with the standings ([`badge_rows`]).
    pub rows: &'a [BadgeRow],
    /// The switches of the path bar: the "show constraints" switch is read from them here, once.
    pub switches: &'a PathSwitches,
    /// What the person does with them.
    pub marked: Marked<'a>,
}

/// THE BADGES OF THE CONSTRAINTS of the open sketch, laid on its sheet: the value the pick hits ([`HitLayout`]) and the
/// painters draw ([`DrawLayout`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SketchBadges {
    layout: BadgeLayout,
    tones: Vec<BadgeTone>,
    /// The points and lines of the constraint whose row of the list is under the pointer, lit.
    lit: ListedLit,
}

/// The points and lines of a constraint lit, on the sheet of its sketch.
#[derive(Clone, Debug, Default, PartialEq)]
struct ListedLit {
    /// The sketch.
    sketch: Option<Id<SketchRec>>,
    /// Where the points it ties stand.
    points: Vec<Point2>,
    /// The lines whose both ends it ties.
    lines: Vec<Segment2>,
}

impl ListedLit {
    /// A ring about every point and every line drawn over, in the colour of what is active.
    fn overlays(&self) -> Vec<Overlay> {
        let Some(sketch) = self.sketch else { return Vec::new() };
        let ring = Arc::new(GlyphShape {
            pieces: vec![GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: LIT_RING, width: LIT_RING_WIDTH }],
        });
        let rings = self.points.iter().map(|at| Overlay::Glyph {
            at: Anchor::Sketch { sketch, at: *at, shift: ScreenVec::ZERO },
            glyph: Arc::clone(&ring),
            role: OverlayRole::Active,
        });
        let on_sheet = |p: Point2| Point3 { x: p.x, y: p.y, z: 0.0 };
        let lines = self.lines.iter().map(|line| Overlay::Lines {
            space: Space::Sketch(sketch),
            points: Arc::from([on_sheet(line.from), on_sheet(line.to)]),
            role: OverlayRole::Active,
            stroke: Stroke { width: LIT_LINE_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop },
        });
        rings.chain(lines).collect()
    }
}

impl SketchBadges {
    /// The badges of `ask.sketch` laid on `sheet` by the pick's one layout ([`ConstraintBadges::lay`]), the switch read
    /// once, each coloured by what the person does with its constraint, then by its standing.
    #[must_use]
    pub fn lay(ask: &BadgesAsk<'_>, sheet: &Sheet) -> SketchBadges {
        let show = shown_constraints(ask.switches);
        let near = near_marked(ask.sketch, &ask.marked);
        let layout = ConstraintBadges { layout: CONSTRAINT_BADGES, rows: ask.rows, show, near: &near }.lay(sheet);
        let tones = layout.badges().iter().map(|placed| tone_of(ask, placed.constraint)).collect();
        let lit = listed_lit(ask);
        SketchBadges { layout, tones, lit }
    }

    /// The badges as the pick placed them.
    #[must_use]
    pub fn layout(&self) -> &BadgeLayout {
        &self.layout
    }

    /// How each badge placed looks, in the order of [`BadgeLayout::badges`].
    #[must_use]
    pub fn looks(&self) -> Vec<BadgeLook> {
        self.layout
            .badges()
            .iter()
            .zip(&self.tones)
            .map(|(placed, tone)| BadgeLook { glyph: placed.glyph, tone: *tone, size: BadgeSize::Constraint })
            .collect()
    }
}

/// The radius of the ring about a point of a constraint whose row is under the pointer, logical points.
const LIT_RING: f64 = 6.0;
/// The width of that ring, logical points.
const LIT_RING_WIDTH: f64 = 1.8;
/// The width of a line of that constraint, logical points.
const LIT_LINE_WIDTH: f64 = 2.0;

/// THE POINTS AND LINES OF THE CONSTRAINT WHOSE ROW OF THE LIST IS UNDER THE POINTER, lit as the released sketch lit
/// them (`draw_sketch_constraints` with `hover.constraint`): a ring about every point it ties, and every line whose
/// both ends it ties drawn over; nothing with no row under the pointer.
fn listed_lit(ask: &BadgesAsk<'_>) -> ListedLit {
    let sketch = ask.sketch;
    let Some(constraint) = sketch.constraints.iter().find(|c| ask.marked.listed(c.id)) else {
        return ListedLit::default();
    };
    let mut tied = BTreeSet::new();
    constraint.kind.each_point(&mut |point| {
        tied.insert(point);
    });
    let at = |point| sketch.point_at(point);
    let points = tied.iter().filter_map(|point| at(*point)).collect();
    let lines = sketch
        .entities
        .iter()
        .filter_map(|entity| match entity.kind {
            EntityKind::Line(line) if tied.contains(&line.start) && tied.contains(&line.end) => {
                Some(Segment2 { from: at(line.start)?, to: at(line.end)? })
            }
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        })
        .collect();
    ListedLit { sketch: Some(sketch.id), points, lines }
}

/// THE CONSTRAINTS OF THE GEOMETRY THE PERSON WORKS ON in `sketch`: those that tie a point of a curve or a point
/// selected or under the pointer (`marked`). With a switch on "only conflicts" their badges and their dimensions stand
/// still, as the settings of the badges and of the dimensions say.
pub(crate) fn near_marked(sketch: &SketchRec, marked: &Marked<'_>) -> BTreeSet<Id<ConstraintRec>> {
    let mut points = BTreeSet::new();
    let of_entity = |entity: Id<qymcad_doc::EntityRec>| {
        sketch.entities.get(entity).map(|record| record.kind.points()).unwrap_or_default()
    };
    for picked in marked.picked {
        match picked.item {
            ItemRef::Record(AnyId::Entity(entity)) => points.extend(of_entity(entity)),
            ItemRef::Record(AnyId::SketchPoint(point)) => {
                let _new = points.insert(point);
            }
            ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => {}
        }
    }
    if let Some(Hit::Sketch { sketch: under, hit }) = marked.hover.hit
        && under == sketch.id
    {
        match hit {
            SketchHit::Point(point) => {
                let _new = points.insert(point);
            }
            SketchHit::Curve { curve, .. } | SketchHit::Quadrant { curve, .. } => points.extend(of_entity(curve)),
            SketchHit::Midpoint { line, .. } => points.extend(of_entity(line)),
            SketchHit::Crossing { .. }
            | SketchHit::GridNode { .. }
            | SketchHit::Text(_)
            | SketchHit::Note(_)
            | SketchHit::Dimension(_)
            | SketchHit::Badge(_)
            | SketchHit::SizeCaption(_)
            | SketchHit::Handle { .. }
            | SketchHit::Axis(_) => {}
        }
    }
    sketch
        .constraints
        .iter()
        .filter(|constraint| {
            let mut ties = false;
            constraint.kind.each_point(&mut |point| ties |= points.contains(&point));
            ties
        })
        .map(|constraint| constraint.id)
        .collect()
}

/// The tone of the badge of `constraint`: selected, else under the pointer, else by its standing.
fn tone_of(ask: &BadgesAsk<'_>, constraint: Id<ConstraintRec>) -> BadgeTone {
    let item = ItemRef::Record(AnyId::Constraint(constraint));
    let under = matches!(
        ask.marked.hover.hit,
        Some(Hit::Sketch { sketch, hit: SketchHit::Badge(id) }) if sketch == ask.sketch.id && id == constraint
    ) || ask.marked.listed(constraint);
    if ask.marked.picked.iter().any(|p| p.item == item && p.sub.is_none()) {
        BadgeTone::Picked
    } else if under {
        BadgeTone::UnderPointer
    } else {
        ask.standings.tone(constraint)
    }
}

impl HitLayout for SketchBadges {
    fn id(&self) -> LayoutId {
        self.layout.id()
    }

    fn elements(&self) -> &[LayoutElement] {
        self.layout.elements()
    }
}

impl DrawLayout for SketchBadges {
    /// Every badge the layout shows, at the middle of its square, by the badge door; a badge the switch hides is not
    /// drawn, as it is not hit.
    fn marks(&self) -> Vec<Overlay> {
        let mut marks = self.lit.overlays();
        for (placed, look) in self.layout.badges().iter().zip(self.looks()) {
            if placed.shown == Showing::Shown {
                marks.extend(badge(Anchor::Screen(placed.centre), look).items);
            }
        }
        marks
    }
}
