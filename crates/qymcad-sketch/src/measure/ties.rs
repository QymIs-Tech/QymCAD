//! What the picks of the constraint tool tie, for each of the twelve constraints: which picks can take a constraint,
//! the constraints they make (every line picked made level, not the first alone; every further line made parallel to
//! the first), and what is done with them in the same step. The one job owned here: the constraints of one Apply and
//! the steps that go with them.
//!
//! Before the constraints: the radius of the second of two circles made equal, where each has its own driving size,
//! becomes a reference that follows the first, so the two sizes do not argue. With them: a curve made tangent to
//! another it falls short of has the end nearer the touching held on the other, so it lengthens to touch it (the one
//! rule of the operations, [`qymcad_ops::tangency`], for every pair kind); a constraint the sketch holds already is
//! left out while another is laid. After them: a line made level or upright is
//! turned to it first, about its middle (about an end that is held), keeping its length, and an ellipse whole about
//! its centre, so the solve does not squash a steep line onto the axis.

use std::f64::consts::{FRAC_PI_2, PI};

use qymcad_doc::{ConstraintKind, CurveRef, DimMode, EllipseFrame, Id, LinePoints, SketchPointRec};
use qymcad_math::{Point2, tol};
use qymcad_ops::{DragPoints, SetDimMode, SketchOp, TouchPair};

use super::shared::{Held, Round, RoundShape, Sheet, Straight, StraightOf};
use crate::names::ConstraintChoice;

/// What a pick is to the question whether a constraint can take it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Point,
    Straight,
    Round,
    Oval,
    Other,
    Middle,
}

fn class(held: Held) -> Class {
    match held {
        Held::Point(_) | Held::Spot(_) => Class::Point,
        Held::Straight(_) => Class::Straight,
        Held::Round(_) => Class::Round,
        Held::Oval(_) => Class::Oval,
        Held::Spline(_) => Class::Other,
        Held::Middle(_) => Class::Middle,
    }
}

/// Whether what is picked could take the constraint, given more picks: every pick of a kind the constraint ties. A
/// level or an upright takes a straight, an ellipse or points; a parallel or a square straights and the axis of an
/// ellipse; an equal straights, or circles and arcs, of one class; a concentric circles, arcs and ellipses, and one
/// point at most for a centre; a tangency curves but never two straights; a fix points and any curve; a symmetry two
/// points, two straights or two round curves and its axis line; a coincidence anything, and a middle of a line only
/// with it; a midpoint one point and a line or an arc, a whole circle having no middle; a coincidence one curve at
/// most, a middle with no point picked being a point of its own that lands on another curve or meets another middle. A
/// pick that never can is answered at once: waiting for more picks said nothing and left the person guessing.
pub(super) fn could_take(choice: ConstraintChoice, picks: &[Held]) -> bool {
    let classes = Classes::of(picks);
    let asks = asks(choice);
    classes.all(asks.classes) && classes.also(asks.also)
}

/// What a constraint asks of the picks beyond the classes it takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Also {
    /// Nothing more.
    Nothing,
    /// One curve at most, or the middles read as points.
    OneCurveOrMiddles,
    /// Every pick of one class.
    OneClass,
    /// One point at most.
    OnePointAtMost,
    /// One straight (or middle) at most.
    OneStraightAtMost,
    /// One point at most and one curve at most, and no whole circle.
    MidpointPair,
}

/// The classes a constraint takes and what it asks beyond them.
#[derive(Clone, Copy)]
struct Asks {
    classes: &'static [Class],
    also: Also,
}

/// Every class of pick.
const ANY: &[Class] = &[Class::Point, Class::Straight, Class::Round, Class::Oval, Class::Other, Class::Middle];

