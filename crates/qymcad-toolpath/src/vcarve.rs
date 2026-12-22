//! THE V-CARVING: the regions of letters and outlines cut by the flanks of a cone, each place as deep as the cone goes
//! touching both walls of its stroke there - a narrow stroke shallow, a wide one deep, a sharp corner up to its point.
//! The walls are walked place by place; at each the widest circle that touches the wall there and crosses no wall is
//! found, and the point of the cone runs at its centre, as deep as the cone is that wide. A corner of a stroke is gone
//! round on a fan of such circles. The circles are held to the radius of the cone at the bottom asked; a region wider
//! than that is cut to that depth along its walls, its floor cleared at the bottom by rings and, where it is narrow,
//! along its centre line, close enough to leave ridges no higher than [`RIDGE`] and no loop round a crumb. The passes
//! over the floor hang on the walks of the walls ([`Loops`]): the cutter goes down once for every wall at a level and
//! passes from one to the next across the floor. The one job owned here: the moves of a V-carving.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, ContourRefusal, OffsetRefusal};
use qymcad_math::{Angle, Length, Point2, Point3, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::{Layer, down_over, layers, rapid};
use crate::entry::plunge;
use crate::tool::cone_rise;
use crate::{
    ConeSize, FeedRef, FeedTable, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal, StepDown, Toolpath,
    ToolpathWriter,
};

/// The passes over a floor joined into the walks of the walls.
mod joined;

use joined::{Come, Hanging, Loops, Step};

/// How far a curve of a wall strays from the lines it is walked along, mm: a letter of a font is cubic pieces, and
/// the distance to a line is exact and cheap where that to a cubic is a search; 0.005 mm puts the cone of 60 deg
/// 0.009 mm off its depth, under what a router holds.
const SAG: f64 = 0.005;
/// How far apart the places of a wall stand at most, mm: the point of the cone runs straight between their centres,
/// and 0.1 mm keeps that within 0.01 mm of the curve of the centres of a stroke 1 mm wide.
const SPACING: f64 = 0.1;
/// The widest turn between two circles of the fan round a corner, deg: 10 deg keeps the cone within 0.4 % of its
/// radius of the point of the corner.
const FAN_STEP: f64 = 10.0;
/// How close the widest circle at a place is found, mm: the depth within 0.0002 mm under a cone of 60 deg.
const FOUND: f64 = 1e-4;
/// How far a circle may cross a wall and still be taken as touching it, mm: the sag the walls are laid with, so a
/// curve laid as lines turns at its joints by no more than it strays.
const TOUCH: f64 = SAG;
/// How sharp a corner that points out of the region must turn for the cone to rise to the very point of it, deg. The
/// widest circle found there is let across the walls by [`TOUCH`], so at a corner of 90 deg it is 0.017 mm wide and at
/// one that turns by 45 deg 0.066 mm: the cone would stand 0.03 mm and 0.11 mm under the top at 60 deg. A curve laid
/// within [`SAG`] turns by less at its joints down to a radius of 0.15 mm.
const SHARP: f64 = 30.0;
/// The highest ridge the cone leaves on a floor it clears, mm: the rings stand no further apart than the point reaches
/// at this height, as the middle of a floor is cut from one ring alone - 0.058 mm under a cone of 60 deg, the ridges
/// under the grain of wood.
const RIDGE: f64 = 0.1;
/// How far apart the rings of a floor stand, as a share of the reach the cone leaves [`RIDGE`] at: the quarter left of
/// the reach takes a piece of a ring no higher than it off its own loop - the crumbs a ring leaves at a corner of a
/// stroke, 0.000 to 0.003 mm across in a letter of 8 mm, each else a plunge and a dot - at 4/3 the rings of a step of
/// the whole reach.
const RING_STEP: f64 = 0.75;
/// The most rings of a floor: under a sharp cone of 60 deg the rings stand 0.043 mm apart, ten thousand of them a floor
/// 0.87 m across, past the table of a router; more is a fault of the regions.
const MOST_RINGS: u32 = 10_000;
/// The widest a centre line runs and is still one place, mm: a piece no pass of which goes farther than this from its
/// middle is cut by the point of the cone standing there, three times the 0.01 mm a walk out and back stands apart.
const DOT: f64 = 0.03;
/// The most places a wall is walked by: a wall a hundred metres long at [`SPACING`]; more is a fault of the regions.
const MOST_PLACES: u32 = 1_000_000;
/// The most pieces of a line of a wall: one at least, a line of a wall as long as all of it at most.
const PIECES: CountRange = CountRange { min: 1, max: MOST_PLACES };
/// The most steps of the fan round a corner: a half turn at [`FAN_STEP`] and to spare.
const FAN_STEPS: CountRange = CountRange { min: 1, max: 36 };

/// A V-carving asked.
#[derive(Clone, Copy, Debug)]
pub struct VCarveJob<'a, T: Copy> {
    /// The regions carved, each its outline and its islands, in the plane of the cut, in the order cut.
    pub regions: &'a [Region<T>],
    /// The cone.
    pub cone: ConeSize,
    /// The heights: the top the walls stand at, the bottom the deepest the cone goes.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// The feeds the moves name.
    pub feeds: FeedTable,
}

