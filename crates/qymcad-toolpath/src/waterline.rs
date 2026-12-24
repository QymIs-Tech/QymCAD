//! The waterline: the steep walls of a part finished at levels of Z, the cutter run round every loop of the places its
//! tip may stand at the level - an outer wall, a cavity and an island in it alike, as the loops bound the free places
//! and not the part. The one job owned here: the moves of a waterline.
//!
//! The free places at a level ([`Dropped::free_at`]) are regions: every loop has the air on one side and the material
//! on the other, an outline of a region with the air inside it, a hole with the air outside. So one rule turns every
//! loop for the direction asked and lays its leads on the air, whichever wall of the part it runs along.
//!
//! A loop is cut into the stretches whose slope is asked ([`stretches`]); the stretches of the levels that stand under
//! one another are one wall ([`walls`]), cut from its top down before the next. From level to level the cutter stays
//! low where it is asked to and the way keeps off the part: down round a closed loop, across to the start of a stretch.

mod levels;
mod stretches;
mod walls;

use qymcad_curve2::OffsetSide;
use qymcad_math::{Length, Point2, Point3, Span2};

use crate::cut::{Layer, LoopDown, Stand, down_round, way_round};
use crate::entry::{Descent, RampOn, WayDown, go_down};
use crate::input::OverNumbers;
use crate::lead::{Leading, LedLoop, helix_down};
use crate::link::{Links, TooHigh, Went, away, under_flight};
use crate::over::Over;
use crate::piece::Piece;
use crate::surface::{Dropped, SurfaceRefusal};
use crate::{
    Between, Direction, Entry, FeedRef, FeedTable, Heights, InputRefusal, Leads, Motion, Move, MoveKind, MoveRefusal,
    SlopeRange, SpindleTurn, Toolpath, ToolpathWriter,
};

pub use levels::DownBy;
use levels::Level;
use walls::{Comes, Wall};

/// A waterline asked.
#[derive(Clone, Copy, Debug)]
pub struct WaterlineJob<'a> {
    /// The cutter over the part, with what it leaves on it; any that cuts by its side or its round tip.
    pub over: Dropped<'a>,
    /// The window the centre of the cutter is kept in, seen from above. Its edge is no wall: nothing is cut along it.
    pub window: Span2,
    /// The heights the tip rests at on the level faces of the part: a level is added at each, so a wall is cut down to
    /// its foot wherever it stands.
    pub floors: &'a [f64],
    /// The heights.
    pub heights: Heights,
    /// How far down each level stands from the one above.
    pub down: DownBy,
    /// The slopes cut.
    pub slopes: SlopeRange,
    /// How far a stretch goes on past where its slope ends, over what the pass of the gentle places cuts.
    pub overlap: Length,
    /// How near the part the path is laid.
    pub tolerance: Length,
    /// How the cutter goes down onto a wall.
    pub entry: Entry,
    /// The leads onto a loop and off it; a loop with no room for them has shorter ones, or none.
    pub leads: Leads,
    /// How the cutter goes from a level to the next.
    pub between: Between,
    /// The longest way it goes low from one stretch to the next.
    pub low_within: Length,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
}

/// Why a waterline was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaterlineRefusal {
    /// A value of the job is refused as an input.
    Input(InputRefusal),
    /// The part stands as high as the plane the cutter flies at or higher.
    PartOverRetract {
        /// The highest the tip runs, Z.
        part: f64,
        /// The height it feeds from, Z.
        feed: f64,
    },
    /// The part was not read at a level.
    Surface(SurfaceRefusal),
    /// No wall of the slopes asked stands between the top and the bottom.
    NothingSteep {
        /// The slopes asked.
        slopes: SlopeRange,
    },
    /// The asker let the path go before it was laid.
    Stopped,
    /// A loop was not laid as lines and arcs, which it always is: a fault of the strategy.
    PieceNotLaid,
    /// The strategy laid a move against the language of a toolpath: a fault of the strategy.
    Move(MoveRefusal),
}

impl From<SurfaceRefusal> for WaterlineRefusal {
    fn from(refusal: SurfaceRefusal) -> WaterlineRefusal {
        match refusal {
            SurfaceRefusal::Stopped => WaterlineRefusal::Stopped,
            other @ (SurfaceRefusal::NoTriangles
            | SurfaceRefusal::NotFinite { .. }
            | SurfaceRefusal::NoCutter
            | SurfaceRefusal::NoTolerance
            | SurfaceRefusal::NoBox
            | SurfaceRefusal::TooFine { .. }
            | SurfaceRefusal::LoopOpen
            | SurfaceRefusal::LoopNotLaid { .. }) => WaterlineRefusal::Surface(other),
        }
    }
}

