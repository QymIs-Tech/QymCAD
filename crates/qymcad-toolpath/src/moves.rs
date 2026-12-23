//! The moves of one cutter and the toolpath of one operation: where the cutter goes, what that move does for the
//! cut, and which feed it runs at.
//!
//! A move says where the cutter goes, never how a controller is told: G0, G1, G2 and G3 are the post's words. Every
//! coordinate is absolute millimetres in the frame of the setup. An arc lies in the XY plane about a centre given
//! absolutely; a change of Z along it makes a helix. A move names a feed by reference ([`FeedRef`]), read from the
//! [`FeedTable`] of its toolpath, so a feed changed in the operation changes no move and a post writes `F` only where
//! the rate changes.
//!
//! A whole circle is never one move: its two ends are one point, which one controller reads as a whole turn and
//! another as no move at all. A strategy lays a circle as two halves, and [`ToolpathWriter::push`] refuses the rest.

use qymcad_curve2::{Arc2, Ends2, Winding};
use qymcad_math::{Length, Point2, Point3, tol};

use crate::Feed;
use crate::compensation::{CompSide, CompSpan, SpanPlaces, ToldStep};

/// What a move does for the cut. Read by the post (a comment, a modal feed), the picture (a colour per kind), the
/// estimate of the time and the checks before output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    /// A rapid through the air: to the start, across between chains, down to the retract height.
    Rapid,
    /// The cutter cuts along the wall or the floor.
    Cut,
    /// Straight down into the material.
    Plunge,
    /// Down into the material along a slope or a helix.
    Ramp,
    /// The approach at the level of a pass, from the air to the wall.
    LeadIn,
    /// The departure at the level of a pass, from the wall to the air.
    LeadOut,
    /// Up out of the material, at the end of a pass or of a chain.
    Retract,
}

/// Which feed of its toolpath a fed move runs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeedRef {
    /// The feed along the cut, the leads included.
    Cut,
    /// The feed down into the material.
    Plunge,
}

/// The feeds a toolpath's references read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedTable {
    /// The feed along the cut.
    pub cut: Feed,
    /// The feed down into the material.
    pub plunge: Feed,
}

impl FeedTable {
    /// The feed `which` names.
    #[must_use]
    pub fn feed(self, which: FeedRef) -> Feed {
        match which {
            FeedRef::Cut => self.cut,
            FeedRef::Plunge => self.plunge,
        }
    }
}

/// An arc in the XY plane from where the cutter stands to `to`, about `centre`, turning `turn`; Z runs evenly from
/// the start to `to.z` along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcTo {
    /// Where the arc ends.
    pub to: Point3,
    /// The centre, absolute, in the XY plane.
    pub centre: Point2,
    /// The way it turns seen from +Z.
    pub turn: Winding,
}

impl ArcTo {
    /// The arc seen from above as the exact plane curve it runs on, from `from`: THE reading of an arc move as a
    /// curve, for the picture, its length and the checks. `None` where the start stands on the centre.
    #[must_use]
    pub fn curve(&self, from: Point3) -> Option<Arc2> {
        Arc2::from_ends(self.centre, Ends2 { start: from.flat(), end: self.to.flat() }, self.turn)
    }
}

/// How a move goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// As fast as the machine goes, through the air; the path between the ends is the controller's.
    Rapid {
        /// Where it ends.
        to: Point3,
    },
    /// A straight line at a feed.
    Line {
        /// Where it ends.
        to: Point3,
        /// The feed it runs at.
        feed: FeedRef,
    },
    /// An arc at a feed.
    Arc {
        /// The arc.
        arc: ArcTo,
        /// The feed it runs at.
        feed: FeedRef,
    },
}

/// The shape of a motion, without its numbers: what a refusal names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MotionShape {
    /// A rapid.
    Rapid,
    /// A straight feed.
    Line,
    /// An arc.
    Arc,
}

impl Motion {
    /// Where the motion ends.
    #[must_use]
    pub fn to(&self) -> Point3 {
        match self {
            Motion::Rapid { to } | Motion::Line { to, .. } => *to,
            Motion::Arc { arc, .. } => arc.to,
        }
    }

    /// The shape of the motion.
    #[must_use]
    pub fn shape(&self) -> MotionShape {
        match self {
            Motion::Rapid { .. } => MotionShape::Rapid,
            Motion::Line { .. } => MotionShape::Line,
            Motion::Arc { .. } => MotionShape::Arc,
        }
    }

