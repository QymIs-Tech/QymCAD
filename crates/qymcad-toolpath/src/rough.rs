//! THE ROUGHING OF A PART BY LAYERS: the stock taken away level by level down to what is left on the part, round it and
//! in its hollows alike. At every level the centre of the cutter may stand where its tip rests on nothing of the part
//! at that height ([`Dropped::free_at`]); each such room is cleared of the material that stands in it by the rings or
//! the adaptive walk of the 2D pocket. The one job owned here: which rooms are cleared, at which levels
//! ([`levels`]), in what order ([`order`]) and how the cutter goes from one to the next.
//!
//! A room is told from the material by the stock itself, a height a cell ([`BlockLeft`]), sunk room by room as the
//! levels go down: a box, a bar and what an operation before left are read one way, and a room with nothing in it is
//! passed by.

mod levels;
mod order;

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Box2, Length, Point2, Point3, Span2, tol};

use crate::adaptive::{LevelFrom, Plan, RingsGo, Stands, swept_at};
use crate::cut::{Along, Layer, rapid, run};
use crate::input::positive;
use crate::link::{Links, TooHigh, under_flight};
use crate::over::Over;
use crate::piece::length_of;
use crate::rings::Room;
use crate::{
    Between, BlockLeft, Bottom, ClearBy, CutterSwept, Direction, Dropped, EndMill, Entry, FeedRef, FeedTable, FreeAsk,
    Heights, HeightsSpec, InnerCorners, InputRefusal, Leads, Leave, Motion, Move, MoveKind, MoveRefusal, PocketJob,
    PocketRefusal, SpindleTurn, StepDown, Stepover, Surface, SurfaceRefusal, Sweep3, Toolpath, ToolpathWriter,
};
use levels::{LevelAsk, levels};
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

/// How far past the material the centre of the cutter may go, in its radii: a whole cutter and a quarter more, room to
/// come down beside the stock.
const PAST_STOCK: f64 = 2.25;

/// How many places along each side of the stock are asked how far from the part they stand.
const ASKED: u32 = 40;

/// Whether the level floors of the part are given levels of their own. Kept by the record of an operation in the
/// document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FlatLevels {
    /// Every floor the flat of the cutter stands on is cut at its height and what is left on it.
    #[default]
    Cut,
    /// The levels of the step down alone.
    Passed,
}

/// Which room is cut next. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RoughOrder {
    /// One hollow or side of the part to its bottom before the next: the shortest way through the air.
    #[default]
    ByRegion,
    /// Every room of a level before the next level: thin walls are cut down on both sides alike.
    ByDepth,
}

/// A roughing by layers asked, in the axes of the setup.
#[derive(Clone, Copy, Debug)]
pub struct RoughJob<'a> {
    /// The part.
    pub part: &'a Surface,
    /// The stock as the operation finds it: the untouched block, or what the ones before left.
    pub stock: &'a BlockLeft,
    /// The cutter.
    pub tool: EndMill,
    /// The heights: the top of what is cut, the bottom the lowest level.
    pub heights: Heights,
    /// How deep each level cuts below the one before.
    pub step_down: StepDown,
    /// How far apart the steps are left on a slope between two levels, cut from the lower one up; `None` for the steps
    /// of the levels alone.
    pub fine_step: Option<StepDown>,
    /// Whether the level floors have levels of their own.
    pub flats: FlatLevels,
    /// How far each pass stands from the one before; of an adaptive clearing its load.
    pub stepover: Stepover,
    /// By rings or adaptive.
    pub clearing: ClearBy,
    /// What is left on the part.
    pub leave: Leave,
    /// How far the rooms read off the part may stray from it: into what is left of it, never past it on a leave as
    /// thick.
    pub tolerance: Length,
    /// How the cutter goes down where no side of the material is open.
    pub entry: Entry,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
    /// Which room is cut next.
    pub order: RoughOrder,
    /// Whether the cutter goes over a floor just cleared to the next room or up every time.
    pub between: Between,
}

/// A roughing laid.
#[derive(Clone, Debug, PartialEq)]
pub struct RoughPath {
    /// Its moves.
    pub path: Toolpath,
    /// How many rooms with material in them the cutter did not get into.
    pub unreached: usize,
}

