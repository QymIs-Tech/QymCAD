//! ROOMS CLEARED OF THE STOCK THAT STANDS IN THEM, level after level: a roughing of a part by layers and a pocket by
//! the rest alike. The one job owned here: the room of the centre of the cutter at a level planned against the stock -
//! what of it stands, by rings or the adaptive walk of the 2D pocket - the stock sunk under it, and the rooms planned
//! written in their order ([`order`]) with the way from one to the next. Which rooms and at which levels is their
//! asker's.
//!
//! The stock is a height a cell ([`BlockLeft`]): a box, a bar and what an operation before left are read one way, and a
//! room with nothing in it is passed by.

mod order;

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Box2, Length, Point2, Point3, Span2, tol};
use qymcad_threads::ThreadBudget;

use crate::adaptive::{LevelFrom, Plan, RingsGo, Standing, Stands, swept_at};
use crate::cut::{Along, Layer, rapid, run};
use crate::link::away;
use crate::piece::length_of;
use crate::pocket::RingPlace;
use crate::rings::Room;
use crate::{
    Between, BlockLeft, Bottom, ClearBy, CutterSwept, Direction, EndMill, Entry, FeedRef, FeedTable, Heights,
    HeightsSpec, InnerCorners, InputRefusal, Leads, Motion, Move, MoveKind, MoveRefusal, PocketJob, PocketRefusal,
    RoughOrder, SpindleTurn, StepDown, Stepover, Sweep3, ToolpathWriter,
};
use order::{InOrder, NodeAt, after};

/// Material no higher than this over a level is none, mm: the rounding of the heights of a block (6e-5 mm at a metre)
/// and of the levels of a mesh stand under it, any layer worth a pass over it.
const LIP: f64 = 0.01;

/// The most a ridge between two passes stands, as a share of the step down, where the flat of the tip does not reach
/// from one to the next: a tenth, so the next level takes little more than its step.
const MOST_RIDGE: f64 = 0.1;

/// The longest way over a cleared floor from one room to the next, in diameters of the cutter; over a longer one it
/// is quicker up and over at a rapid.
const STAY_DOWN: f64 = 10.0;

/// How many places along each side of the stock are asked how far from the part they stand.
const ASKED: u32 = 40;

/// How far past the material the centre of the cutter may go, in its radii: a whole cutter and a quarter more, room to
/// come down beside the stock.
pub(crate) const PAST_STOCK: f64 = 2.25;

/// How a cutter clears rooms of the stock in them: what is the same for every one of them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StockRooms {
    /// The cutter.
    pub(crate) tool: EndMill,
    /// The heights of the whole of it.
    pub(crate) heights: Heights,
    /// How deep each level cuts below the one before.
    pub(crate) step_down: StepDown,
    /// How far each pass stands from the one before; of an adaptive clearing its load.
    pub(crate) stepover: Stepover,
    /// By rings or adaptive.
    pub(crate) clearing: ClearBy,
    /// How the cutter goes down where no side of the material is open.
    pub(crate) entry: Entry,
    /// The feeds the moves name.
    pub(crate) feeds: FeedTable,
    /// Climb or conventional.
    pub(crate) direction: Direction,
    /// The way the spindle turns.
    pub(crate) spindle: SpindleTurn,
    /// Which room is cut next.
    pub(crate) order: RoughOrder,
    /// Whether the cutter goes over a floor just cleared to the next room or up every time.
    pub(crate) between: Between,
    /// The thinnest layer on a wall of the rooms that is cut, measured along the level: a thinner one is the step of
    /// the grid the stock before was read on, not material left. None (0) for a stock no operation cut.
    pub(crate) ignored: Length,
}

/// Why the rooms were not cleared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RoomsRefusal {
    /// Given up as asked.
    Stopped,
    /// A room was not cleared.
    Pocket(PocketRefusal),
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// A room planned: where it stands, its layer and its stretches.
pub(crate) struct Node {
    at: NodeAt,
    layer: Layer,
    walls: Room<()>,
    plan: Plan,
}

