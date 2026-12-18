//! THE V-CARVING: the regions of letters and outlines cut by the flanks of a cone, each place as deep as the cone goes
//! touching both walls of its stroke there - a narrow stroke shallow, a wide one deep, a sharp corner up to its point.
//! The walls are walked place by place; at each the widest circle that touches the wall there and crosses no wall is
//! found, and the point of the cone runs at its centre, as deep as the cone is that wide. A corner of a stroke is gone
//! round on a fan of such circles. The circles are held to the radius of the cone at the bottom asked; a region wider
//! than that is cut to that depth along its walls, its floor cleared by the cone in rings of the 2D pocket close
//! enough to leave ridges no higher than [`RIDGE`]. The one job owned here: the moves of a V-carving.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, ContourRefusal, OffsetRefusal};
use qymcad_math::{Angle, Length, Point2, Point3, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::{Layer, layers, rapid};
use crate::entry::plunge;
use crate::pocket::Clearing;
use crate::tool::cone_rise;
use crate::{
    ConeSize, Direction, EndMill, Entry, FeedRef, FeedTable, FlatEndMillSize, Heights, InnerCorners, InputRefusal,
    Motion, Move, MoveKind, MoveRefusal, PocketJob, PocketRefusal, SpindleTurn, StepDown, Stepover, Toolpath,
    ToolpathWriter,
};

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
/// The highest ridge the cone leaves on a floor it clears, mm: the rings stand no further apart than the point reaches
/// at this height, as the middle of a floor is cut from one ring alone - 0.058 mm apart under a cone of 60 deg, so a
/// floor 115 mm across is cleared within the rings of a pocket, the ridges under the grain of wood.
const RIDGE: f64 = 0.1;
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
    /// A wall would be walked by more places than [`MOST_PLACES`].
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
    /// The floor of a region wider than the cone at the bottom was not cleared.
    Floor(PocketRefusal),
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
    into: Vec2,
}