/// Why a roughing was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoughRefusal {
    /// Nothing of the stock stands over what is left on the part between the heights.
    NothingToCut,
    /// Material stands, and the cutter gets into none of it.
    NotReached {
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// The steps between the levels are no finer than the levels.
    FineStepPastStep {
        /// The fine step asked.
        fine: Length,
        /// The step down.
        step: Length,
    },
    /// The levels, those of the floors and the fine steps with them, are more than a roughing is cut by.
    TooManyLevels {
        /// The most.
        most: u32,
    },
    /// The passes stand so far apart that the round of the tip leaves high ridges between them.
    StepoverLeavesRidges {
        /// The stepover asked.
        stepover: Length,
        /// The most taken by this cutter at this step down.
        most: Length,
    },
    /// The part stands as high as the height the cutter feeds from: a rapid would go through it.
    PartOverRetract {
        /// The highest the tip runs over it, Z.
        part: f64,
        /// The height the cutter feeds from, Z.
        feed: f64,
    },
    /// Given up as asked.
    Stopped,
    /// The part was not read at a level.
    Surface(SurfaceRefusal),
    /// A room was not cleared.
    Pocket(PocketRefusal),
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// A room planned: where it stands, its layer and its stretches.
struct Node {
    at: NodeAt,
    layer: Layer,
    walls: Room<()>,
    plan: Plan,
}

/// The rooms planned and how many were not got into.
struct Planned {
    nodes: Vec<Node>,
    unreached: usize,
}

/// Where the cutter stands after a room: the room and the place at its level.
#[derive(Clone, Copy)]
struct Standing {
    node: usize,
    at: Point2,
}

/// What a room is planned from.
#[derive(Clone, Copy)]
struct RoomAsk<'a> {
    room: &'a Region<()>,
    z: f64,
    /// The box the rooms of the level were read in.
    over: Span2,
}