/// What `choice` asks of the picks.
fn asks(choice: ConstraintChoice) -> Asks {
    match choice {
        // a point meets a point or lands on a curve: two curves have no point to meet by, unless one is a middle, read
        // as a point of its own
        ConstraintChoice::Coincident => Asks { classes: ANY, also: Also::OneCurveOrMiddles },
        // a line picked at its middle is its middle with a point picked, else its line ([`super::middles`])
        ConstraintChoice::Horizontal | ConstraintChoice::Vertical => {
            Asks { classes: &[Class::Point, Class::Straight, Class::Oval, Class::Middle], also: Also::Nothing }
        }
        ConstraintChoice::Parallel | ConstraintChoice::Perpendicular => {
            Asks { classes: &[Class::Straight, Class::Oval], also: Also::Nothing }
        }
        ConstraintChoice::Equal => Asks { classes: &[Class::Straight, Class::Round], also: Also::OneClass },
        ConstraintChoice::Fix => Asks { classes: ANY, also: Also::Nothing },
        ConstraintChoice::Collinear => Asks { classes: &[Class::Straight], also: Also::Nothing },
        ConstraintChoice::Concentric => {
            Asks { classes: &[Class::Point, Class::Round, Class::Oval], also: Also::OnePointAtMost }
        }
        // a line picked at its middle is the line, carried onto the other by its middle ([`super::middles`])
        ConstraintChoice::Tangent => Asks {
            classes: &[Class::Straight, Class::Round, Class::Oval, Class::Other, Class::Middle],
            also: Also::OneStraightAtMost,
        },
        ConstraintChoice::Symmetric => {
            Asks { classes: &[Class::Point, Class::Straight, Class::Round], also: Also::Nothing }
        }
        ConstraintChoice::Midpoint => {
            Asks { classes: &[Class::Point, Class::Straight, Class::Round], also: Also::MidpointPair }
        }
    }
}

/// The picks and the class of each.
struct Classes<'a> {
    picks: &'a [Held],
    classes: Vec<Class>,
}

impl Classes<'_> {
    fn of(picks: &[Held]) -> Classes<'_> {
        Classes { picks, classes: picks.iter().map(|held| class(*held)).collect() }
    }

    /// Whether every pick is of a class of `ok`.
    fn all(&self, ok: &[Class]) -> bool {
        self.classes.iter().all(|c| ok.contains(c))
    }

    /// Whether one point at most is picked.
    fn one_point_at_most(&self) -> bool {
        self.classes.iter().filter(|c| **c == Class::Point).count() < 2
    }

    /// Whether one curve at most is picked.
    fn one_curve_at_most(&self) -> bool {
        self.classes.iter().filter(|c| **c != Class::Point).count() < 2
    }

    /// Whether no whole circle is picked: a whole circle has no middle.
    fn no_whole_circle(&self) -> bool {
        !self.picks.iter().any(|held| matches!(held, Held::Round(Round { shape: RoundShape::Circle, .. })))
    }

    /// Whether the middles picked read as points of their own: no point picked, one curve at most besides them, and
    /// no middle onto its own line, which its midpoint holds there already (refused at the click, not at Apply).
    fn middles_as_points(&self) -> bool {
        let line_held =
            |of: &LinePoints| self.picks.iter().any(|other| matches!(other, Held::Straight(s) if s.line == *of));
        let on_its_own_line = self.picks.iter().any(|held| matches!(held, Held::Middle(of) if line_held(of)));
        !self.classes.contains(&Class::Point)
            && !on_its_own_line
            && self.classes.iter().filter(|c| !matches!(c, Class::Point | Class::Middle)).count() < 2
    }

    /// Whether the picks give what a constraint asks beyond its classes.
    fn also(&self, also: Also) -> bool {
        match also {
            Also::Nothing => true,
            Also::OneCurveOrMiddles => self.one_curve_at_most() || self.middles_as_points(),
            Also::OneClass => self.classes.windows(2).all(|w| w.first() == w.last()),
            Also::OnePointAtMost => self.one_point_at_most(),
            Also::OneStraightAtMost => {
                self.classes.iter().filter(|c| matches!(c, Class::Straight | Class::Middle)).count() < 2
            }
            Also::MidpointPair => self.one_point_at_most() && self.one_curve_at_most() && self.no_whole_circle(),
        }
    }
}

/// The constraints of one Apply and the steps that go with them.
pub(super) struct Ties {
    /// What is changed before the constraints are laid: sizes made references.
    pub(super) before: Vec<SketchOp>,
    /// The constraints, in the order picked.
    pub(super) constraints: Vec<ConstraintKind>,
    /// What is changed after them, before the solve: points turned level.
    pub(super) after: Vec<SketchOp>,
}

/// The constraints the picks make for `choice` and the steps that go with them; `None` while it still waits for
/// picks.
pub(super) fn ties(sheet: Sheet<'_>, choice: ConstraintChoice, picks: &[Held]) -> Option<Ties> {
    let mut constraints = constraints(sheet, choice, picks)?;
    // what the sketch holds already is not laid again while something else is; all of it held, the request goes as
    // it is and its refusal says that the sketch holds it
    if constraints.iter().any(|kind| !sheet.holds_kind(kind)) {
        constraints.retain(|kind| !sheet.holds_kind(kind));
    }
    let before = constraints.iter().filter_map(|kind| size_made_reference(sheet, kind)).collect();
    let after = constraints.iter().flat_map(|kind| turned_level(sheet, kind, picks)).collect();
    Some(Ties { before, constraints, after })
}