/// The rooms planned and the places not got into.
#[derive(Default)]
pub(crate) struct Planned {
    pub(crate) nodes: Vec<Node>,
    /// The boxes of the places not got into, seen from above: one place at many levels is one.
    unreached: Vec<Box2>,
}

impl Planned {
    /// How many places the cutter does not get into.
    pub(crate) fn unreached(&self) -> usize {
        self.unreached.len()
    }

    /// The room of the walls `outer` not got into: a place of its own, or one told already at a level over it.
    fn not_reached(&mut self, outer: &Contour<()>) {
        let over = outer.bounds();
        match self.unreached.iter_mut().find(|place| place.meets(over)) {
            Some(place) => *place = outer.points(tol::SAG_MAX).into_iter().fold(*place, Box2::with),
            None => self.unreached.push(over),
        }
    }
}

/// Where the cutter stands after a room: the room and the place at its level.
#[derive(Clone, Copy)]
struct Stood {
    node: usize,
    at: Point2,
}

/// What a room is planned from.
#[derive(Clone, Copy)]
pub(crate) struct RoomAsk<'a> {
    /// Where the centre of the cutter may stand.
    pub(crate) room: &'a Region<()>,
    /// The level.
    pub(crate) z: f64,
    /// The box the rooms of the level were read in: past it nothing stands.
    pub(crate) over: Span2,
}

/// What the stock holds for a room ([`StockRooms::look`]).
pub(crate) enum Looked {
    /// Nothing over its level.
    Clear,
    /// Material the cutter does not get into: a room too small for it, or one buried.
    Shut,
    /// Material to clear.
    Open(Box<OpenRoom>),
}

/// A room with material to clear in it.
pub(crate) struct OpenRoom {
    layer: Layer,
    walls: Room<()>,
    /// The stock it is found in.
    stock: BlockLeft,
    /// The stock once it is cleared.
    sunk: BlockLeft,
}

impl Looked {
    /// The stock once the room is cleared; `None` where nothing in it is.
    pub(crate) fn sunk(&self) -> Option<&BlockLeft> {
        match self {
            Looked::Open(open) => Some(&open.sunk),
            Looked::Clear | Looked::Shut => None,
        }
    }
}

impl OpenRoom {
    /// Whether anything of its stock stands over the level `z` at `at`.
    fn stands_over(&self, z: f64, at: Point2) -> bool {
        self.stock.height_over(at).is_some_and(|height| f64::from(height) > clear_at(&self.stock, z))
    }
}

/// A room looked at and its plan.
pub(crate) struct Weighed {
    pub(crate) looked: Looked,
    pub(crate) standing: Standing,
}

impl StockRooms {
    /// How far off its axis the cutter leaves a floor clear, but for a ridge of [`MOST_RIDGE`].
    pub(crate) fn clears(&self) -> Length {
        widest_step(self.tool, Length::mm(MOST_RIDGE * self.step_down.length().mm))
    }

    /// The cutter as the stock and a part see it.
    pub(crate) fn cutter(&self) -> CutterSwept {
        let corner = self.tool.corner();
        let bottom = if corner.mm > 0.0 { Bottom::Rounded { corner } } else { Bottom::Flat };
        CutterSwept { radius: self.tool.radius(), bottom }
    }

    /// The room of `at` planned into `planned` and the stock `left` sunk under it; a room with nothing in it is let
    /// be, one the cutter does not get into counted.
    pub(crate) fn plan_room(
        &self,
        left: &mut BlockLeft,
        planned: &mut Planned,
        at: RoomAt<'_>,
    ) -> Result<(), RoomsRefusal> {
        let looked = self.look(left, at.ask, None)?;
        let standing = self.plan(at.ask, &looked, None)?;
        if let Some(sunk) = self.settle(planned, at, Weighed { looked, standing }) {
            *left = sunk;
        }
        Ok(())
    }

