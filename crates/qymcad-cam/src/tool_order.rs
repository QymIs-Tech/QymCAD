//! The order of the operations of a setup by their cutters. The one job owned here: which operation must stay before
//! which, the count of the changes of the cutter of an order, and the order the command "Order by tools" writes
//! ([`crate::RecordOp::OrderByTools`]).
//!
//! The rules hold between two operations of one setup that cut one place - the same part, their outlines seen from
//! above within the radii of their cutters of each other:
//! - a facing before anything else there;
//! - of walls and floors: a roughing (stock left on) before a finishing (none left), both before a chamfer, an
//!   engraving and a V-carving there;
//! - of holes: a spot before a twist drill, a smaller drill before a larger, the drills before a boring, a reamer and a
//!   counterbore, those before a tap and a thread milling;
//! - any other two that cut one place - a pocket and a drilling in its floor - keep the order the person gave them: a
//!   hole drilled first for the cutter to go down is a choice, not a fault.
//!
//! A manual step stands where it stands: the operations between two of them are ordered among themselves only, so
//! "turn the clamp" still comes between what it came between.

use std::collections::BTreeMap;

use qymcad_math::{Box2, Length, Point2};
use qymcad_toolpath::CutterShape;

use crate::cuts::cuts_of;
use crate::{CamOperation, CamSection, CamToolId, CurvesTaken, HolesTaken, OperationId, OperationKind, PartCopyId};
use crate::{RowEntry, SetupId};

/// Where among the cuts of walls and floors of one place an operation stands: the lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// The top of the stock taken off.
    Facing,
    /// Walls or floors with stock left on.
    Roughing,
    /// Walls or floors to size.
    Finishing,
    /// An edge chamfered, a line engraved, letters carved: after the walls and floors under them.
    Edge,
}

/// Where among the cutters of one hole an operation stands: the lower first.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum HoleStage {
    /// A spot.
    Spot,
    /// A twist drill of this diameter, mm: the smaller first.
    Drill(f64),
    /// A boring, a reamer, a counterbore, a countersink: to the size of the hole or of its mouth.
    Size,
    /// A tap, a thread milling.
    Thread,
}

/// What an operation is to the rules.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    /// Walls and floors.
    Cut(Stage),
    /// Holes.
    Hole(HoleStage),
}

/// Which of two operations that cut one place stands first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bound {
    /// The one given first stays first.
    AsGiven,
    /// The one given second must come first.
    Turned,
}

/// Two places into the units of a stretch: `first` must stand before `then`.
#[derive(Clone, Copy, Debug)]
struct Before {
    /// The one first.
    first: usize,
    /// The one after.
    then: usize,
}

/// An operation as the order reads it: its id, its cutter, its family, the outlines it cuts in each part.
#[derive(Clone, Debug)]
struct Unit<'a> {
    /// The row.
    entry: RowEntry<'a>,
    /// The cutter.
    tool: CamToolId,
    /// What it is to the rules.
    family: Family,
    /// The outlines it cuts, each in the frame of its part, seen from above.
    places: Vec<PartBox>,
    /// The radius of its cutter.
    reach: Length,
}

/// The outline an operation cuts in a part, in the frame of the part, seen from above.
#[derive(Clone, Copy, Debug)]
struct PartBox {
    /// The part.
    part: PartCopyId,
    /// The outline.
    area: Box2,
}

/// What the command "Order by tools" did: the changes of the cutter before and after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolOrderMade {
    /// The changes of the order given.
    pub before: u32,
    /// The changes of the order written.
    pub after: u32,
}

/// The rows of a setup in the order "Order by tools" writes, and what it does to the changes of the cutter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ToolOrder {
    /// The rows of the setup, manual steps among them, in the new order.
    pub(crate) rows: Vec<OperationId>,
    /// The changes before and after.
    pub(crate) made: ToolOrderMade,
}