/// Why a V-carving was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CarveRefusal {
    /// No region was given.
    NoRegions,
    /// A wall would be walked by more places than a wall a hundred metres long.
    TooManyPlaces {
        /// The most.
        most: u32,
    },
    /// A value refused as an input: the cone, the depth past its flanks, the step down.
    Input(InputRefusal),
    /// A wall was not laid as lines.
    Laid(ContourRefusal),
    /// A region was not shrunk to its floor.
    Offset(OffsetRefusal),
    /// The floor of a region wider than the cone at the bottom would take more rings than a pocket is cleared by.
    FloorTooWide {
        /// The most.
        most: u32,
    },
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// The cone as the carving reads it, mm.
#[derive(Clone, Copy, Debug)]
struct Flanks {
    /// The radius of the flat at its point.
    tip: f64,
    /// How much deeper its point stands for every mm wider: the cotangent of half its angle.
    rise: f64,
    /// The widest circle a place is carved by: the radius of the cone at the bottom asked.
    widest: f64,
}

impl Flanks {
    /// How deep the point of the cone goes for its flanks to stand at `radius` at the top.
    fn depth(self, radius: f64) -> f64 {
        (radius - self.tip).max(0.0) * self.rise
    }
}

/// One place the point of the cone passes: where, and how deep under the top.
#[derive(Clone, Copy, Debug)]
struct Carved {
    at: Point2,
    depth: f64,
}

/// A place of a wall and the way into the region from it.
#[derive(Clone, Copy, Debug)]
struct Inward {
    at: Point2,
    /// Of length one; `None` at a sharp corner that points out of the region, where the widest circle is the point.
    into: Option<Vec2>,
}