    /// WHAT THE STOCK `left` HOLDS FOR THE ROOM of `ask`, and that stock with the room cleared: the quick half of a
    /// room, enough to look at the next one as if this one were cut. Its walls are looked along on `threads`.
    pub(crate) fn look(
        &self,
        left: &BlockLeft,
        ask: RoomAsk<'_>,
        threads: Option<&ThreadBudget>,
    ) -> Result<Looked, RoomsRefusal> {
        let RoomAsk { room, z, .. } = ask;
        let walls = self.pocket(Layer { above: self.heights.top(), z })?;
        let walls = walls.room(room.clone()).map_err(RoomsRefusal::Pocket)?;
        let mut sunk = left.clone();
        let floor = clear_at(left, z);
        let along = Walls { room: &walls, threads };
        let Some(tops) = self.sunk(&mut sunk, along, z).filter(|tops| tops.all > floor) else {
            return Ok(Looked::Clear);
        };
        let above = tops.over(floor).min(self.heights.top());
        // a room so small that the cutter turns on the spot in it, or under material no room over it got to
        let narrow = room.outer.length() < self.tool.diameter().length().mm;
        let buried = above - z > self.step_down.length().mm + self.tool.corner().mm + LIP;
        if narrow || buried {
            return Ok(Looked::Shut);
        }
        Ok(Looked::Open(Box::new(OpenRoom { layer: Layer { above, z }, walls, stock: left.clone(), sunk })))
    }

    /// The room of `ask`, with the material `open` to clear, begun: opened for its rings, none of them shrunk.
    pub(crate) fn begin(&self, ask: RoomAsk<'_>, open: &OpenRoom) -> Result<Begun, RoomsRefusal> {
        let opened = self.opened(ask, &|p| open.stands_over(ask.z, p))?;
        Ok(Begun { opened, rings: Vec::new() })
    }

    /// The ring `place` of the room of `ask` begun as `begun`, from its wall in; nothing past the last.
    pub(crate) fn ring(&self, ask: RoomAsk<'_>, begun: &Begun, place: usize) -> Result<Vec<Region<()>>, RoomsRefusal> {
        let job = self.pocket(Layer { above: self.heights.top(), z: ask.z })?;
        job.shrunk_to(begun.room(ask), RingPlace { place, keep: 0.0 }).map_err(RoomsRefusal::Pocket)
    }

    /// How the room of `ask` is cleared of what `looked` found in it: the slow half, of nothing but the two of them.
    /// `begun` is the room begun ahead; it is begun here where it was not.
    pub(crate) fn plan(
        &self,
        ask: RoomAsk<'_>,
        looked: &Looked,
        begun: Option<&Begun>,
    ) -> Result<Standing, RoomsRefusal> {
        let open = match looked {
            Looked::Clear => return Ok(Standing::TooThin),
            Looked::Shut => return Ok(Standing::NotReached),
            Looked::Open(open) => open,
        };
        let job = self.pocket(Layer { above: self.heights.top(), z: ask.z })?;
        let own;
        let begun = if let Some(begun) = begun {
            begun
        } else {
            own = self.begin(ask, open)?;
            &own
        };
        let stands = Stands {
            at: &|p| open.stands_over(ask.z, p),
            over: ask.over,
            clears: self.clears(),
            rings: begun.opened.as_ref().map_or(RingsGo::Outward, |opened| opened.go),
            ahead: &begun.rings,
            ignored: self.ignored,
        };
        match job.plan_standing(begun.room(ask), stands) {
            Err(PocketRefusal::ToolTooBig { .. }) => Ok(Standing::NotReached),
            standing => standing.map_err(RoomsRefusal::Pocket),
        }
    }

    /// THE ROOM OF `at` WITH ITS PLAN TAKEN INTO `planned`: the stock it leaves, or `None` where it stands as it did.
    pub(crate) fn settle(&self, planned: &mut Planned, at: RoomAt<'_>, weighed: Weighed) -> Option<BlockLeft> {
        let RoomAt { ask, level, turn } = at;
        let open = match weighed.looked {
            Looked::Clear => return None,
            Looked::Shut => {
                planned.not_reached(&ask.room.outer);
                return None;
            }
            Looked::Open(open) => open,
        };
        let OpenRoom { layer, walls, sunk, .. } = *open;
        match weighed.standing {
            Standing::Planned(plan) => {
                let bounds = walls.region.outer.bounds();
                let at = NodeAt { level, turn, bounds, begins: plan.begins() };
                planned.nodes.push(Node { at, layer, walls, plan });
                Some(sunk)
            }
            // all that stands is too thin to be cut: sunk with the room, or the level under it would find it buried
            Standing::TooThin if self.ignored.mm > 0.0 => Some(sunk),
            Standing::TooThin | Standing::NotReached => {
                planned.not_reached(&ask.room.outer);
                None
            }
        }
    }

