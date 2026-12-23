//! The pencil: the joints of a part the cutter does not get into run along where it touches both faces at once - the
//! foot of a wall, a groove, a fillet tighter than the cutter - with passes beside them where asked. The one job owned
//! here: the moves of a pencil.
//!
//! Such a place is a kink of the dropped cutter: gone over, the tip comes down one face and goes up another at once.
//! Kinks are found along rows of a grid ([`kinks`]) and followed from there step by step ([`traced`]), so a line does
//! not hang on which rows met it; the lines are laid within the tolerance and never into the part ([`laid`]).

mod kinks;
mod laid;
mod traced;

use std::num::NonZeroU32;

use qymcad_curve2::OffsetSide;
use qymcad_math::{Angle, Length, Point3, Span2, tol};

use crate::cut::{Stand, Way, way_round};
use crate::input::OverNumbers;
use crate::link::{Links, TooHigh, away, fed_along, under_flight};
use crate::over::{Over, Under};
use crate::surface::{Dropped, SurfaceRefusal};
use crate::{
    Between, Direction, FeedTable, Heights, InputRefusal, MoveKind, MoveRefusal, SpindleTurn, Stepover, Toolpath,
    ToolpathWriter,
};

/// THE WIDEST CORNER THE CUTTER IS RUN ALONG, kept as the least angle its two faces turn by. Made only by
/// [`JointAngle::of_corner`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointAngle {
    /// Between the ways the faces look.
    angle: Angle,
}

/// The widest corner asked, deg: the facets of a round face of a mesh file meet at a few degrees short of flat, and
/// each is no joint.
const WIDEST_CORNER: f64 = 175.0;

/// The narrowest, deg: a corner sharper than that is found by it too.
const NARROWEST_CORNER: f64 = 90.0;

/// Two faces that lie in one plane, deg between them.
const FLAT: f64 = 180.0;

impl JointAngle {
    /// Corners up to 160 deg: past the 5 to 15 deg the facets of a round face turn by, under the turn of any joint a
    /// hand feels.
    pub const DEFAULT: JointAngle = JointAngle { angle: Angle::radians(20.0_f64.to_radians()) };

    /// Corners as wide as `corner` between their two faces, and sharper.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::CornerOutOfRange`] for one not finite, under 90 or past 175 deg.
    pub fn of_corner(corner: Angle) -> Result<JointAngle, InputRefusal> {
        let asked = corner.to_degrees();
        if (NARROWEST_CORNER - tol::VALUE..=WIDEST_CORNER + tol::VALUE).contains(&asked) {
            return Ok(JointAngle { angle: Angle::degrees(FLAT - asked) });
        }
        let (least, most) = (Angle::degrees(NARROWEST_CORNER), Angle::degrees(WIDEST_CORNER));
        Err(InputRefusal::CornerOutOfRange { corner, least, most })
    }

    /// The angle its faces turn by.
    #[must_use]
    pub(crate) fn angle(self) -> Angle {
        self.angle
    }
}

/// Passes beside a joint, on each side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePasses {
    /// How many on a side.
    pub count: NonZeroU32,
    /// How far apart along the part.
    pub apart: Stepover,
}

/// A pencil asked.
#[derive(Clone, Copy, Debug)]
pub struct PencilJob<'a> {
    /// The cutter over the part, with what it leaves on it; any that cuts by its side or its round tip.
    pub over: Dropped<'a>,
    /// The window the joints are looked for in, seen from above.
    pub window: Span2,
    /// The heights: no joint under the bottom or over the top is run along.
    pub heights: Heights,
    /// The widest corner run along.
    pub joint: JointAngle,
    /// The shortest joint run along.
    pub shortest: Length,
    /// The passes beside a joint, run before it; `None` for none.
    pub beside: Option<SidePasses>,
    /// How near the part the path is laid.
    pub tolerance: Length,
    /// How the cutter goes from a pass to the next.
    pub between: Between,
    /// The longest way it goes low.
    pub low_within: Length,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional: told by the steeper face of a joint.
    pub direction: Direction,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
}

/// Why a pencil was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PencilRefusal {
    /// A value of the job is refused as an input.
    Input(InputRefusal),
    /// The part stands as high as the plane the cutter flies at or higher.
    PartOverRetract {
        /// The highest the tip runs, Z.
        part: f64,
        /// The height it feeds from, Z.
        feed: f64,
    },
    /// The part was not read.
    Surface(SurfaceRefusal),
    /// The asker let the path go before it was laid.
    Stopped,
    /// The cutter gets into every joint of the angle asked and longer.
    NoJoint {
        /// The angle asked.
        angle: JointAngle,
    },
    /// The strategy laid a move against the language of a toolpath: a fault of the strategy.
    Move(MoveRefusal),
}

