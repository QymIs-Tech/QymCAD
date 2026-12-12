//! The 2D pocket: the material inside a region - an outline less its islands - cleared down to a depth, level by level,
//! the cutter running rings of the region shrunk by its radius, then by every stepover more, from the innermost out.
//! The one job owned here: the moves of a pocket.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, OffsetRefusal, OffsetSide};
use qymcad_math::{Length, Point3, tol};

use crate::cut::{Stand, Way, fed, rapid, way_round};
use crate::piece::{Piece, begun_mid_longest, pieces_of, reversed};
use crate::{
    Direction, FeedRef, FeedTable, FlatEndMill, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal,
    SpindleTurn, StepDown, Toolpath, ToolpathWriter,
};

/// The most rings a pocket is cleared by: a region a thousand times its stepover across, past any part of a router's
/// table cleared by a cutter of a millimetre; more is a stepover typed far too small.
const MOST_RINGS: usize = 1000;

/// A 2D pocket asked.
#[derive(Clone, Copy, Debug)]
pub struct PocketJob<'a, T: Copy> {
    /// The region cleared: its outline and its islands, in the plane of the cut.
    pub region: &'a Region<T>,
    /// The cutter.
    pub tool: FlatEndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How far each ring stands from the one before: at most the cutter's radius, so the whole region is cleared.
    pub stepover: Length,
    /// How much material is left on the walls and round the islands.
    pub stock_to_leave: Length,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns, which decides the way round for a direction.
    pub spindle: SpindleTurn,
}

/// One loop the cutter runs round at every level, in the order it runs.
struct Ring {
    pieces: Vec<Piece>,
}