    /// The feed the motion runs at; `None` for a rapid.
    #[must_use]
    pub fn feed(&self) -> Option<FeedRef> {
        match self {
            Motion::Rapid { .. } => None,
            Motion::Line { feed, .. } | Motion::Arc { feed, .. } => Some(*feed),
        }
    }

    /// Whether every number of the motion is finite.
    fn is_finite(&self) -> bool {
        match self {
            Motion::Rapid { to } | Motion::Line { to, .. } => to.is_finite(),
            Motion::Arc { arc, .. } => arc.to.is_finite() && arc.centre.is_finite(),
        }
    }
}

/// One move of the cutter: what it does for the cut and how it goes. Made only by [`Move::new`], which holds the kind
/// and the motion to each other: a rapid is a rapid motion, a plunge a straight one, a retract a rapid or a straight
/// one, and the cut, the ramp and the leads a straight or an arc at a feed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    kind: MoveKind,
    motion: Motion,
}

impl Move {
    /// The move of `kind` going by `motion`.
    ///
    /// # Errors
    ///
    /// [`MoveRefusal::NotFinite`] for a number that is not finite, [`MoveRefusal::KindAndMotion`] for a motion the
    /// kind does not go by.
    pub fn new(kind: MoveKind, motion: Motion) -> Result<Move, MoveRefusal> {
        if !motion.is_finite() {
            return Err(MoveRefusal::NotFinite);
        }
        let shape = motion.shape();
        let fits = match kind {
            MoveKind::Rapid => shape == MotionShape::Rapid,
            MoveKind::Retract => matches!(shape, MotionShape::Rapid | MotionShape::Line),
            MoveKind::Plunge => shape == MotionShape::Line,
            MoveKind::Cut | MoveKind::Ramp | MoveKind::LeadIn | MoveKind::LeadOut => {
                matches!(shape, MotionShape::Line | MotionShape::Arc)
            }
        };
        if fits { Ok(Move { kind, motion }) } else { Err(MoveRefusal::KindAndMotion { kind, motion: shape }) }
    }

    /// The move carried by `map` in XY, its Z, its kind, its feed and its way round kept.
    pub(crate) fn carried(self, map: qymcad_curve2::Map2) -> Move {
        let to = |p: Point3| map.point_over(p);
        let motion = match self.motion {
            Motion::Rapid { to: end } => Motion::Rapid { to: to(end) },
            Motion::Line { to: end, feed } => Motion::Line { to: to(end), feed },
            Motion::Arc { arc, feed } => {
                Motion::Arc { arc: ArcTo { to: to(arc.to), centre: map.point(arc.centre), turn: arc.turn }, feed }
            }
        };
        Move { kind: self.kind, motion }
    }

    /// What the move does for the cut.
    #[must_use]
    pub fn kind(&self) -> MoveKind {
        self.kind
    }

    /// How the move goes.
    #[must_use]
    pub fn motion(&self) -> &Motion {
        &self.motion
    }

    /// Where the move ends.
    #[must_use]
    pub fn to(&self) -> Point3 {
        self.motion.to()
    }
}

/// Where a move starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    /// Nobody knows: the first move of a toolpath, the first after a tool change.
    Unknown,
    /// Where the move before it ended.
    At(Point3),
}

/// A move with the place it starts from: what the picture, the time and an arc's centre offsets (`I`, `J`) read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg<'a> {
    /// Where the move starts.
    pub start: Start,
    /// The move.
    pub step: &'a Move,
}

/// The moves of one operation and the feeds they name. Made only by a [`ToolpathWriter`]: it begins with a rapid,
/// every arc's ends lie on one circle about its centre, no move is a whole turn. The moves are the path of the centre
/// of the cutter; the spans the controller compensates are kept beside them ([`CompSpan`]), in order, apart, each
/// going on and off along a straight fed move and holding no rapid.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolpath {
    feeds: FeedTable,
    moves: Vec<Move>,
    spans: Vec<CompSpan>,
}

impl Toolpath {
    /// The feeds the moves name.
    #[must_use]
    pub fn feeds(&self) -> FeedTable {
        self.feeds
    }

    /// The moves in order.
    #[must_use]
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// The spans the controller compensates, in order; none for a path told as the centre.
    #[must_use]
    pub fn spans(&self) -> &[CompSpan] {
        &self.spans
    }