impl<T: Copy> VCarveJob<'_, T> {
    /// THE TOOLPATH OF THE V-CARVING, region after region, the cutter up at the clearance between them: at every level
    /// from the top down, the point of the cone run round every wall of the region at the centres of the widest circles
    /// at its places, no deeper than the level, going off across the floor wider than the cone at the bottom to every
    /// pass over it and back ([`Loops`]).
    ///
    /// # Errors
    ///
    /// [`CarveRefusal::NoRegions`] for no region; [`CarveRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`] for
    /// a bottom deeper than the flanks of the cone, and the refusal of its sizes and of the step down;
    /// [`CarveRefusal::TooManyPlaces`] for walls past measure, [`CarveRefusal::FloorTooWide`] for a floor past measure;
    /// [`CarveRefusal::Laid`], [`CarveRefusal::Offset`] and [`CarveRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, CarveRefusal> {
        if self.regions.is_empty() {
            return Err(CarveRefusal::NoRegions);
        }
        let flanks = self.flanks()?;
        let levels = layers(self.heights, self.step_down).map_err(CarveRefusal::Input)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        for region in self.regions {
            let lined = lined(region).map_err(CarveRefusal::Laid)?;
            let mut loops = Loops::of_walls(walls_carved(&lined, flanks)?, self.heights.depth().mm);
            self.floor(region, flanks, &mut loops)?;
            self.carve(&mut writer, &loops.walks(), &levels).map_err(CarveRefusal::Move)?;
        }
        Ok(writer.finish())
    }

    /// The cone read, its flanks long enough for the bottom asked.
    fn flanks(&self) -> Result<Flanks, CarveRefusal> {
        let depth = self.heights.depth();
        self.cone.reaches(depth).map_err(CarveRefusal::Input)?;
        let rise = cone_rise(self.cone.included);
        let tip = self.cone.tip.mm / 2.0;
        Ok(Flanks { tip, rise, widest: tip + depth.mm / rise })
    }

    /// The moves along `walks` at every level, the cutter up at the retract plane between them.
    fn carve(&self, writer: &mut ToolpathWriter, walks: &[Vec<Step>], levels: &[Layer]) -> Result<(), MoveRefusal> {
        let top = self.heights.top();
        for layer in levels {
            for walk in walks {
                let at = |carved: Carved| Point3::at(carved.at, (top - carved.depth).max(layer.z));
                // a walk the level above cut as deep as it goes has nothing at this one
                let deeper = |walk: &[Step]| walk.iter().any(|step| top - step.to.depth < layer.above);
                let Some(first) = walk.first().filter(|_| deeper(walk)) else { continue };
                let mut stands = at(first.to);
                down_over(writer, stands.flat(), self.heights)?;
                plunge(writer, stands)?;
                for step in walk.iter().skip(1) {
                    let to = at(step.to);
                    if to.distance(stands) <= tol::SAME_POINT.mm {
                        continue;
                    }
                    let kind = match step.come {
                        Come::Along => MoveKind::Cut,
                        Come::Across => MoveKind::LeadIn,
                    };
                    writer.push(Move::new(kind, Motion::Line { to, feed: FeedRef::Cut })?)?;
                    stands = to;
                }
                writer.push(rapid(MoveKind::Retract, Point3::at(stands.flat(), self.heights.retract()))?)?;
            }
        }
        Ok(())
    }

    /// THE PASSES OVER THE FLOOR of `region`: every place farther from its walls than the cone at the bottom is wide,
    /// brought within [`RIDGE`] of the bottom, piece by piece ([`Floor::passes_of`]), hung on the walks of its walls
    /// `loops` holds: they are the loops round its first pieces.
    fn floor(&self, region: &Region<T>, flanks: Flanks, loops: &mut Loops) -> Result<(), CarveRefusal> {
        let reach = (flanks.tip + RIDGE / flanks.rise).min(flanks.widest);
        let floor = Floor { reach, step: reach * RING_STEP, bottom: self.heights.depth().mm, flanks };
        let walls = loops.numbers();
        let first = shrunk(region, flanks.widest)?.into_iter();
        let mut left: Vec<Piece<T>> =
            first.map(|region| Piece { region, gap: Gap::OnWall, round: walls.clone() }).collect();
        for _ in 0..MOST_RINGS {
            if left.is_empty() {
                return Ok(());
            }
            let mut next = Vec::new();
            for piece in left {
                next.extend(floor.passes_of(piece, loops)?);
            }
            left = next;
        }
        Err(CarveRefusal::FloorTooWide { most: MOST_RINGS })
    }
}

/// How far a piece of a floor stands off the loops round it.
#[derive(Clone, Debug)]
enum Gap<T: Copy> {
    /// On them: a first piece, the walks of the walls round it.
    OnWall,
    /// A ring in: a piece of a ring, its own loop cut round it unless it is cut by its centre line.
    Ring {
        /// The piece it is a ring of: the floor between it and the loops round it.
        within: Region<T>,
    },
}

/// A piece of a floor yet to be cut.
struct Piece<T: Copy> {
    region: Region<T>,
    gap: Gap<T>,
    /// The loops round it, by their numbers in [`Loops`].
    round: Vec<usize>,
}