impl<T: Copy> PocketJob<'_, T> {
    /// THE TOOLPATH OF THE POCKET: the region shrunk by the cutter's radius and the stock, then by every stepover more
    /// until nothing is left; at every level from the top down, each loop of every ring run from the innermost ring
    /// out - an outline with the cutter on its inside, an island with the cutter outside it - the way round the
    /// direction asks, the cutter plunging at the start of a loop and rising to the retract plane at its end. With the
    /// stepover at most the radius, every place of the region the cutter can reach is cut.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::DeeperThanFlutes`], [`PocketRefusal::StepoverPastRadius`],
    /// [`PocketRefusal::StepoverNotPositive`], [`PocketRefusal::StockPastTool`] for values the pocket cannot take;
    /// [`PocketRefusal::ToolTooBig`] where nothing of the region is left for the cutter;
    /// [`PocketRefusal::TooManyRings`] for a stepover far too small; [`PocketRefusal::Input`] for too many passes;
    /// [`PocketRefusal::Offset`], [`PocketRefusal::PieceNotLaid`] and [`PocketRefusal::Move`] for a fault of the
    /// strategy.
    pub fn toolpath(&self) -> Result<Toolpath, PocketRefusal> {
        let depth = self.heights.depth();
        if depth.mm > self.tool.flute_length().mm + tol::SAME_POINT.mm {
            return Err(PocketRefusal::DeeperThanFlutes { depth, flute_length: self.tool.flute_length() });
        }
        let radius = self.tool.radius();
        if !self.stepover.mm.is_finite() || self.stepover.mm <= tol::SAME_POINT.mm {
            return Err(PocketRefusal::StepoverNotPositive { stepover: self.stepover });
        }
        if self.stepover.mm > radius.mm + tol::SAME_POINT.mm {
            return Err(PocketRefusal::StepoverPastRadius { stepover: self.stepover, radius });
        }
        let stock = self.stock_to_leave;
        if !stock.mm.is_finite() {
            return Err(PocketRefusal::Input(InputRefusal::NotFinite));
        }
        let keep = radius.mm + stock.mm;
        if keep <= tol::SAME_POINT.mm {
            return Err(PocketRefusal::StockPastTool { stock, radius });
        }
        let levels = self.heights.levels(self.step_down).map_err(PocketRefusal::Input)?;
        let rings = self.rings(keep)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        self.cut(&mut writer, &rings, &levels).map_err(PocketRefusal::Move)?;
        Ok(writer.finish())
    }

    /// The loops of every ring, the innermost ring first: the region shrunk by `keep`, then by every stepover more.
    fn rings(&self, keep: f64) -> Result<Vec<Ring>, PocketRefusal> {
        let mut by_ring: Vec<Vec<Ring>> = Vec::new();
        for place in 0..=MOST_RINGS {
            let distance = keep + self.stepover.mm * f64::from(qymcad_value::count32(place));
            let shrunk = self.region.shrunk(Length::mm(distance)).map_err(PocketRefusal::Offset)?;
            if shrunk.is_empty() {
                if by_ring.is_empty() {
                    return Err(PocketRefusal::ToolTooBig { diameter: self.tool.diameter().length() });
                }
                by_ring.reverse();
                return Ok(by_ring.into_iter().flatten().collect());
            }
            let mut loops = Vec::new();
            for region in &shrunk {
                // an outline counter-clockwise has the material it bounds on its left; an island, turned the same way,
                // on its right
                loops.push(self.ring(&region.outer, Stand::Beside(OffsetSide::Left))?);
                for hole in &region.holes {
                    loops.push(self.ring(hole, Stand::Beside(OffsetSide::Right))?);
                }
            }
            by_ring.push(loops);
        }
        Err(PocketRefusal::TooManyRings { most: qymcad_value::count32(MOST_RINGS) })
    }

    /// The loop `along`, the cutter standing `stand` of it, run the way round the direction asks from the middle of its
    /// longest piece.
    fn ring(&self, along: &Contour<T>, stand: Stand) -> Result<Ring, PocketRefusal> {
        let pieces = pieces_of(along).ok_or(PocketRefusal::PieceNotLaid)?;
        let pieces = match way_round(self.direction, self.spindle, stand) {
            Way::Along => pieces,
            Way::Against => reversed(&pieces).ok_or(PocketRefusal::PieceNotLaid)?,
        };
        let pieces = begun_mid_longest(pieces, Closure::Closed).ok_or(PocketRefusal::PieceNotLaid)?;
        Ok(Ring { pieces })
    }

    /// The moves: down to the retract plane over the first loop, every level of every loop, up to the clearance.
    fn cut(&self, writer: &mut ToolpathWriter, rings: &[Ring], levels: &[f64]) -> Result<(), MoveRefusal> {
        let clearance = self.heights.clearance();
        let retract = self.heights.retract();
        let Some(first) = rings.first().and_then(|ring| ring.pieces.first()) else { return Ok(()) };
        writer.push(rapid(MoveKind::Rapid, Point3::at(first.start(), clearance))?)?;
        let mut last = first.start();
        for &z in levels {
            for ring in rings {
                let Some(start) = ring.pieces.first() else { continue };
                let Some(end) = ring.pieces.last() else { continue };
                writer.push(rapid(MoveKind::Rapid, Point3::at(start.start(), retract))?)?;
                writer.push(Move::new(
                    MoveKind::Plunge,
                    Motion::Line { to: Point3::at(start.start(), z), feed: FeedRef::Plunge },
                )?)?;
                for piece in &ring.pieces {
                    writer.push(fed(MoveKind::Cut, *piece, z)?)?;
                }
                writer.push(rapid(MoveKind::Retract, Point3::at(end.end(), retract))?)?;
                last = end.end();
            }
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(last, clearance))?)?;
        Ok(())
    }
}

/// Why a pocket was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PocketRefusal {
    /// The depth runs past the flutes of the cutter.
    DeeperThanFlutes {
        /// The depth.
        depth: Length,
        /// The length of the flutes.
        flute_length: Length,
    },
    /// The stepover is zero, below it or not a number.
    StepoverNotPositive {
        /// The stepover.
        stepover: Length,
    },
    /// The stepover runs past the cutter's radius: corners of material would be left between the rings.
    StepoverPastRadius {
        /// The stepover.
        stepover: Length,
        /// The radius.
        radius: Length,
    },
    /// The stock takes the cutter's centre past the walls.
    StockPastTool {
        /// The stock.
        stock: Length,
        /// The radius.
        radius: Length,
    },
    /// Nothing of the region is left for a cutter of this diameter.
    ToolTooBig {
        /// The diameter.
        diameter: Length,
    },
    /// More rings than a pocket is cleared by: a stepover far too small.
    TooManyRings {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// The region was not offset.
    Offset(OffsetRefusal),
    /// A ring was not laid as pieces: a fault of the strategy.
    PieceNotLaid,
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}