    /// Every move and every span carried by `map`, a rigid map that keeps the way round ([`crate::moved`]).
    pub(crate) fn carried_by(&self, map: qymcad_curve2::Map2) -> Toolpath {
        let moves = self.moves.iter().map(|step| step.carried(map)).collect();
        let spans = self.spans.iter().map(|span| span.carried(map, 0)).collect();
        Toolpath { feeds: self.feeds, moves, spans }
    }

    /// The path with `next` after it: its moves after these, its spans told by their places among all of them.
    pub(crate) fn followed_by(mut self, next: Toolpath) -> Toolpath {
        let shift = self.moves.len();
        self.spans.extend(next.spans.iter().map(|span| span.carried(qymcad_curve2::Map2::IDENTITY, shift)));
        self.moves.extend(next.moves);
        self
    }

    /// The first `count` moves with the spans of compensation that end among them.
    pub(crate) fn first_moves(&self, count: usize) -> Toolpath {
        let moves = self.moves.iter().take(count).copied().collect();
        let spans = self.spans.iter().filter(|span| span.last() < count).cloned().collect();
        Toolpath { feeds: self.feeds, moves, spans }
    }

    /// WHAT THE PROGRAM TELLS THE CONTROLLER: the moves, compensation going on before the first move of each span and
    /// off before its last, and the line of the part told in place of the moves of a span that holds one.
    pub fn told(&self) -> Vec<ToldStep<'_>> {
        let mut out = Vec::with_capacity(self.moves.len() + 2 * self.spans.len());
        let mut at = 0;
        for span in &self.spans {
            out.extend(self.moves.get(at..span.first()).unwrap_or_default().iter().map(ToldStep::Move));
            let told = if span.told().is_empty() {
                self.moves.get(span.first()..=span.last()).unwrap_or_default()
            } else {
                span.told()
            };
            out.push(ToldStep::On(span.side()));
            let split = told.len().saturating_sub(1);
            out.extend(told.get(..split).unwrap_or_default().iter().map(ToldStep::Move));
            out.push(ToldStep::Off);
            out.extend(told.get(split..).unwrap_or_default().iter().map(ToldStep::Move));
            at = span.last() + 1;
        }
        out.extend(self.moves.get(at..).unwrap_or_default().iter().map(ToldStep::Move));
        out
    }

    /// Every move with where it starts: the first from an unknown place, each next from where the one before ended.
    pub fn legs(&self) -> impl Iterator<Item = Leg<'_>> {
        let mut start = Start::Unknown;
        self.moves.iter().map(move |step| {
            let leg = Leg { start, step };
            start = Start::At(step.to());
            leg
        })
    }
}

/// Where compensation stands as a toolpath is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// Off.
    Off,
    /// Asked on: it goes on along the next move written.
    Asked(CompSide),
    /// On since the move at `first`.
    On {
        /// The place of the move it went on along.
        first: usize,
        /// The side.
        side: CompSide,
    },
    /// Asked off: it goes off along the next move written.
    Ending {
        /// The place of the move it went on along.
        first: usize,
        /// The side.
        side: CompSide,
    },
}

/// Writes a toolpath move by move, holding where the cutter stands.
#[derive(Clone, Debug)]
pub struct ToolpathWriter {
    feeds: FeedTable,
    moves: Vec<Move>,
    at: Start,
    spans: Vec<CompSpan>,
    mark: Mark,
}

/// Where a move goes from and to.
#[derive(Clone, Copy)]
struct Reach {
    /// From.
    from: Point3,
    /// To.
    to: Point3,
}

impl Reach {
    /// Whether it stands still in the plane: a move along Z alone.
    fn stands(self) -> bool {
        self.from.flat().distance(self.to.flat()) <= tol::SAME_POINT.mm
    }
}

impl ToolpathWriter {
    /// The feeds the moves name.
    pub(crate) fn feeds(&self) -> FeedTable {
        self.feeds
    }

    /// An empty toolpath whose moves will name `feeds`; the cutter stands where nobody knows.
    #[must_use]
    pub fn new(feeds: FeedTable) -> ToolpathWriter {
        ToolpathWriter { feeds, moves: Vec::new(), at: Start::Unknown, spans: Vec::new(), mark: Mark::Off }
    }