/// How a piece of a floor is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PieceIs {
    /// Left to the loop round it, which reaches all of it.
    Crumb,
    /// Along its centre line.
    CentreLine,
    /// By its own loop and the rings inside it.
    Ringed,
}

/// The floor of a V-carving as its passes read it, mm.
#[derive(Clone, Copy, Debug)]
struct Floor {
    /// How far off a pass the cone at the bottom leaves a ridge of [`RIDGE`].
    reach: f64,
    /// How far apart its rings stand.
    step: f64,
    /// How deep its bottom is under the top.
    bottom: f64,
    /// The cone.
    flanks: Flanks,
}

impl Floor {
    /// THE PASSES OF `piece` hung on the loops round it in `loops`; the pieces of the next ring given back. A piece no
    /// place of which stands farther than the reach from the loops round it is left to them - a crumb, else a loop of
    /// its own; one no place of which stands farther than two reaches from them is cut along its centre line - out
    /// along every branch and back, a loop only round an island it holds; a wider one gets its own loop (the walk of
    /// the walls for a first piece) and is shrunk by a ring.
    fn passes_of<T: Copy>(self, piece: Piece<T>, loops: &mut Loops) -> Result<Vec<Piece<T>>, CarveRefusal> {
        let kind = self.kind_of(&piece)?;
        let Piece { region, gap, round } = piece;
        let floor = match &gap {
            Gap::OnWall => &region,
            Gap::Ring { within } => within,
        };
        match kind {
            PieceIs::Crumb => Ok(Vec::new()),
            PieceIs::CentreLine => {
                for walk in self.centre_line(&region)? {
                    loops.hang(Hanging { places: from_most_room(walk, floor), floor, round: &round });
                }
                Ok(Vec::new())
            }
            PieceIs::Ringed => {
                let round = match gap {
                    Gap::OnWall => round,
                    Gap::Ring { .. } => {
                        let own = self.loops(&region)?.into_iter();
                        own.filter_map(|places| loops.hang(Hanging { places, floor, round: &round })).collect()
                    }
                };
                let inner = shrunk(&region, self.step)?.into_iter();
                let ringed =
                    |inner| Piece { region: inner, gap: Gap::Ring { within: region.clone() }, round: round.clone() };
                Ok(inner.map(ringed).collect())
            }
        }
    }

    /// How `piece` is cut: by rings where a place of it stands farther than two reaches from the loops round it, along
    /// its centre line where one stands farther than the reach, left to those loops else.
    fn kind_of<T: Copy>(self, piece: &Piece<T>) -> Result<PieceIs, CarveRefusal> {
        let off = match piece.gap {
            Gap::OnWall => 0.0,
            Gap::Ring { .. } => self.step,
        };
        if !shrunk(&piece.region, 2.0 * self.reach - off)?.is_empty() {
            Ok(PieceIs::Ringed)
        } else if !shrunk(&piece.region, self.reach - off)?.is_empty() {
            Ok(PieceIs::CentreLine)
        } else {
            Ok(PieceIs::Crumb)
        }
    }

    /// The walk along the centre line of `piece` at the bottom: the walk of its walls with the circles grown to its
    /// middle, two reaches wide at most.
    fn centre_line<T: Copy>(self, piece: &Region<T>) -> Result<Vec<Vec<Carved>>, CarveRefusal> {
        let lined = lined(piece).map_err(CarveRefusal::Laid)?;
        let middle = Flanks { widest: 2.0 * self.reach, ..self.flanks };
        let walks = walls_carved(&lined, middle)?;
        Ok(walks.into_iter().map(|walk| walk.into_iter().map(|c| self.at_bottom(c.at)).collect()).collect())
    }

    /// The loops round `piece` at the bottom: its outline and every island, laid as lines.
    fn loops<T: Copy>(self, piece: &Region<T>) -> Result<Vec<Vec<Carved>>, CarveRefusal> {
        let lined = lined(piece).map_err(CarveRefusal::Laid)?;
        let walls = std::iter::once(&lined.outer).chain(&lined.holes);
        let around = |contour: &Contour<T>| -> Vec<Carved> {
            contour.edges().iter().filter_map(Line::of).map(|line| self.at_bottom(line.from)).collect()
        };
        Ok(walls.map(around).collect())
    }

