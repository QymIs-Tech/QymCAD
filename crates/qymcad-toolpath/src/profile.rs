//! The 2D profile: the cutter run along chains of plane curves, beside them or on them, level by level down to the
//! bottom, entered and left by leads, climb or conventional.
//!
//! The path of the cutter's centre is the chain offset by the radius of the cutter and the stock left, by THE offset of
//! the program ([`Contour::offset_joined`]), its convex joints rounded so the cutter rolls round a corner and stays at
//! its distance from the part everywhere. Lines and arcs stay lines and arcs to the post. The compensation is computed
//! here, never left to the controller (`G41`/`G42`).
//!
//! The way round follows from the side and the cut asked: with the spindle turning clockwise, climb milling keeps the
//! material on the right of the cutter's motion (the cutter on its left), so an outside loop runs clockwise and an
//! inside one counter-clockwise; conventional milling runs the other way, and a spindle turning counter-clockwise
//! turns both round.
//!
//! The moves of one chain: a rapid to the start of the lead at the clearance height, down to the retract height,
//! then for every level a plunge, the lead in, the loop or run, the lead out and a rapid up to the retract height;
//! after the chain up to the clearance height. A closed loop begins at the middle of its longest piece.

mod lead;
mod piece;

use qymcad_curve2::{Closure, Contour, LineJoints, Offset, OffsetRefusal, OffsetSide, Winding};
use qymcad_math::{Length, Point2, Point3, tol};

use crate::{
    ArcTo, FeedRef, FeedTable, FlatEndMill, Heights, InputRefusal, Lead, Leads, Motion, Move, MoveKind, MoveRefusal,
    SpindleTurn, StepDown, Toolpath, ToolpathWriter,
};
use lead::{Band, Meet, lead_in, lead_out};
use piece::{Piece, begun_mid_longest, pieces_of, reversed, turn_of};

/// Where the cutter runs relative to a chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Outside a closed chain: the outline of a part.
    Outside,
    /// Inside a closed chain: a hole, the wall of a pocket.
    Inside,
    /// On the chain, its centre on the curve: engraving, a slot the width of the cutter.
    On,
    /// To the left of the chain, looking along it: an open chain, or a closed one taken by its own way.
    Left,
    /// To the right of the chain, looking along it.
    Right,
}

/// How the cutter meets the material. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Direction {
    /// The teeth enter the material at its thickest: the material on the right of the motion for a spindle turning
    /// clockwise.
    Climb,
    /// The teeth enter the material at its thinnest: the material on the left of the motion for a spindle turning
    /// clockwise.
    Conventional,
}

/// What a 2D profile is asked with.
#[derive(Clone, Copy, Debug)]
pub struct ProfileJob<'a, T: Copy> {
    /// The chains to run along, in the order cut.
    pub chains: &'a [Contour<T>],
    /// Where the cutter runs relative to them.
    pub side: Side,
    /// The cutter.
    pub tool: FlatEndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How much material is left on the wall for a later pass: the cutter's centre stands its radius and this far
    /// from the chain. Below zero cuts past the chain (a fit); never on a chain run [`Side::On`].
    pub stock_to_leave: Length,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// The leads into and out of every pass.
    pub leads: Leads,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns, which decides the way round for a direction.
    pub spindle: SpindleTurn,
}

/// Whether the cutter runs a chain along its own way or against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Along the chain.
    Along,
    /// Against the chain.
    Against,
}

/// Where the cutter's centre stands relative to the chain it is laid from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    /// Beside the chain, on a side looking along it.
    Beside(OffsetSide),
    /// On the chain.
    Over,
}

/// The chain as it is offset: closed chains asked by outside or inside turned counter-clockwise, so the outside is
/// their right and the inside their left.
struct Laying<T: Copy> {
    base: Contour<T>,
    stand: Stand,
}

/// What the cutter runs round one offset loop or along one offset run, in the order it runs.
struct Course {
    /// The place of its chain in the list.
    chain: usize,
    pieces: Vec<Piece>,
    /// The side of the motion the air is on; `None` for a course run on the chain.
    air: Option<OffsetSide>,
}

/// The ends of the leads of one course at the level of a pass: where the cutter comes down and where it goes up.
struct Passway {
    leads: LeadPieces,
    down: Point2,
    up: Point2,
}

/// The pieces of the lead in and of the lead out of one course.
struct LeadPieces {
    lead_in: Vec<Piece>,
    lead_out: Vec<Piece>,
}