impl RoughJob<'_> {
    /// THE ROUGHING LAID: at every level, from the top down, every room where the tip may stand that holds material,
    /// cleared; between two levels, from the lower one up, the floors of the part and the fine steps on its slopes.
    /// The material round the part is come into from beside the stock, a closed hollow by the entry asked.
    ///
    /// # Errors
    ///
    /// [`RoughRefusal`], one for each value or shape it does not take; [`RoughRefusal::Stopped`] once `stopped`, asked
    /// at every level and every room, says so.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<RoughPath, RoughRefusal> {
        self.checked()?;
        let Planned { nodes, unreached } = self.planned(stopped)?;
        if nodes.is_empty() {
            return Err(if unreached > 0 {
                RoughRefusal::NotReached { diameter: self.tool.diameter().length() }
            } else {
                RoughRefusal::NothingToCut
            });
        }
        let mut writer = ToolpathWriter::new(self.feeds);
        self.write(&mut writer, &nodes, stopped)?;
        Ok(RoughPath { path: writer.finish(), unreached })
    }

    /// The values checked against each other.
    fn checked(&self) -> Result<(), RoughRefusal> {
        let step = self.step_down.length();
        self.tool.reaches(step).map_err(RoughRefusal::Input)?;
        for leave in [self.leave.side, self.leave.floor] {
            if !(leave.mm == 0.0 || positive(leave.mm)) {
                return Err(RoughRefusal::Input(InputRefusal::LeaveBelowZero { leave }));
            }
        }
        if let Some(fine) = self.fine_step.map(StepDown::length).filter(|fine| fine.mm >= step.mm) {
            return Err(RoughRefusal::FineStepPastStep { fine, step });
        }
        let most = self.clears();
        let stepover = self.stepover.length();
        if stepover.mm > most.mm + tol::SAME_POINT.mm {
            return Err(RoughRefusal::StepoverLeavesRidges { stepover, most });
        }
        Ok(())
    }

    /// How far off its axis the cutter leaves a floor clear, but for a ridge of [`MOST_RIDGE`].
    fn clears(&self) -> Length {
        widest_step(self.tool, Length::mm(MOST_RIDGE * self.step_down.length().mm))
    }

    /// The cutter as the stock and the part see it.
    fn cutter(&self) -> CutterSwept {
        let corner = self.tool.corner();
        let bottom = if corner.mm > 0.0 { Bottom::Rounded { corner } } else { Bottom::Flat };
        CutterSwept { radius: self.tool.radius(), bottom }
    }

    /// The cutter over the part with what it leaves on it.
    fn over_part(&self) -> Result<Dropped<'_>, RoughRefusal> {
        Dropped::new(self.part, self.cutter(), self.leave).map_err(RoughRefusal::Surface)
    }

    /// EVERY ROOM PLANNED, level after level. The stock is sunk under each room as it is planned, so the next one finds
    /// what is left of it: what no room reached - over the part, in a nook - stands on.
    fn planned(&self, stopped: &dyn Fn() -> bool) -> Result<Planned, RoughRefusal> {
        let ask = LevelAsk {
            heights: self.heights,
            step: self.step_down,
            fine: self.fine_step,
            floors: match self.flats {
                FlatLevels::Cut => Some(self.leave.floor),
                FlatLevels::Passed => None,
            },
            least_floor: std::f64::consts::PI * self.tool.flat_radius().mm.powi(2),
        };
        let mut left = self.stock.clone();
        let mut planned = Planned { nodes: Vec::new(), unreached: 0 };
        for (level, z) in levels(ask, self.part)?.into_iter().enumerate() {
            wanted(stopped)?;
            let Some(over) = left.over_level(z + LIP) else { continue };
            let past = Length::mm(PAST_STOCK * self.tool.radius().mm);
            let Box2::Spanned(over) = Box2::of_points([over.min.flat(), over.max.flat()]).grown(past) else { continue };
            for room in self.rooms(z, over)? {
                wanted(stopped)?;
                self.plan_room(&mut left, &mut planned, RoomAt { ask: RoomAsk { room: &room, z, over }, level })?;
            }
        }
        Ok(planned)
    }

    /// Where the centre of the cutter may stand with its tip at `z`, in the box `over`.
    fn rooms(&self, z: f64, over: Span2) -> Result<Vec<Region<()>>, RoughRefusal> {
        // a third of the tolerance goes to a coarser edge
        let off = Length::mm(self.tolerance.mm / 3.0);
        let ask = FreeAsk { z, over, tolerance: Length::mm(self.tolerance.mm - off.mm) };
        self.over_part()?.free_drawn(ask, off).map_err(RoughRefusal::Surface)
    }

    /// The room of `at` planned into `planned` and the stock `left` sunk under it; a room with nothing in it is let
    /// be, one the cutter does not get into counted.
    fn plan_room(&self, left: &mut BlockLeft, planned: &mut Planned, at: RoomAt<'_>) -> Result<(), RoughRefusal> {
        let RoomAt { ask: RoomAsk { room, z, over }, level } = at;
        let job = self.pocket(Layer { above: self.heights.top(), z })?;
        let walls = job.room(room.clone()).map_err(RoughRefusal::Pocket)?;
        let mut sunk = left.clone();
        let Some(top) = self.sunk(&mut sunk, &walls, z).filter(|top| *top > z + LIP) else { return Ok(()) };
        let above = top.min(self.heights.top());
        // a room so small that the cutter turns on the spot in it, or under material no room over it got to
        let narrow = room.outer.length() < self.tool.diameter().length().mm;
        let buried = above - z > self.step_down.length().mm + self.tool.corner().mm + LIP;
        if narrow || buried {
            planned.unreached += 1;
            return Ok(());
        }
        let stands = |p: Point2| left.height_over(p).is_some_and(|height| f64::from(height) > z + LIP);
        let opened = self.opened(at.ask, &stands)?;
        let go = opened.as_ref().map_or(RingsGo::Outward, |opened| opened.go);
        let ringed = opened.as_ref().map_or(room, |opened| &opened.room);
        let plan = match job.plan_standing(ringed, Stands { at: &stands, over, clears: self.clears(), rings: go }) {
            Err(PocketRefusal::ToolTooBig { .. }) => None,
            plan => plan.map_err(RoughRefusal::Pocket)?,
        };
        if let Some(plan) = plan {
            let bounds = walls.region.outer.bounds();
            let at = NodeAt { level, bounds, begins: plan.begins() };
            planned.nodes.push(Node { at, layer: Layer { above, z }, walls, plan });
            *left = sunk;
        } else {
            planned.unreached += 1;
        }
        Ok(())
    }

    /// The stock `left` sunk to `z` under the cutter going everywhere in the room `walls`; the highest of what it took
    /// from.
    fn sunk(&self, left: &mut BlockLeft, walls: &Room<()>, z: f64) -> Option<f64> {
        let cutter = self.cutter();
        let along: Vec<Sweep3> = walls.loops.iter().flatten().filter_map(|piece| swept_at(*piece, z, cutter)).collect();
        let mut tops: Vec<f64> = along.iter().filter_map(|swept| left.top_under(swept)).collect();
        for swept in &along {
            left.cut(swept);
        }
        if let Box2::Spanned(over) = walls.region.outer.bounds() {
            tops.extend(left.sink(over, z, |p| walls.region.contains(p)));
        }
        tops.into_iter().reduce(f64::max)
    }

    /// THE ROOM OF `ask` WITH ITS OUTER WALL MOVED OUT for the rings, where that wall is the box the level was read in,
    /// in the air all round the material: so far that every ring in the material is a ring round the
    /// part: they come in from the outside, each along the part, the last along its wall. A room of no part at all is
    /// run from its outer wall in. `None` for any other room, and for an adaptive clearing, which comes in by itself.
    fn opened(&self, ask: RoomAsk<'_>, stands: &dyn Fn(Point2) -> bool) -> Result<Option<Opened>, RoughRefusal> {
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
        let corners =
            [wide.min, Point2 { x: wide.max.x, y: wide.min.y }, wide.max, Point2 { x: wide.min.x, y: wide.max.y }];
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let edges =
            sides.map(|(from, to)| TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag: () });
        let outer = Contour::new(edges.collect()).map_err(|_| RoughRefusal::Pocket(PocketRefusal::PieceNotLaid))?;
        let room = Region { outer, holes: room.holes.clone() };
        Ok(Some(Opened { room, go: RingsGo::Outward }))
    }

    /// The 2D pocket that clears a room in `layer`: come down to at a rapid as near the top of its material as the feed
    /// height stands over the top of the stock.
    fn pocket(&self, layer: Layer) -> Result<PocketJob<'static, ()>, RoughRefusal> {
        let Layer { above, z } = layer;
        let gap = (self.heights.feed() - self.heights.top()).max(self.tool.corner().mm);
        let spec =
            HeightsSpec { clearance: self.heights.clearance(), retract: self.heights.retract(), top: above, bottom: z };
        let heights = Heights::new(spec).and_then(|heights| heights.feeding_from((above + gap).min(spec.retract)));
        Ok(PocketJob {
            regions: &[],
            tool: self.tool,
            heights: heights.map_err(RoughRefusal::Input)?,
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
        })
    }

    /// The moves of `nodes` in their order, from the clearance and back to it.
    fn write(
        &self,
        writer: &mut ToolpathWriter,
        nodes: &[Node],
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), RoughRefusal> {
        let part = self.over_part()?;
        under_flight(&part, self.heights)
            .map_err(|TooHigh { part, feed }| RoughRefusal::PartOverRetract { part, feed })?;
        // a way low is not asked of the links: they read the part, and here the stock stands in the way too
        let links = Links { over: Over::new(&part, self.tolerance), heights: self.heights, low_within: None };
        let clearance = self.heights.clearance();
        let mut standing: Option<Standing> = None;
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
            let ends = job.lay_level(writer, &node.plan, node.layer, from).map_err(RoughRefusal::Move)?;
            let at = ends.or(node.at.begins).or(standing.map(|standing| standing.at));
            standing = at.map(|at| Standing { node: index, at });
        }
        links.away(writer).map_err(RoughRefusal::Move)
    }

    /// THE WAY OVER THE FLOOR JUST CLEARED from where the cutter stood to the start of `node`, asked to stay down
    /// ([`Between::StayDown`]): the centre kept in the room it stands in, all of it clear at its level, no longer than
    /// [`STAY_DOWN`]. `None` where the start is out of that room, or stands in material higher than the way.
    fn over_floor(&self, nodes: &[Node], stood: Standing, node: &Node) -> Option<FloorWay> {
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
struct RoomAt<'a> {
    ask: RoomAsk<'a>,
    level: usize,
}