    /// The point of the cone at `at`, at the bottom.
    fn at_bottom(self, at: Point2) -> Carved {
        Carved { at, depth: self.bottom }
    }
}

/// `walk` begun at its place of most room in `floor`, and that place alone where the whole walk stays within [`DOT`] of
/// it. A centre line may begin at a corner of the floor, where a loop round the floor passes on the slope of a wall and
/// no place at the bottom is as near as the walls; at the place of most room one always is.
fn from_most_room<T: Copy>(mut walk: Vec<Carved>, floor: &Region<T>) -> Vec<Carved> {
    let mut most = f64::NEG_INFINITY;
    let mut begin = 0;
    for (index, carved) in walk.iter().enumerate() {
        let room = floor.distance_to(carved.at).unwrap_or(0.0);
        if room > most {
            most = room;
            begin = index;
        }
    }
    walk.rotate_left(begin);
    let near = |first: &Carved| walk.iter().all(|carved| carved.at.distance(first.at) < DOT);
    if walk.first().is_some_and(near) {
        walk.truncate(1);
    }
    walk
}

/// `piece` shrunk by `by` mm.
fn shrunk<T: Copy>(piece: &Region<T>, by: f64) -> Result<Vec<Region<T>>, CarveRefusal> {
    piece.shrunk(Length::mm(by)).map_err(CarveRefusal::Offset)
}

/// `region` with its walls laid as lines ([`Contour::as_lines`]).
fn lined<T: Copy>(region: &Region<T>) -> Result<Region<T>, ContourRefusal> {
    let sag = Length::mm(SAG);
    let holes = region.holes.iter().map(|hole| hole.as_lines(sag)).collect::<Result<Vec<_>, _>>()?;
    Ok(Region { outer: region.outer.as_lines(sag)?, holes })
}

/// Which way the region lies from a wall, looking along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Within {
    /// On its left: the outline, counter-clockwise.
    Left,
    /// On its right: an island, counter-clockwise too.
    Right,
}

/// A wall of a region and the side the region lies on.
#[derive(Clone, Copy, Debug)]
struct Wall<'a, T: Copy> {
    contour: &'a Contour<T>,
    within: Within,
}

/// THE PLACES THE POINT OF THE CONE PASSES round every wall of `region` (laid as lines), the outline first.
fn walls_carved<T: Copy>(region: &Region<T>, flanks: Flanks) -> Result<Vec<Vec<Carved>>, CarveRefusal> {
    let outline = Wall { contour: &region.outer, within: Within::Left };
    let walls =
        std::iter::once(outline).chain(region.holes.iter().map(|contour| Wall { contour, within: Within::Right }));
    let mut carved = Vec::new();
    for wall in walls {
        let places = places_of(wall)?;
        carved.push(places.into_iter().map(|place| widest_at(region, place, flanks)).collect());
    }
    Ok(carved)
}

