//! The whole tool as what it passes sees it: the cutter, its shank over the flutes and the steps of its holder over the
//! stick-out, each a body turned about the axis and reaching up without end. A tool that stays upright on three axes
//! meets whatever stands over a place it covers, so a body read from above ([`BlockLeft`]) answers exactly, to its
//! cells. The one job owned here: which piece of the tool goes into a body on a move, and how deep; and the one outline
//! the tool is drawn by. Every cell tried is counted by [`BlockLeft::met`] as the work of a swept cell.

use qymcad_math::{Box2, Length, Point2};

use crate::{
    BlockLeft, Bottom, Course, CutterShape, CutterSwept, Holder, Spent, SpindleNose, StepOver, Sweep3, ToolBody,
};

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
    /// The nose of the spindle over the holder.
    Spindle,
}

/// One band of the tool: a piece, how high its bottom stands over the tip, its shape turned about the axis as the check
/// meets it, and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    piece: ToolPiece,
    lift: f64,
    swept: CutterSwept,
    look: BandLook,
}

/// How a band is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BandLook {
    /// As the check meets it.
    AsChecked,
    /// A step of the holder narrowing upward, met as a cylinder of its bottom: drawn as the cone it is told, from its
    /// bottom radius (the swept one) to the radius `top` at `height` over its bottom.
    Narrowing { top: Length, height: Length },
}

/// THE WHOLE TOOL, its pieces from the tip up. Made by [`ToolReach::of`].
#[derive(Clone, Debug, PartialEq)]
pub struct ToolReach {
    bands: Vec<Band>,
    known: Known,
    /// How high over the tip the holder ends: where a spindle nose stands; `None` where the holder is not known.
    holder_top: Option<f64>,
    /// How high over the tip its last piece told ends: the top of the holder, or of the nose of the spindle over it;
    /// `None` where the holder is not known.
    told_top: Option<f64>,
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

/// The sweep of one piece of the tool along a move ([`ToolReach::sweeps_over`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceSweep {
    /// Which piece.
    pub piece: ToolPiece,
    /// Its sweep.
    pub swept: Sweep3,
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
    /// and has no flutes told, has its shank from the top of its cone. A step of the holder widening upward is a cone
    /// from its bottom up, a [`Bottom::Pointed`] whose flat is the bottom of the step; one narrowing upward is met as
    /// a cylinder of its bottom and drawn as the cone it is.
    #[must_use]
    pub fn of(shape: &CutterShape, body: ToolBody, holder: Option<&Holder>) -> ToolReach {
        let cutter = shape.swept();
        let mut bands = vec![Band { piece: ToolPiece::Flutes, lift: 0.0, swept: cutter, look: BandLook::AsChecked }];
        let Some(stickout) = body.stickout else {
            return ToolReach { bands, known: Known::NoStickout, holder_top: None, told_top: None };
        };
        let flutes = shape.flute_length().map_or_else(|| cutter.over(cutter.radius.mm), |length| length.mm);
        let shank = body.shank.map_or(cutter.radius, |shank| Length::mm(shank.mm / 2.0));
        if flutes < stickout.mm {
            bands.push(Band {
                piece: ToolPiece::Shank,
                lift: flutes,
                swept: CutterSwept { radius: shank, bottom: Bottom::Flat },
                look: BandLook::AsChecked,
            });
        }
        let Some(holder) = holder else {
            return ToolReach { bands, known: Known::NoHolder, holder_top: None, told_top: None };
        };
        bands.extend(holder.over_tip(stickout).into_iter().map(|over| step_band(ToolPiece::Holder, over)));
        let top = Some(stickout.mm + holder.height().mm);
        ToolReach { bands, known: Known::Whole, holder_top: top, told_top: top }
    }