    /// The stock `left` sunk to `z` under the cutter going everywhere in the room `walls`; how high what it took from
    /// stood.
    fn sunk(&self, left: &mut BlockLeft, walls: Walls<'_>, z: f64) -> Option<Tops> {
        let Walls { room: walls, threads } = walls;
        let cutter = self.cutter();
        let radius = cutter.radius.mm;
        let cell = left.grid().cell().size();
        let slim = CutterSwept { radius: Length::mm(radius - cell.min(radius / 2.0)), ..cutter };
        let along = |cutter: CutterSwept| -> Vec<Sweep3> {
            walls.loops.iter().flatten().filter_map(|piece| swept_at(*piece, z, cutter)).collect()
        };
        let whole = along(cutter);
        let at_rim = left.highest_under(&whole, threads);
        let within = left.highest_under(&along(slim), threads);
        left.cut_by_all(&whole);
        let inside = match walls.region.outer.bounds() {
            Box2::Spanned(over) => left.sink(over, z, |y| walls.region.runs_at(y)),
            Box2::Empty => None,
        };
        let off_walls = within.into_iter().chain(inside).reduce(f64::max);
        at_rim.into_iter().chain(off_walls).reduce(f64::max).map(|all| Tops { all, off_walls })
    }

    /// THE ROOM OF `ask` WITH ITS OUTER WALL MOVED OUT for the rings, where that wall is the box the level was read in,
    /// in the air all round the material: so far that every ring in the material is a ring round the
    /// part: they come in from the outside, each along the part, the last along its wall. A room of no part at all is
    /// run from its outer wall in. `None` for any other room, and for an adaptive clearing, which comes in by itself.
    fn opened(&self, ask: RoomAsk<'_>, stands: &dyn Fn(Point2) -> bool) -> Result<Option<Opened>, RoomsRefusal> {
        let RoomAsk { room, over, .. } = ask;
        let size = over.max - over.min;
        let whole = room.outer.signed_area().abs() >= size.x * size.y - tol::WELD.mm * room.outer.length();
        if self.clearing == ClearBy::Adaptive || !whole {
            return Ok(None);
        }
        if room.holes.is_empty() {
            return Ok(Some(Opened { room: room.clone(), go: RingsGo::Inward }));
        }
        let share = |at: u32| f64::from(at) / f64::from(ASKED);
        let places = (0..=ASKED).flat_map(|row| {
            (0..=ASKED).map(move |column| Point2 {
                x: over.min.x + size.x * share(column),
                y: over.min.y + size.y * share(row),
            })
        });
        let off = |p: Point2| room.holes.iter().filter_map(|hole| hole.distance_to(p)).fold(f64::INFINITY, f64::min);
        let far = places.filter(|p| stands(*p) && room.contains(*p)).map(off).fold(0.0, f64::max);
        let Box2::Spanned(wide) = Box2::Spanned(over).grown(Length::mm(far)) else { return Ok(None) };
        let corners = wide.corners();
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let edges =
            sides.map(|(from, to)| TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag: () });
        let outer = Contour::new(edges.collect()).map_err(|_| RoomsRefusal::Pocket(PocketRefusal::PieceNotLaid))?;
        let room = Region { outer, holes: room.holes.clone() };
        Ok(Some(Opened { room, go: RingsGo::Outward }))
    }

    /// The 2D pocket that clears a room in `layer`: come down to at a rapid as near the top of its material as the feed
    /// height stands over the top of the stock.
    fn pocket(&self, layer: Layer) -> Result<PocketJob<'static, ()>, RoomsRefusal> {
        let Layer { above, z } = layer;
        let gap = (self.heights.feed() - self.heights.top()).max(self.tool.corner().mm);
        let spec =
            HeightsSpec { clearance: self.heights.clearance(), retract: self.heights.retract(), top: above, bottom: z };
        let heights = Heights::new(spec).and_then(|heights| heights.feeding_from((above + gap).min(spec.retract)));
        Ok(PocketJob {
            regions: &[],
            tool: self.tool,
            heights: heights.map_err(RoomsRefusal::Input)?,
            step_down: self.step_down,
            stepover: self.stepover,
            clearing: self.clearing,
            stock_to_leave: Length::mm(0.0),
            finish: None,
            entry: self.entry,
            corners: InnerCorners::Rounded,
            feeds: self.feeds,
            direction: self.direction,
            spindle: self.spindle,
            between: self.between,
            leads: Leads::DIRECT,
            compensation: crate::Compensation::InComputer,
        })
    }

    /// The moves of `nodes` in their order, from the clearance and back to it.
    pub(crate) fn write(
        &self,
        writer: &mut ToolpathWriter,
        nodes: &[Node],
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), RoomsRefusal> {
        let clearance = self.heights.clearance();
        let mut standing: Option<Stood> = None;
        let places: Vec<NodeAt> = nodes.iter().map(|node| node.at).collect();
        let near = self.tool.diameter().length();
        let mut order = InOrder::new(&places, after(nodes, near, stopped)?, self.order);
        while let Some(index) = order.next(standing.map(|standing| standing.at)) {
            wanted(stopped)?;
            let Some(node) = nodes.get(index) else { continue };
            let job = self.pocket(node.layer)?;
            let from = match standing {
                None => {
                    if let Some(begins) = node.at.begins {
                        push(writer, rapid(MoveKind::Rapid, Point3::at(begins, clearance)))?;
                    }
                    LevelFrom::Above(None)
                }
                Some(stood) => match self.over_floor(nodes, stood, node) {
                    Some(way) => {
                        go(writer, &way, stood)?;
                        LevelFrom::OverStart
                    }
                    None => LevelFrom::Above(Some(stood.at)),
                },
            };
            let ends = job.lay_level(writer, &node.plan, node.layer, from).map_err(RoomsRefusal::Move)?;
            let at = ends.or(node.at.begins).or(standing.map(|standing| standing.at));
            standing = at.map(|at| Stood { node: index, at });
        }
        away(writer, self.heights).map_err(RoomsRefusal::Move)
    }

    /// THE WAY OVER THE FLOOR JUST CLEARED from where the cutter stood to the start of `node`, asked to stay down
    /// ([`Between::StayDown`]): the centre kept in the room it stands in, all of it clear at its level, no longer than
    /// [`STAY_DOWN`]. `None` where the start is out of that room, or stands in material higher than the way.
    fn over_floor(&self, nodes: &[Node], stood: Stood, node: &Node) -> Option<FloorWay> {
        if self.between != Between::StayDown {
            return None;
        }
        let room = nodes.get(stood.node)?;
        let to = node.at.begins?;
        let over = room.layer.z.max(node.layer.z);
        if (node.plan.sinks() && node.layer.above > over + LIP) || !room.walls.holds(to) || !room.walls.holds(stood.at)
        {
            return None;
        }
        let pieces = room.walls.way(Segment2 { from: stood.at, to })?;
        let short = length_of(&pieces) <= STAY_DOWN * self.tool.diameter().length().mm;
        (short && room.walls.clears(&pieces)).then_some(FloorWay { pieces, z: over })
    }
}