/// THE PLACES OF A WALL laid as lines, each with the way into the region: along every line at most [`SPACING`]
/// apart, the normal of the line; at a corner that points into the region a fan of ways from one line's normal to the
/// next; at one that points out of it the way halfway between them, where the widest circle shrinks to the point - and
/// no way at all at one that turns by [`SHARP`] or more, whose circle is the point itself.
fn places_of<T: Copy>(wall: Wall<'_, T>) -> Result<Vec<Inward>, CarveRefusal> {
    let Wall { contour, within } = wall;
    let lines: Vec<Line> = contour.edges().iter().filter_map(Line::of).collect();
    let inward = |along: Vec2| match within {
        Within::Left => along.left(),
        Within::Right => -along.left(),
    };
    let mut places = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(before) = lines.get(index.checked_sub(1).unwrap_or(lines.len().saturating_sub(1))) else { continue };
        let was = before.way;
        let goes = line.way;
        let from = inward(was);
        let to = inward(goes);
        let turn = was.turn_to(goes).to_radians();
        let into_region = match within {
            Within::Left => turn < 0.0,
            Within::Right => turn > 0.0,
        };
        if into_region {
            places.extend(fan(Turn { from, to }).into_iter().map(|into| Inward { at: line.from, into: Some(into) }));
        } else if turn.abs() >= SHARP.to_radians() {
            places.push(Inward { at: line.from, into: None });
        } else {
            places.push(Inward { at: line.from, into: Some(halfway(Turn { from, to })) });
        }
        let stride = Stride { span: line.from.distance(line.to), step: SPACING };
        let count = steps_of(stride, PIECES).ok_or(CarveRefusal::TooManyPlaces { most: MOST_PLACES })?;
        places.extend(
            (1..count)
                .map(|step| Inward { at: line.from.lerp(line.to, share(Share { step, of: count })), into: Some(to) }),
        );
        if places.len() > usize::try_from(MOST_PLACES).unwrap_or(usize::MAX) {
            return Err(CarveRefusal::TooManyPlaces { most: MOST_PLACES });
        }
    }
    Ok(places)
}

/// The share of its step in its count of pieces.
fn share(share: Share) -> f64 {
    f64::from(share.step) / f64::from(share.of)
}

/// A step of a count of them.
#[derive(Clone, Copy)]
struct Share {
    step: u32,
    of: u32,
}

/// A turn from one way to another, both of length one.
#[derive(Clone, Copy)]
struct Turn {
    from: Vec2,
    to: Vec2,
}

/// The ways of the fan from `from` to `to`, both of length one, the shorter way round, no two more than [`FAN_STEP`]
/// apart; both ends among them.
fn fan(turned: Turn) -> Vec<Vec2> {
    let Turn { from, to } = turned;
    let turn = from.turn_to(to).to_radians();
    let stride = Stride { span: turn.abs(), step: FAN_STEP.to_radians() };
    let count = steps_of(stride, FAN_STEPS).unwrap_or(FAN_STEPS.max);
    (0..=count)
        .map(|step| {
            let heading = from.heading().to_radians() + turn * share(Share { step, of: count });
            Vec2::at_heading(Angle::radians(heading))
        })
        .collect()
}

/// The way halfway between `from` and `to`, of length one; `from` where they stand opposite.
fn halfway(turned: Turn) -> Vec2 {
    let Turn { from, to } = turned;
    (from + to).unit().map_or(from, qymcad_math::Unit2::get)
}

/// A line of a wall: its ends, and the way it runs, of length one.
#[derive(Clone, Copy, Debug)]
struct Line {
    from: Point2,
    to: Point2,
    way: Vec2,
}

impl Line {
    /// The line `edge` lays, `None` for one of no length.
    fn of<T: Copy>(edge: &qymcad_curve2::TaggedEdge<T>) -> Option<Line> {
        let ends = edge.curve.ends()?;
        let way = edge.curve.tangent(0.0)?.get();
        Some(Line { from: ends.start, to: ends.end, way })
    }
}

/// THE WIDEST CIRCLE AT `place`: touching the wall there, its centre on the way in, crossing no wall of `region`, no
/// wider than the cone at the bottom - found by halving, for a circle that crosses no wall holds every narrower one
/// touching it at the same place; the point of the cone at its centre, as deep as the cone is that wide. A place with
/// no way into the region is cut at the top.
fn widest_at<T: Copy>(region: &Region<T>, place: Inward, flanks: Flanks) -> Carved {
    let Some(into) = place.into else { return Carved { at: place.at, depth: 0.0 } };
    let centre = |radius: f64| place.at + into * radius;
    let free = |radius: f64| region.distance_to(centre(radius)).is_some_and(|gap| gap >= radius - TOUCH);
    let radius = if free(flanks.widest) {
        flanks.widest
    } else {
        let mut low = 0.0;
        let mut high = flanks.widest;
        while high - low > FOUND {
            let middle = f64::midpoint(low, high);
            if free(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    };
    Carved { at: centre(radius), depth: flanks.depth(radius) }
}