/// A room opened for its rings.
struct Opened {
    room: Region<()>,
    go: RingsGo,
}

/// A way over a floor at the level `z`.
struct FloorWay {
    pieces: Vec<crate::piece::Piece>,
    z: f64,
}

/// The moves along `way` from where the cutter `stood`.
fn go(writer: &mut ToolpathWriter, way: &FloorWay, stood: Standing) -> Result<(), RoughRefusal> {
    let up = Motion::Line { to: Point3::at(stood.at, way.z), feed: FeedRef::Cut };
    push(writer, Move::new(MoveKind::LeadOut, up))?;
    run(writer, Along { kind: MoveKind::LeadIn, pieces: &way.pieces, z: way.z }).map_err(RoughRefusal::Move)
}

/// The move `step` written.
fn push(writer: &mut ToolpathWriter, step: Result<Move, MoveRefusal>) -> Result<(), RoughRefusal> {
    step.and_then(|step| writer.push(step)).map_err(RoughRefusal::Move)
}

/// Whether the roughing is still wanted: [`RoughRefusal::Stopped`] once `stopped` says it is not.
fn wanted(stopped: &dyn Fn() -> bool) -> Result<(), RoughRefusal> {
    if stopped() { Err(RoughRefusal::Stopped) } else { Ok(()) }
}

/// HOW FAR APART THE RINGS OF `tool` MAY STAND with no ridge between them higher than `ridge`, at a corner of theirs as
/// sharp as 60 deg, where a place stands as far from both as the rings from each other: the radius of the flat of the
/// tip, and past it what the round of its corner stands lower than the ridge by.
fn widest_step(tool: EndMill, ridge: Length) -> Length {
    let corner = tool.corner().mm;
    let up = corner - ridge.mm.min(corner);
    Length::mm(tool.flat_radius().mm + (corner * corner - up * up).sqrt())
}