impl WaterlineJob<'_> {
    /// THE TOOLPATH OF THE WATERLINE: wall after wall, each from its top level down; `stopped` is asked at every
    /// level laid and every wall cut.
    ///
    /// # Errors
    ///
    /// [`WaterlineRefusal::Input`] for a tolerance, an overlap or a way low not finite or below zero, a window not
    /// finite, or too many levels; [`WaterlineRefusal::PartOverRetract`] for a part as high as the cutter flies;
    /// [`WaterlineRefusal::Surface`] for a part not read;
    /// [`WaterlineRefusal::NothingSteep`] where no place of the slopes asked is met; [`WaterlineRefusal::Stopped`] once
    /// `stopped` says so; [`WaterlineRefusal::PieceNotLaid`] and [`WaterlineRefusal::Move`] for a fault of the
    /// strategy.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<Toolpath, WaterlineRefusal> {
        self.checked().map_err(WaterlineRefusal::Input)?;
        under_flight(&self.over, self.heights)
            .map_err(|TooHigh { part, feed }| WaterlineRefusal::PartOverRetract { part, feed })?;
        let over = Over::new(&self.over, self.tolerance);
        let levels = self.levels(over, stopped)?;
        let walls = walls::of(levels, self.slopes, self.over.cutter());
        if walls.is_empty() {
            return Err(WaterlineRefusal::NothingSteep { slopes: self.slopes });
        }
        let links = Links { over, heights: self.heights, low_within: self.between.low(self.low_within) };
        let mut writer = ToolpathWriter::new(self.feeds);
        for wall in walls {
            if stopped() {
                return Err(WaterlineRefusal::Stopped);
            }
            self.cut(&mut writer, &links, wall)?;
        }
        away(&mut writer, links.heights).map_err(WaterlineRefusal::Move)?;
        Ok(writer.finish())
    }

    /// The numbers of the job that no type of theirs checks.
    fn checked(&self) -> Result<(), InputRefusal> {
        if !self.floors.iter().all(|z| z.is_finite()) {
            return Err(InputRefusal::NotFinite);
        }
        let sizes = [self.overlap, self.low_within];
        OverNumbers { window: self.window, sizes: &sizes, tolerance: self.tolerance }.checked()
    }

    /// The side of the way of every loop the air is on, run the way round the direction asks: one for the outlines and
    /// the holes, as each is turned its own way round.
    fn air(&self) -> OffsetSide {
        let outline = Stand::Beside(OffsetSide::Left);
        outline.air(way_round(self.direction, self.spindle, outline)).unwrap_or(OffsetSide::Left)
    }

    /// The moves of one wall.
    fn cut(&self, writer: &mut ToolpathWriter, links: &Links<'_>, wall: Wall) -> Result<(), WaterlineRefusal> {
        for pass in walls::linked(wall, &self.linking(links)).ok_or(WaterlineRefusal::PieceNotLaid)? {
            let begins = pass.lap.begins().ok_or(WaterlineRefusal::PieceNotLaid)?;
            let come = match pass.comes {
                Comes::Round => self.come_round(writer, &pass.lap, pass.layer),
                Comes::Across => self.come_across(writer, links, Onto { lap: &pass.lap, begins, layer: pass.layer }),
            };
            come.and_then(|()| pass.lap.run_at(writer, pass.layer.z)).map_err(WaterlineRefusal::Move)?;
        }
        Ok(())
    }

    /// What the passes of a wall are joined by.
    fn linking<'b>(&self, links: &'b Links<'b>) -> walls::Linking<'b> {
        walls::Linking { links, leading: Leading { leads: self.leads, run: None, air: self.air() } }
    }

    /// Across at the level above onto the start of the loop, down round it; the way there is checked
    /// ([`walls::linked`]).
    fn come_round(&self, writer: &mut ToolpathWriter, lap: &LedLoop, layer: Layer) -> Result<(), MoveRefusal> {
        let Some(start) = lap.start() else { return Ok(()) };
        let Layer { above, z } = layer;
        let across = Motion::Line { to: Point3::at(start, above), feed: FeedRef::Cut };
        writer.push(Move::new(MoveKind::LeadIn, across)?)?;
        let descent = Descent { course: &lap.pieces, above, z, slope: self.entry.slope() };
        down_round(writer, self.entry, LoopDown { descent, start })
    }

    /// To where a loop is come onto: low from the pass before, else from above and down into the material as asked.
    fn come_across(&self, writer: &mut ToolpathWriter, links: &Links<'_>, onto: Onto<'_>) -> Result<(), MoveRefusal> {
        let Onto { lap, begins, layer: Layer { above, z } } = onto;
        if links.low(writer, Point3::at(begins, z))? == Went::Low {
            return Ok(());
        }
        links.above(writer, begins)?;
        let circle = self.circle(links.over, onto);
        let entry = match (self.entry, circle.is_empty()) {
            // no room for the helix beside this wall: down the slope of it along the lead or the loop
            (Entry::Helix(helix), true) => Entry::Ramp(helix.slope()),
            (entry, _) => entry,
        };
        let ramp_on = match (lap.leads.lead_in.as_slice(), lap.closes()) {
            ([], true) => RampOn::Loop(&lap.pieces),
            ([], false) => RampOn::Stretch(&lap.pieces),
            (lead, _) => RampOn::Stretch(lead),
        };
        // a ramp runs down along the loop from the level above: over a wall that leans, off it
        go_down(writer, WayDown { at: begins, above, z, entry, circle: &circle, ramp_on })
    }

    /// The circle of the helix down beside where a loop is come onto; none for another way down, or with no room.
    fn circle(&self, over: Over<'_>, onto: Onto<'_>) -> Vec<Piece> {
        let Entry::Helix(helix) = self.entry else { return Vec::new() };
        let first = onto.lap.pieces.first();
        let meet = first.and_then(|first| {
            Some(crate::entry::Meet { at: first.start(), way: first.way_at_start()?, air: self.air() })
        });
        let circle = meet.and_then(|meet| helix_down(helix, &onto.lap.leads.lead_in, meet)).unwrap_or_default();
        if over.level(&circle, onto.layer.z) { circle } else { Vec::new() }
    }
}

/// A loop about to be come onto.
#[derive(Clone, Copy)]
struct Onto<'a> {
    lap: &'a LedLoop,
    begins: Point2,
    layer: Layer,
}
