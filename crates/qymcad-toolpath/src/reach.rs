//! The whole tool as what it passes sees it: the cutter, its shank over the flutes and the steps of its holder over the
//! stick-out, each a body turned about the axis and reaching up without end. A tool that stays upright on three axes
//! meets whatever stands over a place it covers, so a body read from above ([`BlockLeft`]) answers exactly, to its
//! cells. The one job owned here: which piece of the tool goes into a body on a move, and how deep; and the one outline
//! the tool is drawn by. Every cell tried is counted by [`BlockLeft::met`] as the work of a swept cell.

use qymcad_math::{Box2, Length, Point2};

use crate::{BlockLeft, Bottom, Course, CutterShape, CutterSwept, Holder, Spent, Sweep3, ToolBody};

/// How deep a piece may meet a body and say nothing, mm, under it and at its side: a surface cut before is met again
/// to the rounding of its height, 8e-6 at 100 mm, and the wall of a cut to the rounding of its end, so a hair more than
/// that - one value for the simulation, whose cutter flies this much narrower than it cuts, and the check of a path.
pub const TOUCHED: f64 = 1e-3;

/// A piece of the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ToolPiece {
    /// The flutes: what cuts.
    Flutes,
    /// The shank over the flutes, up to the holder.
    Shank,
    /// The holder.
    Holder,
}

/// One band of the tool: a piece, how high its bottom stands over the tip, and its shape turned about the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    piece: ToolPiece,
    lift: f64,
    swept: CutterSwept,
}

/// THE WHOLE TOOL, its pieces from the tip up. Made by [`ToolReach::of`].
#[derive(Clone, Debug, PartialEq)]
pub struct ToolReach {
    bands: Vec<Band>,
    known: Known,
}

/// What of the tool past its flutes is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Known {
    /// The shank and the holder: every piece is checked.
    Whole,
    /// No holder told: the cutter and its shank are checked, the holder is not.
    NoHolder,
    /// No stick-out told: only the cutter is checked.
    NoStickout,
}

/// A piece of the tool gone into a body on a move: which, and how deep, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reached {
    /// The lowest piece that goes in past [`TOUCHED`].
    pub piece: ToolPiece,
    /// How deep, mm.
    pub depth: f64,
}

/// A BODY THE TOOL MUST NOT GO INTO, read from above on a grid, with the box it stands in seen from above and its
/// highest top: a move that passes outside the box, or over the top, walks no cell.
#[derive(Clone, Debug)]
pub struct BodyHeld {
    left: BlockLeft,
    plan: Box2,
    top: f64,
}

/// A BODY AS A CHECK READS IT, borrowed: its cells, the box it stands in seen from above and its highest top - the
/// stock a run is cutting is read so with no copy of its cells.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    /// Its cells.
    pub left: &'a BlockLeft,
    /// The box it stands in, seen from above.
    pub plan: Box2,
    /// Its highest top.
    pub top: f64,
}

impl BodyHeld {
    /// The body `left`, standing in `plan` and no higher than `top`.
    #[must_use]
    pub fn of(left: BlockLeft, plan: Box2, top: f64) -> BodyHeld {
        BodyHeld { left, plan, top }
    }

    /// The body as a check reads it.
    #[must_use]
    pub fn ground(&self) -> Ground<'_> {
        Ground { left: &self.left, plan: self.plan, top: self.top }
    }
}

impl ToolReach {
    /// THE TOOL OF `shape` with the body `body` in the holder `holder`. The shank stands from the top of the flutes to
    /// the holder, as wide as the record says, as the cutter where it says nothing; a cone, which cuts by its flanks
    /// and has no flutes told, has its shank from the top of its cone. A step of the holder is a cone from its bottom
    /// up: a [`Bottom::Pointed`] whose flat is the bottom of the step.
    #[must_use]
    pub fn of(shape: &CutterShape, body: ToolBody, holder: Option<&Holder>) -> ToolReach {
        let cutter = shape.swept();
        let mut bands = vec![Band { piece: ToolPiece::Flutes, lift: 0.0, swept: cutter }];
        let Some(stickout) = body.stickout else {
            return ToolReach { bands, known: Known::NoStickout };
        };
        let flutes = shape.flute_length().map_or_else(|| cutter.over(cutter.radius.mm), |length| length.mm);
        let shank = body.shank.map_or(cutter.radius, |shank| Length::mm(shank.mm / 2.0));
        if flutes < stickout.mm {
            bands.push(Band {
                piece: ToolPiece::Shank,
                lift: flutes,
                swept: CutterSwept { radius: shank, bottom: Bottom::Flat },
            });
        }
        let Some(holder) = holder else {
            return ToolReach { bands, known: Known::NoHolder };
        };
        bands.extend(holder.over_tip(stickout).into_iter().map(|over| {
            let low = over.step.bottom.mm / 2.0;
            let high = over.step.top.mm / 2.0;
            // a step that narrows upward is held by the wider bottom: the band reaches up without end, so the narrower
            // top adds nothing a cylinder of its bottom does not hold
            let swept = if high > low {
                let rise = over.step.height.mm / (high - low);
                CutterSwept { radius: Length::mm(high), bottom: Bottom::Pointed { tip: Length::mm(low), rise } }
            } else {
                CutterSwept { radius: Length::mm(low), bottom: Bottom::Flat }
            };
            Band { piece: ToolPiece::Holder, lift: over.lift.mm, swept }
        }));
        ToolReach { bands, known: Known::Whole }
    }