impl<T: Copy> VCarveJob<'_, T> {
    /// THE TOOLPATH OF THE V-CARVING, region after region, the cutter up at the clearance between them: at every level
    /// from the top down, the point of the cone run round every wall of the region at the centres of the widest circles
    /// at its places, no deeper than the level; then the floor wider than the cone at the bottom cleared in rings.
    ///
    /// # Errors
    ///
    /// [`CarveRefusal::NoRegions`] for no region; [`CarveRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`] for
    /// a bottom deeper than the flanks of the cone, and the refusal of its sizes and of the step down;
    /// [`CarveRefusal::TooManyPlaces`] for walls past measure; [`CarveRefusal::Laid`], [`CarveRefusal::Offset`],
    /// [`CarveRefusal::Floor`] and [`CarveRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, CarveRefusal> {
        if self.regions.is_empty() {
            return Err(CarveRefusal::NoRegions);
        }
        let flanks = self.flanks()?;
        let levels = layers(self.heights, self.step_down).map_err(CarveRefusal::Input)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        for region in self.regions {
            let lined = lined(region).map_err(CarveRefusal::Laid)?;
            let walls = walls_carved(&lined, flanks)?;
            self.carve(&mut writer, &walls, &levels).map_err(CarveRefusal::Move)?;
            self.floor(&mut writer, region, flanks, &levels)?;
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

    /// The moves round `walls` at every level, the cutter up at the retract plane between them.
    fn carve(&self, writer: &mut ToolpathWriter, walls: &[Vec<Carved>], levels: &[Layer]) -> Result<(), MoveRefusal> {
        let top = self.heights.top();
        for layer in levels {
            for wall in walls {
                let at = |carved: &Carved| Point3::at(carved.at, (top - carved.depth).max(layer.z));
                // a wall the level above cut as deep as it goes has nothing at this one
                let Some(first) = wall.first().filter(|_| wall.iter().any(|c| top - c.depth < layer.above)) else {
                    continue;
                };
                writer.push(rapid(MoveKind::Rapid, Point3::at(first.at, self.heights.retract()))?)?;
                plunge(writer, at(first))?;
                for carved in wall.iter().skip(1).chain(std::iter::once(first)) {
                    writer.push(Move::new(MoveKind::Cut, Motion::Line { to: at(carved), feed: FeedRef::Cut })?)?;
                }
                writer.push(rapid(MoveKind::Retract, Point3::at(first.at, self.heights.retract()))?)?;
            }
        }
        Ok(())
    }

    /// The floor of `region` wider than the cone at the bottom, cleared at every level by the rings of the 2D pocket:
    /// the cone taken for a cutter as wide as it is at the bottom, its flat what leaves ridges of [`RIDGE`].
    fn floor(
        &self,
        writer: &mut ToolpathWriter,
        region: &Region<T>,
        flanks: Flanks,
        levels: &[Layer],
    ) -> Result<(), CarveRefusal> {
        let widest = Length::mm(flanks.widest);
        if region.shrunk(widest).map_err(CarveRefusal::Offset)?.is_empty() {
            return Ok(());
        }
        // how far off a ring the cone at the bottom stands within the ridge: the flat the pocket is told of
        let reach = (flanks.tip + RIDGE / flanks.rise).min(flanks.widest);
        let input = CarveRefusal::Input;
        let size = FlatEndMillSize {
            diameter: Length::mm(2.0 * flanks.widest),
            flutes: self.cone.flutes,
            flute_length: Length::mm(self.heights.depth().mm.max(tol::SAME_POINT.mm)),
        };
        let mill = EndMill::new(size).map_err(input)?;
        let corner = flanks.widest - reach;
        let tool =
            if corner > tol::SAME_POINT.mm { mill.with_corner(Length::mm(corner)).map_err(input)? } else { mill };
        let job = PocketJob {
            regions: core::slice::from_ref(region),
            tool,
            heights: self.heights,
            step_down: self.step_down,
            stepover: Stepover::new(Length::mm(reach)).map_err(input)?,
            clearing: crate::ClearBy::Rings,
            stock_to_leave: Length::mm(0.0),
            finish: None,
            entry: Entry::Plunge,
            corners: InnerCorners::Rounded,
            feeds: self.feeds,
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
        };
        job.clear(writer, Clearing { region, keep: flanks.widest, levels }).map_err(|refusal| match refusal {
            PocketRefusal::TooManyRings { most } => CarveRefusal::FloorTooWide { most },
            refusal @ (PocketRefusal::NoRegions
            | PocketRefusal::TooManySteps { .. }
            | PocketRefusal::NoRoomToEnter { .. }
            | PocketRefusal::ToolTooBig { .. }
            | PocketRefusal::HelixTooWide { .. }
            | PocketRefusal::Input(_)
            | PocketRefusal::Offset(_)
            | PocketRefusal::PieceNotLaid
            | PocketRefusal::Move(_)) => CarveRefusal::Floor(refusal),
        })
    }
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
/// next; at one that points out of it the way halfway between them, where the widest circle shrinks to the point.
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
            places.extend(fan(Turn { from, to }).into_iter().map(|into| Inward { at: line.from, into }));
        } else {
            places.push(Inward { at: line.from, into: halfway(Turn { from, to }) });
        }
        let stride = Stride { span: line.from.distance(line.to), step: SPACING };
        let count = steps_of(stride, PIECES).ok_or(CarveRefusal::TooManyPlaces { most: MOST_PLACES })?;
        places.extend(
            (1..count).map(|step| Inward { at: line.from.lerp(line.to, share(Share { step, of: count })), into: to }),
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
/// touching it at the same place; the point of the cone at its centre, as deep as the cone is that wide.
fn widest_at<T: Copy>(region: &Region<T>, place: Inward, flanks: Flanks) -> Carved {
    let centre = |radius: f64| place.at + place.into * radius;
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