    /// Where the cutter stands after the moves written so far.
    #[must_use]
    pub fn at(&self) -> Start {
        self.at
    }

    /// The move `step` written next. A straight move or a rapid to where the cutter already stands (within
    /// [`tol::SAME_POINT`]) is no move and is left out.
    ///
    /// # Errors
    ///
    /// [`MoveRefusal::FedFromNowhere`] for a fed move while the cutter stands where nobody knows,
    /// [`MoveRefusal::WholeTurn`] for an arc whose ends are one point, [`MoveRefusal::ArcEndsOffCircle`] for an arc
    /// whose start and end stand at radii further apart than [`tol::WELD`], or whose start stands on its centre;
    /// [`MoveRefusal::CompensationOffStraight`], [`MoveRefusal::RapidCompensated`] and [`MoveRefusal::ZStillTwice`] for
    /// a move a controller cannot take while compensation goes on, stays on or goes off.
    pub fn push(&mut self, step: Move) -> Result<(), MoveRefusal> {
        self.mark_refused(step)?;
        let from = match self.at {
            Start::Unknown => match step.motion {
                Motion::Rapid { to } => {
                    self.moves.push(step);
                    self.at = Start::At(to);
                    return Ok(());
                }
                Motion::Line { .. } | Motion::Arc { .. } => {
                    return Err(MoveRefusal::FedFromNowhere { kind: step.kind });
                }
            },
            Start::At(from) => from,
        };
        match step.motion {
            Motion::Rapid { to } | Motion::Line { to, .. } => {
                if from.distance(to) <= tol::SAME_POINT.mm {
                    return Ok(());
                }
            }
            Motion::Arc { arc, .. } => {
                if from.flat().distance(arc.to.flat()) <= tol::SAME_POINT.mm {
                    return Err(MoveRefusal::WholeTurn);
                }
                let start = from.flat().distance(arc.centre);
                let end = arc.to.flat().distance(arc.centre);
                if start <= tol::SAME_POINT.mm || (start - end).abs() > tol::WELD.mm {
                    return Err(MoveRefusal::ArcEndsOffCircle { start: Length::mm(start), end: Length::mm(end) });
                }
            }
        }
        self.still_refused(Reach { from, to: step.to() })?;
        self.at = Start::At(step.to());
        self.mark = self.marked();
        self.moves.push(step);
        Ok(())
    }

    /// Why `step` may not be written where compensation stands: a move it goes on or off along that is no straight fed
    /// move, a rapid while it is on.
    fn mark_refused(&self, step: Move) -> Result<(), MoveRefusal> {
        let straight = matches!(step.motion, Motion::Line { .. });
        match self.mark {
            Mark::Asked(_) | Mark::Ending { .. } if !straight => {
                Err(MoveRefusal::CompensationOffStraight { kind: step.kind })
            }
            Mark::On { .. } if matches!(step.motion, Motion::Rapid { .. }) => Err(MoveRefusal::RapidCompensated),
            Mark::Off | Mark::Asked(_) | Mark::Ending { .. } | Mark::On { .. } => Ok(()),
        }
    }

    /// Why the move `reach` may not be written while compensation is on: the second along Z alone in a row.
    fn still_refused(&self, reach: Reach) -> Result<(), MoveRefusal> {
        let first = match self.mark {
            Mark::On { first, .. } | Mark::Ending { first, .. } => first,
            Mark::Off | Mark::Asked(_) => return Ok(()),
        };
        let [.., from, to] = self.moves.as_slice() else { return Ok(()) };
        let before = Reach { from: from.to(), to: to.to() };
        if self.moves.len() > first && before.stands() && reach.stands() {
            return Err(MoveRefusal::ZStillTwice);
        }
        Ok(())
    }

    /// Where compensation stands once the next move is written: on along it when asked, off along it when asked off,
    /// the span closed then.
    fn marked(&mut self) -> Mark {
        let place = self.moves.len();
        match self.mark {
            Mark::Asked(side) => Mark::On { first: place, side },
            Mark::Ending { first, side } => {
                self.spans.push(CompSpan::new(SpanPlaces { first, last: place }, side));
                Mark::Off
            }
            held @ (Mark::Off | Mark::On { .. }) => held,
        }
    }