/// What joints are looked for with.
#[derive(Clone, Copy)]
struct Looking<'a> {
    over: Over<'a>,
    /// How far apart the places read along a line stand, mm.
    step: f64,
    /// Whether anything of the part lies under the axis of the cutter.
    under: &'a Under<'a>,
    /// The radius of the round of the tip of the cutter, mm: of a tapered ball its ball, of another cutter its own.
    radius: f64,
    /// The angle of a joint, rad.
    joint: f64,
    /// The heights run between.
    heights: Heights,
}

/// The rows joints are looked for along.
#[derive(Clone, Copy)]
struct Rows {
    /// The window they are laid over.
    window: Span2,
    /// How far apart they stand, mm.
    apart: f64,
}

/// Whether the pencil is still wanted: [`PencilRefusal::Stopped`] once `stopped` says it is not.
fn wanted(stopped: &dyn Fn() -> bool) -> Result<(), PencilRefusal> {
    if stopped() { Err(PencilRefusal::Stopped) } else { Ok(()) }
}

/// How far apart the rows joints are looked for along stand, as a share of the radius of its tip: two joints nearer
/// than that are found as one, and the strip between them is under the cutter run along it.
const ROWS: f64 = 0.25;

/// The most places the rows are read at: 4 million, 20 s of a cutter dropped at 5 us each. A wider part has its rows
/// farther apart; the lines are followed from there as finely as on a small one.
const MOST_READ: f64 = 4.0e6;

impl PencilJob<'_> {
    /// THE TOOLPATH OF THE PENCIL: joint after joint, the passes beside each from the farthest in, the joint last;
    /// `stopped` is asked at every row the joints are looked for along and at every joint.
    ///
    /// # Errors
    ///
    /// [`PencilRefusal::Input`] for a tolerance, a length or a window no number or below zero,
    /// [`PencilRefusal::PartOverRetract`] for a part as high as the cutter flies,
    /// [`PencilRefusal::Surface`] for a part not read, [`PencilRefusal::Stopped`] once `stopped` says so,
    /// [`PencilRefusal::NoJoint`] where no joint is found, [`PencilRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<Toolpath, PencilRefusal> {
        self.checked().map_err(PencilRefusal::Input)?;
        under_flight(&self.over, self.heights)
            .map_err(|TooHigh { part, feed }| PencilRefusal::PartOverRetract { part, feed })?;
        let over = Over::new(&self.over, self.tolerance);
        let size = self.window.max - self.window.min;
        let radius = self.over.cutter().tip_radius().mm;
        let rows = (radius * ROWS).max((2.0 * size.x * size.y / MOST_READ).sqrt());
        let under = Under::of(self.over.surface()).map_err(PencilRefusal::Surface)?;
        let looking = Looking {
            over,
            step: radius * ROWS,
            under: &under,
            radius,
            // the climb of a floor is told to a rounding: a square corner is no wider than one of 90 deg asked
            joint: self.joint.angle().to_radians() - tol::PARALLEL.to_radians(),
            heights: self.heights,
        };
        let seeds = looking.seeds(Rows { window: self.window, apart: rows }, stopped)?;
        let joints = looking.traced(seeds, self.shortest, stopped)?;
        let mut passes: Vec<Vec<Point3>> = Vec::new();
        for joint in joints {
            wanted(stopped)?;
            let joint = match way_round(self.direction, self.spindle, Stand::Beside(OffsetSide::Left)) {
                // climb with the spindle clockwise: the material on the right, the steeper face stands for it
                Way::Along => joint.steeper_on_the_right(),
                Way::Against => joint.steeper_on_the_right().turned(),
            };
            passes.extend(looking.passes(&joint, self.beside));
        }
        if passes.is_empty() {
            return Err(PencilRefusal::NoJoint { angle: self.joint });
        }
        self.moves(over, &passes).map_err(PencilRefusal::Move)
    }

    /// The numbers of the job that no type of theirs checks.
    fn checked(&self) -> Result<(), InputRefusal> {
        let sizes = [self.shortest, self.low_within];
        OverNumbers { window: self.window, sizes: &sizes, tolerance: self.tolerance }.checked()
    }

    /// The moves along `passes`, in their order.
    fn moves(&self, over: Over<'_>, passes: &[Vec<Point3>]) -> Result<Toolpath, MoveRefusal> {
        let links = Links { over, heights: self.heights, low_within: self.between.low(self.low_within) };
        let mut writer = ToolpathWriter::new(self.feeds);
        for pass in passes {
            let Some(first) = pass.first() else { continue };
            links.to(&mut writer, *first)?;
            fed_along(&mut writer, MoveKind::Cut, pass)?;
        }
        away(&mut writer, links.heights)?;
        Ok(writer.finish())
    }
}