/// The family of `op` cut with a cutter of `shape`.
fn family(op: &CamOperation, shape: &CutterShape) -> Family {
    let left = |stock: Length| if stock.mm > 0.0 { Stage::Roughing } else { Stage::Finishing };
    match &op.kind {
        OperationKind::Face(_) => Family::Cut(Stage::Facing),
        OperationKind::Contour(contour) => Family::Cut(left(contour.stock_to_leave)),
        OperationKind::Pocket(pocket) => Family::Cut(left(pocket.stock_to_leave)),
        OperationKind::Flats(flats) => Family::Cut(left(flats.stock_to_leave)),
        OperationKind::Surface(surface) if surface.way.curves().is_some() => Family::Cut(Stage::Edge),
        OperationKind::Surface(surface) => Family::Cut(left(surface.leave)),
        OperationKind::Slot(_) => Family::Cut(Stage::Finishing),
        OperationKind::Chamfer(_) | OperationKind::Engrave(_) | OperationKind::VCarve(_) => Family::Cut(Stage::Edge),
        OperationKind::Bore(_) => Family::Hole(HoleStage::Size),
        OperationKind::Thread(_) => Family::Hole(HoleStage::Thread),
        OperationKind::Drill(_) => Family::Hole(drill_stage(op, shape)),
    }
}

/// Where a drilling cut by a cutter of `shape` stands among the cutters of its holes.
fn drill_stage(op: &CamOperation, shape: &CutterShape) -> HoleStage {
    match shape {
        CutterShape::Drill(drill) => HoleStage::Drill(drill.size.diameter.mm),
        CutterShape::Tap(_) | CutterShape::ThreadMill(_) => HoleStage::Thread,
        // a cone narrower than the holes spots them; one as wide or wider sinks their mouths
        CutterShape::Spot(cone) => {
            let widest = op
                .kind
                .holes()
                .map_or(0.0, |holes| holes.holes.iter().map(|hole| hole.diameter.mm).fold(0.0, f64::max));
            if cone.diameter.mm < widest { HoleStage::Spot } else { HoleStage::Size }
        }
        CutterShape::Reamer(_)
        | CutterShape::Counterbore(_)
        | CutterShape::FlatEnd(_)
        | CutterShape::BallEnd(_)
        | CutterShape::BullNose(_)
        | CutterShape::TaperedBall(_)
        | CutterShape::VBit(_)
        | CutterShape::Chamfer(_)
        | CutterShape::FaceMill(_) => HoleStage::Size,
    }
}

/// The outline of `curves` seen from above, in the frame of their part.
fn curves_box(curves: &CurvesTaken) -> PartBox {
    let corners = curves.runs.iter().flat_map(|run| run.curves.iter()).flat_map(|curve| match curve.bounds() {
        Box2::Spanned(span) => vec![curves.plane.lift(span.min), curves.plane.lift(span.max)],
        Box2::Empty => Vec::new(),
    });
    PartBox { part: curves.part, area: Box2::of_points(corners.map(|p| Point2 { x: p.x, y: p.y })) }
}

/// The outline of `holes` seen from above, in the frame of their part: each mouth as wide as its hole.
fn holes_box(holes: &HolesTaken) -> PartBox {
    let area = holes.holes.iter().fold(Box2::Empty, |area, hole| {
        let r = hole.diameter.mm / 2.0;
        area.with(Point2 { x: hole.top.x - r, y: hole.top.y - r }).with(Point2 { x: hole.top.x + r, y: hole.top.y + r })
    });
    PartBox { part: holes.part, area }
}

/// The unit of the row `entry`; `None` for a manual step and an operation whose cutter the table does not hold.
fn unit<'a>(section: &CamSection, entry: RowEntry<'a>) -> Option<Unit<'a>> {
    let op = entry.row.operation()?;
    let tool = section.tool(op.tool)?;
    let mut places: Vec<PartBox> = op.kind.curves().into_iter().map(curves_box).collect();
    places.extend(op.kind.holes().map(holes_box));
    Some(Unit { entry, tool: op.tool, family: family(op, &tool.record.shape), places, reach: tool.radius() })
}

