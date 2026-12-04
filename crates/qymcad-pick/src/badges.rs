//! The badges of the constraints of a sketch as they stand on the screen. The one job owned here: place every badge
//! once, as the [`BadgeLayout`] the drawing paints and the pick hits, the "show constraints" switch read in the same
//! place for both.
//!
//! Reported behaviour: with the switch off, the badges were drawn from the list the switch filtered and hit from the
//! one it did not, so an invisible badge took the click and lit. Here a badge the switch hides is an element that is
//! not shown, and an element not shown is never hit. A conflict is shown whatever the switch says: an error is not
//! put out of sight by a tick box.

use std::collections::BTreeSet;

use qymcad_curve2::Segment2;
use qymcad_curve2::weld::Grid;
use qymcad_doc::{ConstraintRec, Id};
use qymcad_math::{Length, Point2};
use qymcad_value::{CellSide, grid_cell};
use qymcad_view::{ScreenPoint, ScreenRect, ScreenVec, Sheet, SheetTurn};

use crate::{ElementId, ElementRole, HitLayout, HitShape, LayoutElement, LayoutId, Reach, Showing};

/// How far a badge beside a point stands off it, right and down, in logical points: clear of the dot of the point.
const BESIDE: ScreenVec = ScreenVec { x: 8.0, y: 8.0 };

/// How far above its place a badge is lifted, in logical points, so it stands over the line it names, not on it.
const LIFT: f64 = 15.0;

/// The least distance between the middles of two badges, in logical points: closer, the second is moved on.
const BADGE_GAP: f64 = 16.0;

/// The step a badge is moved on by when its place is taken, in logical points: a snake, two steps to the right, then
/// a row higher, so the badges of one place stay a compact block by the geometry rather than a row running away.
const BADGE_STEP: f64 = 17.0;

/// How many places a badge tries before it stands where it is, overlapped: three rows of three.
const BADGE_TRIES: u32 = 9;

/// The side of the square a badge is drawn in, in logical points; it is taken anywhere on it and within the reach of a
/// label around it.
const BADGE_SIDE: f64 = 16.0;

/// The size of the cells two badges of one glyph count as standing at the same place in, in logical points: a regular
/// hexagon is held by five equalities sharing one side, and five badges at one place said nothing four did not.
const SAME_PLACE: f64 = 4.0;

/// What a badge shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BadgeGlyph {
    /// Level.
    Horizontal,
    /// Upright.
    Vertical,
    /// Two points are one.
    Coincident,
    /// Parallel.
    Parallel,
    /// Square.
    Perpendicular,
    /// Equal in length or radius.
    Equal,
    /// On one straight line.
    Collinear,
    /// Touching.
    Tangent,
    /// Symmetric about a line.
    Symmetric,
    /// Pinned.
    Fixed,
    /// A point on a line.
    PointOnLine,
    /// A point in the middle of a line.
    Midpoint,
    /// A point on a circle or a curve.
    PointOnCurve,
    /// Two centres are one.
    Concentric,
}

impl BadgeGlyph {
    /// THE GLYPH AS A VIEW TURNED BY `turn` SHOWS IT: a level tie on a view turned a quarter lies up the screen and
    /// shows the upright bar, an upright one the level bar; every other glyph is the same either way. THE door of the
    /// glyph a badge draws, for the constraints laid and the ties a drawing would lay alike.
    #[must_use]
    pub fn as_seen(self, turn: SheetTurn) -> BadgeGlyph {
        match self {
            BadgeGlyph::Horizontal if turn.upright() => BadgeGlyph::Vertical,
            BadgeGlyph::Vertical if turn.upright() => BadgeGlyph::Horizontal,
            BadgeGlyph::Horizontal
            | BadgeGlyph::Vertical
            | BadgeGlyph::Coincident
            | BadgeGlyph::Parallel
            | BadgeGlyph::Perpendicular
            | BadgeGlyph::Equal
            | BadgeGlyph::Collinear
            | BadgeGlyph::Tangent
            | BadgeGlyph::Symmetric
            | BadgeGlyph::Fixed
            | BadgeGlyph::PointOnLine
            | BadgeGlyph::Midpoint
            | BadgeGlyph::PointOnCurve
            | BadgeGlyph::Concentric => self,
        }
    }
}

/// Where a badge stands, before it is spread among the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadgeAnchor {
    /// Beside a point, in sketch units.
    Beside(Point2),
    /// Over the middle of a line between two points, in sketch units.
    Over(Segment2),
}

/// Whether a constraint is in conflict with the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeStanding {
    /// It holds with the others.
    Plain,
    /// It contradicts them: its badge is shown whatever the switch says.
    Conflict,
}

/// What the "show constraints" switch of the view says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowConstraints {
    /// Every badge is shown.
    All,
    /// Only the badges of conflicts are shown.
    ConflictsOnly,
}