    /// THE TOOL UNDER THE NOSE `nose` of its spindle: the steps of the nose over the top of the holder, met and drawn
    /// as the holder's are; the tool as it was where its holder is not known - where the nose stands is not known then.
    #[must_use]
    pub fn under(mut self, nose: &SpindleNose) -> ToolReach {
        if let Some(top) = self.holder_top {
            let over = nose.over_tip(Length::mm(top));
            self.told_top = over.last().map(|last| last.lift.mm + last.step.height.mm).or(self.told_top);
            self.bands.extend(over.into_iter().map(|over| step_band(ToolPiece::Spindle, over)));
        }
        self
    }

    /// HOW HIGH OVER THE TIP ITS LAST PIECE TOLD ENDS: the top of the holder, or of the nose of the spindle over it -
    /// what a drawing of the whole tool reaches up to at least. `None` where the holder is not known.
    #[must_use]
    pub fn told_top(&self) -> Option<Length> {
        self.told_top.map(Length::mm)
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
        self.sweeps_over(course, body, pieces).find_map(|PieceSweep { piece, swept }| {
            let depth = body.left.met(&swept).deepest;
            (depth > TOUCHED).then_some(Reached { piece, depth })
        })
    }

    /// THE SWEEPS OF THE PIECES `pieces` NAMES ON THE WAY `course` THAT MAY GO INTO `body`, from the lowest piece up:
    /// those that pass inside the box of the body and under its top. No cell is walked.
    pub fn sweeps_over(&self, course: Course, body: Ground<'_>, pieces: Pieces) -> impl Iterator<Item = PieceSweep> {
        let Ground { plan, top, .. } = body;
        let low = course.from().z.min(course.to().z);
        let named = self.bands.iter().filter(move |band| pieces.holds(band.piece) && low + band.lift < top);
        named
            .map(move |band| PieceSweep { piece: band.piece, swept: Sweep3::new(course.raised(band.lift), band.swept) })
            .filter(move |one| one.swept.bounds().meets(plan))
    }

    /// THE OUTLINE THE TOOL IS DRAWN BY, turned about its axis: how far from the axis and how high over the tip, from
    /// the tip up to `tall` over it, every piece known - what the simulation draws, so the holder the check meets is
    /// the one the person sees; a step narrowing upward drawn as the cone it is told.
    #[must_use]
    pub fn outline(&self, tall: Length) -> Vec<Point2> {
        let mut outline = vec![Point2 { x: 0.0, y: 0.0 }];
        outline.extend(self.sides(tall).into_iter().flat_map(|side| side.points));
        let top = outline.last().map_or(tall.mm, |last| last.y);
        outline.push(Point2 { x: 0.0, y: top });
        outline
    }

    /// THE PIECES OF THE TOOL AS DRAWN, from the tip up to `tall` over it: each band of [`ToolReach::outline`] closed
    /// on the axis by itself - the flutes, the shank, every step of the holder and of the nose - so each is drawn in a
    /// look of its own; a band wholly over `tall` is left out.
    #[must_use]
    pub fn pieces(&self, tall: Length) -> Vec<DrawnPiece> {
        self.sides(tall)
            .into_iter()
            .filter(|side| side.lift < tall.mm)
            .filter_map(|side| {
                // closed on the axis at the bottom of its band: a pointed or round tip leaves its side off the axis
                let top = side.points.last()?.y;
                let mut outline = vec![Point2 { x: 0.0, y: side.lift }];
                outline.extend(side.points);
                outline.push(Point2 { x: 0.0, y: top });
                Some(DrawnPiece { piece: side.piece, outline })
            })
            .collect()
    }

    /// The side of every band away from the axis, from its bottom to where the band over it begins or `tall`.
    fn sides(&self, tall: Length) -> Vec<Side> {
        let mut above = self.bands.iter().skip(1);
        self.bands
            .iter()
            .map(|band| {
                let next = above.next().map_or(f64::INFINITY, |over| over.lift);
                let top = next.min(tall.mm.max(band.lift));
                let points = if let BandLook::Narrowing { top: narrow, height } = band.look {
                    narrowing(band, Narrow { radius: narrow, height }, top)
                } else {
                    let own = band.swept.outline(Length::mm(top - band.lift));
                    // the axis points of each band's outline are dropped: one axis runs the whole tool
                    own.into_iter().filter(|at| at.x > 0.0).map(|at| Point2 { x: at.x, y: at.y + band.lift }).collect()
                };
                Side { piece: band.piece, lift: band.lift, points }
            })
            .collect()
    }
}