    /// What of it is known.
    #[must_use]
    pub fn known(&self) -> Known {
        self.known
    }

    /// The widest it is: how far from its axis any piece reaches.
    #[must_use]
    pub fn widest(&self) -> Length {
        Length::mm(self.bands.iter().map(|band| band.swept.radius.mm).fold(0.0, f64::max))
    }

    /// THE LOWEST PIECE THAT GOES INTO `body` ON THE WAY `course`, of those `pieces` names, and how deep; `None` where
    /// none goes in past [`TOUCHED`]. A band whose sweep passes outside the box of the body or over its top walks no
    /// cell. A rapid's flutes meet a body as a cut's do: whether that is wrong is said by [`wrong_in`].
    #[must_use]
    pub fn met(&self, course: Course, body: Ground<'_>, pieces: Pieces) -> Option<Reached> {
        self.bands.iter().filter(|band| pieces.holds(band.piece)).find_map(|band| {
            let lowest = course.from().z.min(course.to().z) + band.lift;
            if lowest >= body.top {
                return None;
            }
            let swept = Sweep3::new(course.raised(band.lift), band.swept);
            if !swept.bounds().meets(body.plan) {
                return None;
            }
            let depth = body.left.met(&swept).deepest;
            (depth > TOUCHED).then_some(Reached { piece: band.piece, depth })
        })
    }

    /// THE OUTLINE THE TOOL IS DRAWN BY, turned about its axis: how far from the axis and how high over the tip, from
    /// the tip up to `tall` over it, every piece known - what the simulation draws, so the holder the check meets is
    /// the
    /// one the person sees.
    #[must_use]
    pub fn outline(&self, tall: Length) -> Vec<Point2> {
        let mut outline = vec![Point2 { x: 0.0, y: 0.0 }];
        let tops = self.bands.iter().skip(1).map(|band| band.lift).chain([f64::INFINITY]);
        for (band, next) in self.bands.iter().zip(tops) {
            let top = next.min(tall.mm.max(band.lift));
            let own = band.swept.outline(Length::mm(top - band.lift));
            // the axis points of each band's outline are dropped: one axis runs the whole tool
            outline.extend(own.into_iter().filter(|at| at.x > 0.0).map(|at| Point2 { x: at.x, y: at.y + band.lift }));
        }
        let top = outline.last().map_or(tall.mm, |last| last.y);
        outline.push(Point2 { x: 0.0, y: top });
        outline
    }
}

/// Which pieces of the tool a check asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pieces {
    /// All of them: what must not touch a clamp.
    All,
    /// Past the flutes: what must not touch what the flutes cut - the stock, the part.
    PastFlutes,
}

impl Pieces {
    /// Whether it names `piece`.
    fn holds(self, piece: ToolPiece) -> bool {
        match self {
            Pieces::All => true,
            Pieces::PastFlutes => piece != ToolPiece::Flutes,
        }
    }
}

/// What a body is to the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyIs {
    /// What the flutes are meant to cut: the stock.
    Cut,
    /// What nothing of the tool may touch: a clamp, a vise.
    Kept,
}

/// What goes wrong when a piece of the tool goes into a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrong {
    /// The cutter flies into it.
    RapidIn,
    /// The cutter is fed into what must stay.
    CutterIn,
    /// The shank over the flutes rubs it.
    ShankIn,
    /// The holder strikes it.
    HolderIn,
}

/// WHAT A MOVE THROUGH A BODY IS, by what it spends its time on and the piece that goes in; `None`: nothing wrong -
/// the flutes fed into what they cut.
#[must_use]
pub fn wrong_in(spent: Spent, reached: Reached, into: BodyIs) -> Option<Wrong> {
    match reached.piece {
        ToolPiece::Shank => Some(Wrong::ShankIn),
        ToolPiece::Holder => Some(Wrong::HolderIn),
        ToolPiece::Flutes => match spent {
            Spent::Air => Some(Wrong::RapidIn),
            Spent::Feed | Spent::Pause => match into {
                BodyIs::Cut => None,
                BodyIs::Kept => Some(Wrong::CutterIn),
            },
        },
    }
}