impl<T: Copy> ProfileJob<'_, T> {
    /// THE TOOLPATH OF THE PROFILE: every chain offset to its side, run level by level from the top to the bottom.
    ///
    /// # Errors
    ///
    /// [`ProfileRefusal::NoChains`] for no chain; [`ProfileRefusal::DeeperThanFlutes`] for a depth past the flutes;
    /// [`ProfileRefusal::StockOnCentreline`], [`ProfileRefusal::StockPastTool`] and
    /// [`ProfileRefusal::LeadOnCentreline`] for stock or leads the side cannot take;
    /// [`ProfileRefusal::SideOfOpenChain`] for outside or inside asked of an open chain; [`ProfileRefusal::ToolTooBig`] where nothing of a chain is left
    /// for the cutter; [`ProfileRefusal::LeadHitsPart`] for a lead that cuts into a chain;
    /// [`ProfileRefusal::Input`] for a stock not finite or too many passes; [`ProfileRefusal::Move`],
    /// [`ProfileRefusal::Offset`] and [`ProfileRefusal::PieceNotLaid`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, ProfileRefusal> {
        if self.chains.is_empty() {
            return Err(ProfileRefusal::NoChains);
        }
        let depth = self.heights.depth();
        if depth.mm > self.tool.flute_length().mm + tol::SAME_POINT.mm {
            return Err(ProfileRefusal::DeeperThanFlutes { depth, flute_length: self.tool.flute_length() });
        }
        let keep = self.keep()?;
        let levels = self.heights.levels(self.step_down).map_err(ProfileRefusal::Input)?;
        let mut courses: Vec<Course> = Vec::new();
        for (index, chain) in self.chains.iter().enumerate() {
            courses.extend(self.courses(index, chain, keep)?);
        }
        let band = self.band(keep)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        for course in &courses {
            let passway =
                self.passway(course, band.as_ref()).ok_or(ProfileRefusal::LeadHitsPart { chain: course.chain })?;
            self.run(&mut writer, course, &passway, &levels).map_err(ProfileRefusal::Move)?;
        }
        Ok(writer.finish())
    }

    /// The band the leads are checked against; `None` where both leads are direct and there is nothing to check.
    fn band(&self, keep: f64) -> Result<Option<Band<'_, T>>, ProfileRefusal> {
        match (self.leads.lead_in, self.leads.lead_out) {
            (Lead::Direct, Lead::Direct) => Ok(None),
            (Lead::Straight(_) | Lead::Arc(_), _) | (_, Lead::Straight(_) | Lead::Arc(_)) => {
                Band::of(self.chains, keep).map(Some)
            }
        }
    }

    /// How far the cutter's centre keeps from the chains: its radius and the stock for a side, nothing on the chain.
    fn keep(&self) -> Result<f64, ProfileRefusal> {
        let stock = self.stock_to_leave;
        if !stock.mm.is_finite() {
            return Err(ProfileRefusal::Input(InputRefusal::NotFinite));
        }
        match self.side {
            Side::On => {
                if stock.mm.abs() > tol::SAME_POINT.mm {
                    return Err(ProfileRefusal::StockOnCentreline { stock });
                }
                let direct = matches!((self.leads.lead_in, self.leads.lead_out), (Lead::Direct, Lead::Direct));
                if !direct {
                    return Err(ProfileRefusal::LeadOnCentreline);
                }
                Ok(0.0)
            }
            Side::Outside | Side::Inside | Side::Left | Side::Right => {
                let keep = self.tool.radius().mm + stock.mm;
                if keep <= tol::SAME_POINT.mm {
                    return Err(ProfileRefusal::StockPastTool { stock, radius: self.tool.radius() });
                }
                Ok(keep)
            }
        }
    }

    /// The chain turned for its side, and the side the cutter stands on.
    fn laying(&self, index: usize, chain: &Contour<T>) -> Result<Laying<T>, ProfileRefusal> {
        let closed_only = |stand: OffsetSide| match chain.closure() {
            Closure::Closed => {
                Ok(Laying { base: chain.canonical(Winding::CounterClockwise), stand: Stand::Beside(stand) })
            }
            Closure::Open => Err(ProfileRefusal::SideOfOpenChain { chain: index }),
        };
        match self.side {
            Side::Outside => closed_only(OffsetSide::Right),
            Side::Inside => closed_only(OffsetSide::Left),
            Side::Left => Ok(Laying { base: chain.clone(), stand: Stand::Beside(OffsetSide::Left) }),
            Side::Right => Ok(Laying { base: chain.clone(), stand: Stand::Beside(OffsetSide::Right) }),
            Side::On => Ok(Laying { base: chain.clone(), stand: Stand::Over }),
        }
    }

    /// The courses the cutter runs for one chain: one per loop or run of its offset, each in the way the direction
    /// asks, a closed one begun at the middle of its longest piece.
    fn courses(&self, index: usize, chain: &Contour<T>, keep: f64) -> Result<Vec<Course>, ProfileRefusal> {
        let laying = self.laying(index, chain)?;
        let laid: Vec<Contour<T>> = match laying.stand {
            Stand::Over => vec![laying.base.clone()],
            Stand::Beside(side) => laying
                .base
                .offset_joined(Offset { distance: Length::mm(keep), side }, LineJoints::Rounded)
                .map_err(|cause| match cause {
                    OffsetRefusal::PastRadius { .. } | OffsetRefusal::CollapsesToNothing => {
                        ProfileRefusal::ToolTooBig { chain: index, diameter: self.tool.diameter().length() }
                    }
                    OffsetRefusal::NotFinite => ProfileRefusal::Offset { chain: index, cause },
                })?,
        };
        laid.iter()
            .map(|along| self.course(index, along, laying.stand).ok_or(ProfileRefusal::PieceNotLaid { chain: index }))
            .collect()
    }

    /// The course of one loop or run `along` of the offset of the chain at `chain`, the cutter standing `stand`.
    /// The offset lays every loop the way its chain runs at the matching place, an island and a hole alike, so the
    /// cutter's side of each faces away from the chain (the probe of the hand of the wall holds it).
    fn course(&self, chain: usize, along: &Contour<T>, stand: Stand) -> Option<Course> {
        let way = self.way(stand);
        let pieces = pieces_of(along)?;
        let pieces = match way {
            Way::Along => pieces,
            Way::Against => reversed(&pieces)?,
        };
        let air = match stand {
            Stand::Over => None,
            Stand::Beside(side) => Some(match way {
                Way::Along => side,
                Way::Against => other(side),
            }),
        };
        Some(Course { chain, pieces: begun_mid_longest(pieces, along.closure())?, air })
    }

    /// The way round for the cutter standing `stand`: climb with a clockwise spindle keeps the cutter on the left of
    /// its motion, so a cutter left of its chain runs along it.
    fn way(&self, stand: Stand) -> Way {
        let climb_way = match stand {
            Stand::Beside(OffsetSide::Left) | Stand::Over => Way::Along,
            Stand::Beside(OffsetSide::Right) => Way::Against,
        };
        let turned =
            match (self.direction, self.spindle) {
                (Direction::Climb, SpindleTurn::Clockwise)
                | (Direction::Conventional, SpindleTurn::CounterClockwise) => Way::Along,
                (Direction::Conventional, SpindleTurn::Clockwise)
                | (Direction::Climb, SpindleTurn::CounterClockwise) => Way::Against,
            };
        match (climb_way, turned) {
            (Way::Along, Way::Along) | (Way::Against, Way::Against) => Way::Along,
            (Way::Along, Way::Against) | (Way::Against, Way::Along) => Way::Against,
        }
    }

    /// The leads of a course and where the cutter comes down and goes up; `None` where a lead cuts into a chain or
    /// the course has no way at an end.
    fn passway(&self, course: &Course, band: Option<&Band<'_, T>>) -> Option<Passway> {
        let first = *course.pieces.first()?;
        let last = *course.pieces.last()?;
        let leads = match course.air {
            None => LeadPieces { lead_in: Vec::new(), lead_out: Vec::new() },
            Some(air) => {
                let enter = Meet { at: first.start(), way: first.way_at_start()?, air };
                let leave = Meet { at: last.end(), way: last.way_at_end()?, air };
                LeadPieces {
                    lead_in: lead_in(self.leads.lead_in, enter)?,
                    lead_out: lead_out(self.leads.lead_out, leave)?,
                }
            }
        };
        let clear = |pieces: &[Piece]| pieces.is_empty() || band.is_some_and(|band| band.clears(pieces));
        if !(clear(&leads.lead_in) && clear(&leads.lead_out)) {
            return None;
        }
        let down = leads.lead_in.first().map_or(first.start(), |piece| piece.start());
        let up = leads.lead_out.last().map_or(last.end(), |piece| piece.end());
        Some(Passway { leads, down, up })
    }

    /// The moves of one course, every level.
    fn run(
        &self,
        writer: &mut ToolpathWriter,
        course: &Course,
        passway: &Passway,
        levels: &[f64],
    ) -> Result<(), MoveRefusal> {
        let clearance = self.heights.clearance();
        let retract = self.heights.retract();
        writer.push(rapid(MoveKind::Rapid, Point3::at(passway.down, clearance))?)?;
        writer.push(rapid(MoveKind::Rapid, Point3::at(passway.down, retract))?)?;
        for &z in levels {
            self.pass(writer, course, passway, z)?;
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(passway.up, clearance))?)?;
        Ok(())
    }

    /// The moves of one pass of a course at the level `z`: down from the retract plane, the lead in, the cut, the
    /// lead out and up to the retract plane.
    fn pass(&self, writer: &mut ToolpathWriter, course: &Course, passway: &Passway, z: f64) -> Result<(), MoveRefusal> {
        let retract = self.heights.retract();
        writer.push(rapid(MoveKind::Rapid, Point3::at(passway.down, retract))?)?;
        writer.push(Move::new(
            MoveKind::Plunge,
            Motion::Line { to: Point3::at(passway.down, z), feed: FeedRef::Plunge },
        )?)?;
        let fed_along = [
            Along { kind: MoveKind::LeadIn, pieces: &passway.leads.lead_in },
            Along { kind: MoveKind::Cut, pieces: &course.pieces },
            Along { kind: MoveKind::LeadOut, pieces: &passway.leads.lead_out },
        ];
        for along in fed_along {
            for piece in along.pieces {
                writer.push(fed(along.kind, *piece, z)?)?;
            }
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(passway.up, retract))?)?;
        Ok(())
    }
}