/// ONE PIECE OF THE TOOL AS DRAWN ([`ToolReach::pieces`]): which, and its outline turned about the axis - how far from
/// the axis and how high over the tip, closed on the axis at its bottom and its top.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPiece {
    /// Which piece.
    pub piece: ToolPiece,
    /// Its outline, from the axis at its bottom out, up its side and back to the axis at its top.
    pub outline: Vec<Point2>,
}

/// The side of a band away from the axis.
struct Side {
    piece: ToolPiece,
    lift: f64,
    points: Vec<Point2>,
}

/// The band of the step `over` of a turned body over the cutter - of the holder or of the spindle nose - as the piece
/// `piece`: a step widening upward a cone from its bottom up, a [`Bottom::Pointed`] whose flat is its bottom; one
/// narrowing upward held by its wider bottom - the band reaches up without end, so the narrower top adds nothing a
/// cylinder of its bottom does not hold - and drawn as the cone it is told.
fn step_band(piece: ToolPiece, over: StepOver) -> Band {
    let low = over.step.bottom.mm / 2.0;
    let high = over.step.top.mm / 2.0;
    let swept = if high > low {
        let rise = over.step.height.mm / (high - low);
        CutterSwept { radius: Length::mm(high), bottom: Bottom::Pointed { tip: Length::mm(low), rise } }
    } else {
        CutterSwept { radius: Length::mm(low), bottom: Bottom::Flat }
    };
    let look = if high < low {
        BandLook::Narrowing { top: Length::mm(high), height: over.step.height }
    } else {
        BandLook::AsChecked
    };
    Band { piece, lift: over.lift.mm, swept, look }
}

/// The top of a step narrowing upward: its radius and how high over its bottom.
#[derive(Clone, Copy)]
struct Narrow {
    radius: Length,
    height: Length,
}

/// The outline of the narrowing band `band` up to `top` over the tip: its bottom radius at its bottom, straight in to
/// the radius of `narrow` at its height, then upright - the cone cut where the drawing stops below its top.
fn narrowing(band: &Band, narrow: Narrow, top: f64) -> Vec<Point2> {
    let low = band.swept.radius.mm;
    let up = (top - band.lift).max(0.0);
    let rise = narrow.height.mm.min(up);
    // the height of a step is above zero: a holder of a step without one is refused
    let across = low + (narrow.radius.mm - low) * rise / narrow.height.mm;
    let mut outline = vec![Point2 { x: low, y: band.lift }, Point2 { x: across, y: band.lift + rise }];
    if up > rise {
        outline.push(Point2 { x: narrow.radius.mm, y: top });
    }
    outline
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
    /// The nose of the spindle strikes it.
    SpindleIn,
}

/// WHAT A MOVE THROUGH A BODY IS, by what it spends its time on and the piece that goes in; `None`: nothing wrong -
/// the flutes fed into what they cut.
#[must_use]
pub fn wrong_in(spent: Spent, reached: Reached, into: BodyIs) -> Option<Wrong> {
    match reached.piece {
        ToolPiece::Shank => Some(Wrong::ShankIn),
        ToolPiece::Holder => Some(Wrong::HolderIn),
        ToolPiece::Spindle => Some(Wrong::SpindleIn),
        ToolPiece::Flutes => match spent {
            Spent::Air => Some(Wrong::RapidIn),
            Spent::Feed | Spent::Pause => match into {
                BodyIs::Cut => None,
                BodyIs::Kept => Some(Wrong::CutterIn),
            },
        },
    }
}