/// A room at its place among the levels.
#[derive(Clone, Copy)]
pub(crate) struct RoomAt<'a> {
    /// The room.
    pub(crate) ask: RoomAsk<'a>,
    /// The place of its level, the highest first.
    pub(crate) level: usize,
    /// Its turn: of two rooms near each other the one of the lesser is cut first. That of its level, where the rooms of
    /// a level do not overlap.
    pub(crate) turn: usize,
}

/// The walls of a room, and the threads they are looked along on.
#[derive(Clone, Copy)]
struct Walls<'a> {
    room: &'a Room<()>,
    threads: Option<&'a ThreadBudget>,
}

/// How high the stock of a room stood before it was sunk.
#[derive(Clone, Copy)]
struct Tops {
    /// The highest of all of it.
    all: f64,
    /// The highest farther from its walls than a cell of the stock; `None` for none there.
    off_walls: Option<f64>,
}

impl Tops {
    /// THE HEIGHT THE CUTTER GOES DOWN FROM into the room, whose stock stands over `floor`: read off the walls, where a
    /// cell may stand whose middle the level above just missed - the edge of a room strays by the tolerance from one
    /// level to the next - and one cell a level higher is no room buried. Where nothing else stands, it is what
    /// stands there.
    fn over(self, floor: f64) -> f64 {
        self.off_walls.filter(|top| *top > floor).unwrap_or(self.all)
    }
}