/// Pieces fed as one kind of move.
struct Along<'a> {
    /// The kind of every move along them.
    kind: MoveKind,
    /// The pieces, in the order run.
    pieces: &'a [Piece],
}

/// A rapid of `kind` to `to`.
fn rapid(kind: MoveKind, to: Point3) -> Result<Move, MoveRefusal> {
    Move::new(kind, Motion::Rapid { to })
}

/// The fed move of `kind` along `piece` at the level `z`, at the cutting feed.
fn fed(kind: MoveKind, piece: Piece, z: f64) -> Result<Move, MoveRefusal> {
    let to = Point3::at(piece.end(), z);
    let motion = match piece {
        Piece::Line(_) => Motion::Line { to, feed: FeedRef::Cut },
        Piece::Arc(arc) => {
            Motion::Arc { arc: ArcTo { to, centre: arc.centre, turn: turn_of(arc) }, feed: FeedRef::Cut }
        }
    };
    Move::new(kind, motion)
}

/// The other side.
fn other(side: OffsetSide) -> OffsetSide {
    match side {
        OffsetSide::Left => OffsetSide::Right,
        OffsetSide::Right => OffsetSide::Left,
    }
}

/// Why a profile was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProfileRefusal {
    /// No chain was given.
    NoChains,
    /// Outside or inside asked of an open chain, which has neither.
    SideOfOpenChain {
        /// The place of the chain in the list.
        chain: usize,
    },
    /// Nothing of a chain is left for the cutter: the inside is narrower than the cutter and the stock.
    ToolTooBig {
        /// The place of the chain in the list.
        chain: usize,
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// The offset of a chain was refused for a cause the job rules out (a distance or a chain not finite, both
    /// checked before): a fault of the strategy.
    Offset {
        /// The place of the chain in the list.
        chain: usize,
        /// Why the offset was refused.
        cause: OffsetRefusal,
    },
    /// Stock asked of a cutter run on the chain, which leaves none either side.
    StockOnCentreline {
        /// The stock asked.
        stock: Length,
    },
    /// Stock below zero by the radius of the cutter or more: the centre would stand on the chain or past it.
    StockPastTool {
        /// The stock asked.
        stock: Length,
        /// The radius of the cutter.
        radius: Length,
    },
    /// The depth runs past the flutes: the shank would rub the wall.
    DeeperThanFlutes {
        /// The depth asked.
        depth: Length,
        /// The flute length of the cutter.
        flute_length: Length,
    },
    /// A lead asked of a cutter run on the chain, which has no side away from the material.
    LeadOnCentreline,
    /// A lead of a course cuts into a chain, or is not laid at the end of the course (an end of no way, an arc of
    /// the lead not laid).
    LeadHitsPart {
        /// The place in the list of the chain whose course the lead belongs to.
        chain: usize,
    },
    /// A value of the job is refused as an input: the stock not finite, or heights and a step down not divided into
    /// passes.
    Input(InputRefusal),
    /// A piece of a course was not laid as a line or an arc of less than a whole turn, which the curves of an offset
    /// always are: a fault of the strategy.
    PieceNotLaid {
        /// The place of the chain in the list.
        chain: usize,
    },
    /// The strategy laid a move against the language of a toolpath: a fault of the strategy.
    Move(MoveRefusal),
}