/// A point tied onto a curve: onto the straight of a line or an axis, the circle of a round curve, an ellipse, any
/// curve; onto the middle of a line picked at its middle.
pub(super) fn point_on(point: Id<SketchPointRec>, on: Held) -> Option<ConstraintKind> {
    match on {
        Held::Straight(line) => Some(ConstraintKind::PointOnLine { point, line: line.line }),
        Held::Round(round) => Some(ConstraintKind::PointOnCircle { point, centre: round.centre }),
        Held::Oval(oval) => Some(ConstraintKind::PointOnEllipse { point, ellipse: oval.frame }),
        Held::Spline(curve) => Some(ConstraintKind::PointOnCurve { point, curve: CurveRef::Spline { curve } }),
        Held::Middle(of) => Some(ConstraintKind::Midpoint { point, of }),
        Held::Point(_) | Held::Spot(_) => None,
    }
}

/// The straight a level, an upright, a parallel or a square takes: a line or an axis, or the major axis of an ellipse.
fn straight_like(held: Held) -> Option<LinePoints> {
    match held {
        Held::Straight(straight) => Some(straight.line),
        Held::Oval(oval) => Some(LinePoints { start: oval.frame.centre, end: oval.frame.major }),
        Held::Point(_) | Held::Round(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// Every pick read by `read`, when every one reads.
fn each<T>(picks: &[Held], read: impl Fn(Held) -> Option<T>) -> Option<Vec<T>> {
    picks.iter().map(|held| read(*held)).collect()
}

/// The point a pick is.
fn point_of(held: Held) -> Option<Id<SketchPointRec>> {
    match held {
        Held::Point(point) => Some(point),
        Held::Straight(_) | Held::Round(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The line of a straight picked.
fn line_of(held: Held) -> Option<LinePoints> {
    match held {
        Held::Straight(straight) => Some(straight.line),
        Held::Point(_) | Held::Round(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The round curve picked.
fn round_of(held: Held) -> Option<Round> {
    match held {
        Held::Round(round) => Some(round),
        Held::Point(_) | Held::Straight(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The straights a level or upright goes on: every line drawn that is picked; with none, the axis of every ellipse
/// picked; with none, every point after the first lined up with the first. Reported behaviour: with three lines
/// selected, an upright turned one of them.
fn levels(picks: &[Held]) -> Option<Vec<LinePoints>> {
    let drawn: Vec<LinePoints> = picks
        .iter()
        .filter_map(|held| match held {
            Held::Straight(Straight { line, of: StraightOf::Drawn }) => Some(*line),
            Held::Straight(_)
            | Held::Point(_)
            | Held::Round(_)
            | Held::Oval(_)
            | Held::Spline(_)
            | Held::Middle(_)
            | Held::Spot(_) => None,
        })
        .collect();
    if !drawn.is_empty() {
        return Some(drawn);
    }
    let axes: Vec<LinePoints> = picks
        .iter()
        .filter_map(|held| match held {
            Held::Oval(_) => straight_like(*held),
            Held::Straight(_) | Held::Point(_) | Held::Round(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => {
                None
            }
        })
        .collect();
    if !axes.is_empty() {
        return Some(axes);
    }
    let points = each(picks, point_of)?;
    let (first, rest) = points.split_first()?;
    let lined: Vec<LinePoints> = rest.iter().map(|point| LinePoints { start: *first, end: *point }).collect();
    (!lined.is_empty()).then_some(lined)
}

/// Every further pick tied to the first by `tie`: two picks at least.
fn to_first<T: Copy>(of: &[T], tie: impl Fn(T, T) -> ConstraintKind) -> Option<Vec<ConstraintKind>> {
    let (first, rest) = of.split_first()?;
    let tied: Vec<ConstraintKind> = rest.iter().map(|other| tie(*first, *other)).collect();
    (!tied.is_empty()).then_some(tied)
}

/// The tangency two curves take, by the one rule of two curves touching ([`qymcad_ops::tangency`]): the touching
/// their kinds take, and the end of a curve that falls short of the touching held on the other, so it lengthens to
/// touch.
fn tangency(sheet: Sheet<'_>, pair: &TouchPair) -> Option<Vec<ConstraintKind>> {
    let found = qymcad_ops::tangency(sheet.rec(), pair)?;
    Some(std::iter::once(found.touching).chain(found.held).collect())
}

/// The constraints the picks make for `choice`; `None` while it still waits for picks.
fn constraints(sheet: Sheet<'_>, choice: ConstraintChoice, picks: &[Held]) -> Option<Vec<ConstraintKind>> {
    let one = |kind: Option<ConstraintKind>| kind.map(|kind| vec![kind]);
    // a constraint of a pair takes the first two picks, a symmetry the first three, as the released tool took them:
    // matched only by their exact count, three points selected before a coincidence waited for ever, saying nothing
    let picks = match choice {
        ConstraintChoice::Coincident
        | ConstraintChoice::Perpendicular
        | ConstraintChoice::Concentric
        | ConstraintChoice::Tangent
        | ConstraintChoice::Midpoint => picks.get(..2).unwrap_or(picks),
        ConstraintChoice::Symmetric => picks.get(..3).unwrap_or(picks),
        ConstraintChoice::Horizontal
        | ConstraintChoice::Vertical
        | ConstraintChoice::Parallel
        | ConstraintChoice::Collinear
        | ConstraintChoice::Equal
        | ConstraintChoice::Fix => picks,
    };
    match choice {
        ConstraintChoice::Coincident => one(match picks {
            [Held::Point(first), Held::Point(second)] => {
                Some(ConstraintKind::Coincident { first: *first, second: *second })
            }
            [Held::Point(point), on] | [on, Held::Point(point)] => point_on(*point, *on),
            _ => None,
        }),
        ConstraintChoice::Horizontal => Some(
            levels(picks)?
                .into_iter()
                .map(|line| ConstraintKind::Horizontal { first: line.start, second: line.end })
                .collect(),
        ),
        ConstraintChoice::Vertical => Some(
            levels(picks)?
                .into_iter()
                .map(|line| ConstraintKind::Vertical { first: line.start, second: line.end })
                .collect(),
        ),
        ConstraintChoice::Parallel => {
            to_first(&each(picks, straight_like)?, |first, second| ConstraintKind::Parallel { first, second })
        }
        ConstraintChoice::Perpendicular => match picks {
            [one_pick, two_pick] => one(Some(ConstraintKind::Perpendicular {
                first: straight_like(*one_pick)?,
                second: straight_like(*two_pick)?,
            })),
            _ => None,
        },
        ConstraintChoice::Collinear => {
            to_first(&each(picks, line_of)?, |first, second| ConstraintKind::Collinear { first, second })
        }
        ConstraintChoice::Equal => match each(picks, line_of) {
            Some(lines) => to_first(&lines, |first, second| ConstraintKind::Equal { first, second }),
            None => to_first(&each(picks, round_of)?, |first, second| ConstraintKind::EqualRadius {
                first_centre: first.centre,
                second_centre: second.centre,
            }),
        },
        ConstraintChoice::Concentric => {
            let [first, second] = picks else { return None };
            // a point picked is the centre itself, made one with the centre of the curve
            let centre = |held: Held| point_of(held).or_else(|| held.centre());
            one(Some(ConstraintKind::Concentric { first_centre: centre(*first)?, second_centre: centre(*second)? }))
        }
        ConstraintChoice::Tangent => {
            let [first, second] = picks else { return None };
            tangency(sheet, &TouchPair { first: first.curve()?, second: second.curve()? })
        }
        ConstraintChoice::Symmetric => symmetry(sheet, picks),
        ConstraintChoice::Midpoint => one(match picks {
            [Held::Point(point), Held::Straight(line)] | [Held::Straight(line), Held::Point(point)] => {
                Some(ConstraintKind::Midpoint { point: *point, of: line.line })
            }
            [Held::Point(point), Held::Round(Round { shape: RoundShape::Arc(arc), .. })]
            | [Held::Round(Round { shape: RoundShape::Arc(arc), .. }), Held::Point(point)] => {
                Some(ConstraintKind::MidpointOnArc { point: *point, of: *arc })
            }
            _ => None,
        }),
        ConstraintChoice::Fix => fixes(sheet, picks),
    }
}

/// THE SYMMETRY OF TWO THINGS ABOUT AN AXIS LINE, three picks: two points and the straight they stand about, picked in
/// any order; or two drawn straights, or two circles or arcs, and the axis picked last. Two straights are mirrored end
/// for end, each end of the first paired with the end of the second its mirror stands nearer; two round curves by
/// their centres, their radii made equal.
fn symmetry(sheet: Sheet<'_>, picks: &[Held]) -> Option<Vec<ConstraintKind>> {
    if picks.len() != 3 {
        return None;
    }
    let points: Vec<_> = picks.iter().filter_map(|held| point_of(*held)).collect();
    if let [first, second] = points.as_slice() {
        let axis = picks.iter().find_map(|held| line_of(*held))?;
        return Some(vec![ConstraintKind::Symmetric { first: *first, second: *second, axis }]);
    }
    let [one_pick, other_pick, axis_pick] = picks else { return None };
    let axis = line_of(*axis_pick)?;
    let about = |first, second| ConstraintKind::Symmetric { first, second, axis };
    if let Held::Straight(a) = one_pick
        && let Held::Straight(b) = other_pick
        && a.of == StraightOf::Drawn
        && b.of == StraightOf::Drawn
    {
        let crossed = mirror_nearer(sheet, axis, a.line.start, b.line).is_some_and(|nearer| nearer == b.line.end);
        let paired = if crossed { LinePoints { start: b.line.end, end: b.line.start } } else { b.line };
        return Some(vec![about(a.line.start, paired.start), about(a.line.end, paired.end)]);
    }
    if let Held::Round(a) = one_pick
        && let Held::Round(b) = other_pick
    {
        let equal = ConstraintKind::EqualRadius { first_centre: a.centre, second_centre: b.centre };
        return Some(vec![about(a.centre, b.centre), equal]);
    }
    None
}

/// The end of `line` the mirror of `point` about `axis` stands nearer; `None` where a place is not known.
fn mirror_nearer(
    sheet: Sheet<'_>,
    axis: LinePoints,
    point: Id<SketchPointRec>,
    line: LinePoints,
) -> Option<Id<SketchPointRec>> {
    let from = sheet.at(axis.start)?;
    let way = (sheet.at(axis.end)? - from).unit()?;
    let at = sheet.at(point)?;
    let along = from + way.get() * (at - from).dot(way.get());
    let mirror = along + (along - at);
    let to_start = mirror.distance(sheet.at(line.start)?);
    let to_end = mirror.distance(sheet.at(line.end)?);
    Some(if to_end < to_start { line.end } else { line.start })
}

/// THE FIX OF WHAT IS PICKED: a point pinned where it stands; a curve by the points it stands on - a line by its ends,
/// an arc by its centre and ends, an ellipse by its centre and the ends of its axes, a spline by its points - and a
/// whole circle by its centre and its radius held as it stands. Each point once; an axis of the sheet is no geometry
/// to fix.
fn fixes(sheet: Sheet<'_>, picks: &[Held]) -> Option<Vec<ConstraintKind>> {
    let mut points: Vec<Id<SketchPointRec>> = Vec::new();
    let mut radii: Vec<Id<SketchPointRec>> = Vec::new();
    for held in picks {
        let more: Vec<Id<SketchPointRec>> = match held {
            Held::Point(point) => vec![*point],
            Held::Straight(Straight { line, of: StraightOf::Drawn }) => vec![line.start, line.end],
            Held::Round(Round { centre, shape: RoundShape::Circle, .. }) => {
                radii.push(*centre);
                vec![*centre]
            }
            Held::Round(Round { shape: RoundShape::Arc(arc), .. }) => vec![arc.centre, arc.start, arc.end],
            Held::Oval(oval) => sheet.ellipse_points(oval.frame),
            Held::Spline(curve) => sheet.rec().entities.get(*curve).map(|e| e.kind.points()).unwrap_or_default(),
            Held::Straight(Straight { of: StraightOf::Axis, .. }) | Held::Middle(_) | Held::Spot(_) => return None,
        };
        for point in more {
            if !points.contains(&point) {
                points.push(point);
            }
        }
    }
    let fixed = points.into_iter().map(|point| ConstraintKind::Fixed { point });
    let held = radii.into_iter().map(|centre| ConstraintKind::FixedRadius { centre });
    let all: Vec<ConstraintKind> = fixed.chain(held).collect();
    (!all.is_empty()).then_some(all)
}

/// The size made a reference before two circles are made equal: the second's, where both have a driving size of
/// their own. Reported behaviour: the circle tool gives each circle its dimension, and equal on two of them left the
/// sketch over-defined.
fn size_made_reference(sheet: Sheet<'_>, kind: &ConstraintKind) -> Option<SketchOp> {
    let ConstraintKind::EqualRadius { first_centre, second_centre } = *kind else { return None };
    sheet.driving_size(first_centre)?;
    let constraint = sheet.driving_size(second_centre)?;
    Some(SketchOp::SetDriven(SetDimMode { sketch: sheet.rec().id, constraint, mode: DimMode::Driven }))
}

/// Which way a level or an upright lies.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    /// Along X.
    Horizontal,
    /// Along Y.
    Vertical,
}

/// The points of a line or an ellipse made level or upright, turned to it before the solve: a drawn line about its
/// middle (about an end that is held), keeping its length; an ellipse whole about its centre, the nearer way round.
/// Two points lined up and an axis are left as they stand.
fn turned_level(sheet: Sheet<'_>, kind: &ConstraintKind, picks: &[Held]) -> Vec<SketchOp> {
    let (line, level) = if let ConstraintKind::Horizontal { first, second } = *kind {
        (LinePoints { start: first, end: second }, Level::Horizontal)
    } else if let ConstraintKind::Vertical { first, second } = *kind {
        (LinePoints { start: first, end: second }, Level::Vertical)
    } else {
        return Vec::new();
    };
    for held in picks {
        match held {
            Held::Straight(Straight { line: drawn, of: StraightOf::Drawn }) if *drawn == line => {
                return line_turned(sheet, line, level);
            }
            Held::Oval(oval) if oval.frame.centre == line.start && oval.frame.major == line.end => {
                return oval_turned(sheet, oval.frame, level);
            }
            Held::Straight(_)
            | Held::Oval(_)
            | Held::Point(_)
            | Held::Round(_)
            | Held::Spline(_)
            | Held::Middle(_)
            | Held::Spot(_) => {}
        }
    }
    Vec::new()
}

/// The drag that puts `point` at `to`, when it moves at all.
fn moved(sheet: Sheet<'_>, point: Id<SketchPointRec>, to: Point2) -> Option<SketchOp> {
    let at = sheet.at(point)?;
    (at.distance(to) > tol::SAME_POINT.mm && !sheet.pinned(point))
        .then(|| SketchOp::DragPoints(DragPoints { sketch: sheet.rec().id, grip: vec![point], to }))
}

/// A line turned level or upright, keeping its length and the way it ran along the new axis.
fn line_turned(sheet: Sheet<'_>, line: LinePoints, level: Level) -> Vec<SketchOp> {
    let (Some(a), Some(b)) = (sheet.at(line.start), sheet.at(line.end)) else { return Vec::new() };
    let length = a.distance(b);
    if length <= tol::SAME_POINT.mm {
        return Vec::new();
    }
    let run = match level {
        Level::Horizontal => Point2 { x: if b.x < a.x { -length } else { length }, y: 0.0 },
        Level::Vertical => Point2 { x: 0.0, y: if b.y < a.y { -length } else { length } },
    };
    let (start, end) = if sheet.pinned(line.start) {
        (a, Point2 { x: a.x + run.x, y: a.y + run.y })
    } else if sheet.pinned(line.end) {
        (Point2 { x: b.x - run.x, y: b.y - run.y }, b)
    } else {
        let mid = a.lerp(b, 0.5);
        (
            Point2 { x: mid.x - run.x / 2.0, y: mid.y - run.y / 2.0 },
            Point2 { x: mid.x + run.x / 2.0, y: mid.y + run.y / 2.0 },
        )
    };
    moved(sheet, line.start, start).into_iter().chain(moved(sheet, line.end, end)).collect()
}

/// An ellipse turned whole about its centre until its major axis lies level or upright, the nearer way round: its
/// axis turned alone would bend it out of its shape.
fn oval_turned(sheet: Sheet<'_>, frame: EllipseFrame, level: Level) -> Vec<SketchOp> {
    let (Some(c), Some(major)) = (sheet.at(frame.centre), sheet.at(frame.major)) else { return Vec::new() };
    let now = (major - c).heading().to_radians();
    let wanted = match level {
        Level::Horizontal => (now / PI).round() * PI,
        Level::Vertical => ((now - FRAC_PI_2) / PI).round() * PI + FRAC_PI_2,
    };
    let (sin, cos) = (wanted - now).sin_cos();
    sheet
        .ellipse_points(frame)
        .into_iter()
        .filter(|point| *point != frame.centre)
        .filter_map(|point| {
            let at = sheet.at(point)?;
            let d = Point2 { x: at.x - c.x, y: at.y - c.y };
            moved(sheet, point, Point2 { x: c.x + d.x * cos - d.y * sin, y: c.y + d.x * sin + d.y * cos })
        })
        .collect()
}

#[cfg(test)]
mod tests;