/// One badge to lay out: a constraint shows one per line it ties (a parallel two, a level one). The rows, the glyph
/// and the anchor of each, are built by the sketch workbench from the constraints of the sketch as the solve leaves
/// its points; the pick only places them on the screen and hits them, and builds no row of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeRow {
    /// The constraint.
    pub constraint: Id<ConstraintRec>,
    /// What the badge shows.
    pub glyph: BadgeGlyph,
    /// Where it stands.
    pub anchor: BadgeAnchor,
    /// Whether the constraint is in conflict.
    pub standing: BadgeStanding,
}

/// The badges of a sketch to lay out.
#[derive(Clone, Copy, Debug)]
pub struct ConstraintBadges<'a> {
    /// The layout they become.
    pub layout: LayoutId,
    /// The badges, in the order the sketch lists its constraints.
    pub rows: &'a [BadgeRow],
    /// What the switch says.
    pub show: ShowConstraints,
    /// The constraints that tie the geometry under the pointer or selected: shown even while only the conflicts are,
    /// so the person sees what holds the line or point they work on.
    pub near: &'a BTreeSet<Id<ConstraintRec>>,
}

/// One badge on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedBadge {
    /// The constraint.
    pub constraint: Id<ConstraintRec>,
    /// What it shows.
    pub glyph: BadgeGlyph,
    /// The middle of its square.
    pub centre: ScreenPoint,
    /// Whether it is drawn.
    pub shown: Showing,
}

/// The badges laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct BadgeLayout {
    id: LayoutId,
    badges: Vec<PlacedBadge>,
    elements: Vec<LayoutElement>,
}

impl BadgeLayout {
    /// Every badge placed, those the switch hides among them; the drawing paints the shown ones.
    #[must_use]
    pub fn badges(&self) -> &[PlacedBadge] {
        &self.badges
    }
}

impl HitLayout for BadgeLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

/// A glyph at a cell of the screen, for the badges drawn once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlaceKey {
    glyph: BadgeGlyph,
    column: i64,
    row: i64,
}

impl ConstraintBadges<'_> {
    /// The badges laid out on `sheet`: each lifted over its place and moved on, in a snake, while a badge laid before
    /// it stands within the gap; a badge of a glyph already standing at its place is drawn once. Every badge takes its
    /// place whether the switch shows it or not, so turning the switch moves no badge.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> BadgeLayout {
        let mut seen: BTreeSet<PlaceKey> = BTreeSet::new();
        let mut badges: Vec<PlacedBadge> = Vec::new();
        // the badges placed, by the grid of the one weld of points: a place is judged against the badges of its cell
        // and the eight about it, not against every badge placed
        let mut placed = Grid::new(Length::mm(BADGE_GAP));
        let mut elements = Vec::new();
        for row in self.rows {
            let place = match row.anchor {
                BadgeAnchor::Beside(p) => sheet.project(p).moved(BESIDE),
                BadgeAnchor::Over(line) => {
                    let one = sheet.project(line.from);
                    let other = sheet.project(line.to);
                    ScreenPoint { x: f64::midpoint(one.x, other.x), y: f64::midpoint(one.y, other.y) }
                }
            };
            let side = CellSide::new(SAME_PLACE);
            let cell = |v: f64| side.and_then(|side| grid_cell(v, side)).unwrap_or(i64::MAX);
            if !seen.insert(PlaceKey { glyph: row.glyph, column: cell(place.x), row: cell(place.y) }) {
                continue;
            }
            let base = place.moved(ScreenVec { x: 0.0, y: -LIFT });
            let mut centre = base;
            for k in 1..BADGE_TRIES {
                let before = placed.points().len();
                let took = placed.weld(Point2 { x: centre.x, y: centre.y }).is_ok_and(|slot| slot.index() >= before);
                if took {
                    break;
                }
                centre = base.moved(ScreenVec { x: BADGE_STEP * f64::from(k % 3), y: -BADGE_STEP * f64::from(k / 3) });
            }
            let shown = match (self.show, row.standing) {
                (ShowConstraints::All, _) | (ShowConstraints::ConflictsOnly, BadgeStanding::Conflict) => Showing::Shown,
                (ShowConstraints::ConflictsOnly, BadgeStanding::Plain) if self.near.contains(&row.constraint) => {
                    Showing::Shown
                }
                (ShowConstraints::ConflictsOnly, BadgeStanding::Plain) => Showing::Hidden,
            };
            let half = 0.5 * BADGE_SIDE;
            elements.push(LayoutElement {
                id: ElementId { number: qymcad_value::count32(badges.len()) },
                shape: HitShape::Box(ScreenRect {
                    min: centre.moved(ScreenVec { x: -half, y: -half }),
                    max: centre.moved(ScreenVec { x: half, y: half }),
                }),
                reach: Reach::Label,
                shown,
                role: ElementRole::Badge(row.constraint),
            });
            badges.push(PlacedBadge {
                constraint: row.constraint,
                glyph: row.glyph.as_seen(sheet.turn),
                centre,
                shown,
            });
        }
        BadgeLayout { id: self.layout, badges, elements }
    }
}