    /// Compensation on `side` asked to go on along the next move written, a straight fed move.
    ///
    /// # Errors
    ///
    /// [`MoveRefusal::CompensationTwice`] while it is on or asked already.
    pub fn compensate(&mut self, side: CompSide) -> Result<(), MoveRefusal> {
        match self.mark {
            Mark::Off => {
                self.mark = Mark::Asked(side);
                Ok(())
            }
            Mark::Asked(_) | Mark::On { .. } | Mark::Ending { .. } => Err(MoveRefusal::CompensationTwice),
        }
    }

    /// Compensation asked to go off along the next move written, a straight fed move.
    ///
    /// # Errors
    ///
    /// [`MoveRefusal::CompensationNotOn`] while it is not on.
    pub fn cancel(&mut self) -> Result<(), MoveRefusal> {
        match self.mark {
            Mark::On { first, side } => {
                self.mark = Mark::Ending { first, side };
                Ok(())
            }
            Mark::Off | Mark::Asked(_) | Mark::Ending { .. } => Err(MoveRefusal::CompensationNotOn),
        }
    }

    /// The line `told` told in place of the moves of the span closed last: beginning with a straight fed move, holding
    /// no rapid, ending where the span ends.
    ///
    /// # Errors
    ///
    /// [`MoveRefusal::ToldOffSpan`] for no span closed, a line that does not begin straight, holds a rapid, or ends
    /// elsewhere than its span; [`MoveRefusal::ZStillTwice`] for one with two moves along Z alone in a row.
    pub fn tell(&mut self, told: Vec<Move>) -> Result<(), MoveRefusal> {
        let span = self.spans.pop().ok_or(MoveRefusal::ToldOffSpan)?;
        let end = self.moves.get(span.last()).map(Move::to);
        let starts = told.first().is_some_and(|first| matches!(first.motion, Motion::Line { .. }));
        let fed = told.iter().all(|step| !matches!(step.motion, Motion::Rapid { .. }));
        let ends = match (told.last(), end) {
            (Some(last), Some(end)) => last.to().distance(end) <= tol::WELD.mm,
            (None, _) | (_, None) => false,
        };
        if !(starts && fed && ends) {
            return Err(MoveRefusal::ToldOffSpan);
        }
        let still = |pair: &[Move]| match pair {
            [from, to] => Reach { from: from.to(), to: to.to() }.stands(),
            _ => false,
        };
        // the first move goes level onto the line, so no pair of them begins before it
        if told.windows(3).any(|three| three.windows(2).all(still)) {
            return Err(MoveRefusal::ZStillTwice);
        }
        self.spans.push(span.told_along(told));
        Ok(())
    }

    /// The toolpath written; a span compensation went on for and never off along is dropped, its moves the centre.
    #[must_use]
    pub fn finish(self) -> Toolpath {
        Toolpath { feeds: self.feeds, moves: self.moves, spans: self.spans }
    }
}

/// Why a move was not taken into a toolpath. A strategy that lays such a move has a fault: the person did not ask for
/// it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoveRefusal {
    /// A coordinate of the move is not a finite number.
    NotFinite,
    /// The kind of the move does not go by its motion: a rapid at a feed, a plunge along an arc.
    KindAndMotion {
        /// The kind.
        kind: MoveKind,
        /// The motion.
        motion: MotionShape,
    },
    /// A fed move while the cutter stands where nobody knows.
    FedFromNowhere {
        /// The kind of the move.
        kind: MoveKind,
    },
    /// An arc whose ends are one point.
    WholeTurn,
    /// An arc whose start and end do not lie on one circle about its centre.
    ArcEndsOffCircle {
        /// How far the start stands from the centre.
        start: Length,
        /// How far the end stands from the centre.
        end: Length,
    },
    /// Compensation going on or off along a move that is no straight fed move: a controller turns it on and off along
    /// a straight move only.
    CompensationOffStraight {
        /// The kind of the move.
        kind: MoveKind,
    },
    /// A rapid while compensation is on.
    RapidCompensated,
    /// Compensation asked on while it is on.
    CompensationTwice,
    /// Compensation asked off while it is not on.
    CompensationNotOn,
    /// Two moves along Z alone in a row while compensation is on: a controller looks one move ahead in the plane, and
    /// past two of them cuts into the corner or stays off it.
    ZStillTwice,
    /// A line told for no span, or not along it: not begun straight, holding a rapid or ending elsewhere.
    ToldOffSpan,
}