/// A room opened for its rings.
struct Opened {
    room: Region<()>,
    go: RingsGo,
}

/// A ROOM BEGUN: opened for its rings, with the first of them shrunk ahead of its plan.
pub(crate) struct Begun {
    opened: Option<Opened>,
    /// From its wall in; the empty one past the last ends them.
    rings: Vec<Vec<Region<()>>>,
}

impl Begun {
    /// The room its rings go through: that of `ask`, or the one opened for them.
    pub(crate) fn room<'a>(&'a self, ask: RoomAsk<'a>) -> &'a Region<()> {
        self.opened.as_ref().map_or(ask.room, |opened| &opened.room)
    }

    /// How many of its rings are shrunk.
    pub(crate) fn shrunk(&self) -> usize {
        self.rings.len()
    }

    /// Its next ring put by; one refused is left for the plan to ask.
    pub(crate) fn put(&mut self, ring: Option<Vec<Region<()>>>) {
        self.rings.extend(ring);
    }
}

/// A way over a floor at the level `z`.
struct FloorWay {
    pieces: Vec<crate::piece::Piece>,
    z: f64,
}

/// The moves along `way` from where the cutter `stood`.
fn go(writer: &mut ToolpathWriter, way: &FloorWay, stood: Stood) -> Result<(), RoomsRefusal> {
    let up = Motion::Line { to: Point3::at(stood.at, way.z), feed: FeedRef::Cut };
    push(writer, Move::new(MoveKind::LeadOut, up))?;
    run(writer, Along { kind: MoveKind::LeadIn, pieces: &way.pieces, z: way.z }).map_err(RoomsRefusal::Move)
}

/// The move `step` written.
fn push(writer: &mut ToolpathWriter, step: Result<Move, MoveRefusal>) -> Result<(), RoomsRefusal> {
    step.and_then(|step| writer.push(step)).map_err(RoomsRefusal::Move)
}

/// THE HEIGHT NOTHING IS LEFT TO CUT UNDER at the level `z` of the stock `left`: a lip over the level, or over the
/// bottom of the block where the level goes under it - a cell cut through stands at the bottom and holds nothing.
pub(crate) fn clear_at(left: &BlockLeft, z: f64) -> f64 {
    z.max(f64::from(left.bottom())) + LIP
}

/// Whether the clearing is still wanted: [`RoomsRefusal::Stopped`] once `stopped` says it is not.
pub(crate) fn wanted(stopped: &dyn Fn() -> bool) -> Result<(), RoomsRefusal> {
    if stopped() { Err(RoomsRefusal::Stopped) } else { Ok(()) }
}

/// HOW FAR APART THE RINGS OF `tool` MAY STAND with no ridge between them higher than `ridge`, at a corner of theirs as
/// sharp as 60 deg, where a place stands as far from both as the rings from each other: the radius of the flat of the
/// tip, and past it what the round of its corner stands lower than the ridge by.
fn widest_step(tool: EndMill, ridge: Length) -> Length {
    let corner = tool.corner().mm;
    let up = corner - ridge.mm.min(corner);
    Length::mm(tool.flat_radius().mm + (corner * corner - up * up).sqrt())
}