impl Unit<'_> {
    /// Whether this unit and `b` cut one place: an outline of one part each, within the two radii of each other.
    fn meets(&self, b: &Unit<'_>) -> bool {
        let a = self;
        let within = Length::mm(a.reach.mm + b.reach.mm);
        a.places
            .iter()
            .any(|one| b.places.iter().any(|two| one.part == two.part && one.area.grown(within).meets(two.area)))
    }

    /// Which of this unit and `then`, given in this order, must stand first; `None` when the rules leave them free.
    fn bound(&self, then: &Unit<'_>) -> Option<Bound> {
        let first = self;
        if !first.meets(then) {
            return None;
        }
        let before = match (first.family, then.family) {
            (Family::Cut(Stage::Facing), _) => true,
            (_, Family::Cut(Stage::Facing)) => false,
            (Family::Cut(a), Family::Cut(b)) if a != b => a < b,
            (Family::Hole(a), Family::Hole(b)) if a != b => a < b,
            // the same stage, or a cut and a hole: as given
            (Family::Cut(_) | Family::Hole(_), Family::Cut(_) | Family::Hole(_)) => true,
        };
        Some(if before { Bound::AsGiven } else { Bound::Turned })
    }
}

/// THE CHANGES OF THE CUTTER along `rows`, those of whole parts counted at every copy ([`cuts_of`]).
fn changes(rows: &[RowEntry<'_>]) -> u32 {
    let tools: BTreeMap<OperationId, CamToolId> =
        rows.iter().filter_map(|entry| Some((entry.id, entry.row.operation()?.tool))).collect();
    let mut count = 0_u32;
    let mut last: Option<CamToolId> = None;
    for tool in cuts_of(rows.iter().copied()).into_iter().filter_map(|cut| tools.get(&cut.operation).copied()) {
        if last.is_some_and(|held| held != tool) {
            count = count.saturating_add(1);
        }
        last = Some(tool);
    }
    count
}

/// For each unit, the units that must stand before it.
fn predecessors(units: &[Unit<'_>]) -> Vec<Vec<usize>> {
    let mut must: Vec<Vec<usize>> = vec![Vec::new(); units.len()];
    for (i, first) in units.iter().enumerate() {
        for (j, then) in units.iter().enumerate().skip(i + 1) {
            let pair = match first.bound(then) {
                Some(Bound::AsGiven) => Some(Before { first: i, then: j }),
                Some(Bound::Turned) => Some(Before { first: j, then: i }),
                None => None,
            };
            if let Some(pair) = pair
                && let Some(list) = must.get_mut(pair.then)
            {
                list.push(pair.first);
            }
        }
    }
    must
}

/// THE ORDER OF `units` - the operations between two manual steps - with the fewest changes greed finds, as places
/// into `units`: of the units whose every predecessor stands, one of the cutter in hand, else the first given. Greed is
/// run on its own output until it cuts no more changes, so the command run again finds nothing to better. The changes
/// are those the programs make: operations of whole parts brought side by side change the cutter at every copy.
fn ordered(units: &[Unit<'_>]) -> Vec<usize> {
    let must = predecessors(units);
    let tools = |of: &[usize]| {
        let rows: Vec<RowEntry<'_>> = of.iter().filter_map(|at| units.get(*at)).map(|unit| unit.entry).collect();
        changes(&rows)
    };
    let mut order: Vec<usize> = (0..units.len()).collect();
    // each pass that is kept removes a change, so the passes are at most as many as the units
    for _ in 0..=units.len() {
        let next = greedy(units, &must, &order);
        if next.len() != order.len() || (holds(&order, &must) && tools(&next) >= tools(&order)) {
            break;
        }
        order = next;
    }
    order
}

/// One pass of greed over `given`: at each place the first ready unit of the cutter in hand, else the first ready one.
fn greedy(units: &[Unit<'_>], must: &[Vec<usize>], given: &[usize]) -> Vec<usize> {
    let mut placed = vec![false; units.len()];
    let mut out = Vec::with_capacity(units.len());
    let mut hand: Option<CamToolId> = None;
    while out.len() < units.len() {
        let is_placed = |at: usize| placed.get(at).copied().unwrap_or(true);
        let ready = |at: &&usize| {
            !is_placed(**at) && must.get(**at).is_some_and(|before| before.iter().all(|first| is_placed(*first)))
        };
        let same = given.iter().filter(ready).find(|at| units.get(**at).map(|unit| unit.tool) == hand);
        let Some(&pick) = same.or_else(|| given.iter().find(ready)) else { break };
        if let Some(slot) = placed.get_mut(pick) {
            *slot = true;
        }
        hand = units.get(pick).map(|unit| unit.tool);
        out.push(pick);
    }
    out
}

/// Whether `order` keeps every bound of `must`.
fn holds(order: &[usize], must: &[Vec<usize>]) -> bool {
    let mut place = vec![0_usize; order.len()];
    for (at, unit) in order.iter().enumerate() {
        if let Some(slot) = place.get_mut(*unit) {
            *slot = at;
        }
    }
    let at = |unit: usize| place.get(unit).copied().unwrap_or(0);
    must.iter().enumerate().all(|(unit, before)| before.iter().all(|first| at(*first) < at(unit)))
}

/// The ids of `stretch` in the order of [`ordered`] pushed onto `out`, and `stretch` emptied.
fn flush(stretch: &mut Vec<Unit<'_>>, out: &mut Vec<OperationId>) {
    out.extend(ordered(stretch).into_iter().filter_map(|at| stretch.get(at)).map(|unit| unit.entry.id));
    stretch.clear();
}

impl CamSection {
    /// THE ROWS OF THE SETUP `setup` IN THE ORDER "Order by tools" writes: every stretch between two manual steps
    /// ordered by the rules with the fewest changes of the cutter greed finds, the manual steps where they stood; rows
    /// left out are ordered as the others, keeping their cutter. `None` for a setup of no row.
    pub(crate) fn by_tools(&self, setup: SetupId) -> Option<ToolOrder> {
        let rows: Vec<RowEntry<'_>> = self.rows().filter(|entry| entry.row.setup() == setup).collect();
        rows.first()?;
        let mut out = Vec::with_capacity(rows.len());
        let mut stretch: Vec<Unit<'_>> = Vec::new();
        for entry in &rows {
            if let Some(one) = unit(self, *entry) {
                stretch.push(one);
            } else {
                flush(&mut stretch, &mut out);
                out.push(entry.id);
            }
        }
        flush(&mut stretch, &mut out);
        let by_id: BTreeMap<OperationId, RowEntry<'_>> = rows.iter().map(|entry| (entry.id, *entry)).collect();
        let before = changes(&rows);
        let after = changes(&out.iter().filter_map(|id| by_id.get(id).copied()).collect::<Vec<RowEntry<'_>>>());
        Some(ToolOrder { rows: out, made: ToolOrderMade { before, after } })
    }

    /// THE CHANGES OF THE CUTTER the operations of the setup `setup` that are worked make as they stand, those of whole
    /// parts counted at every copy ([`CamSection::cuts_in`]): what the menu shows beside "Order by tools".
    #[must_use]
    pub fn tool_changes(&self, setup: SetupId) -> u32 {
        changes(&self.rows_worked(setup).collect::<Vec<RowEntry<'_>>>())
    }

    /// What "Order by tools" would do to the setup `setup`: the changes before and after; `None` for a setup of no
    /// row.
    #[must_use]
    pub fn tool_order(&self, setup: SetupId) -> Option<ToolOrderMade> {
        self.by_tools(setup).map(|order| order.made)
    }
}
