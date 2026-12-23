//! The passes aside of a profile: rings round the outlines cut outside, each a stepover farther out than the one
//! before, as far as the stock stands there, cut from the outermost in before the passes along the walls. With none a
//! contour is one kerf wide, and where the stock stands farther out than the kerf a wall of it is left standing. The
//! one job owned here: which rings those are, and their moves.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, OffsetSide, Winding};
use qymcad_math::{Box2, Length, Point2, Span2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use super::{Alike, Course, Keep, Laid, ProfileJob, ProfileRefusal, Side};
use crate::cut::{Layer, Stand};
use crate::flats::{along_walls, box_loop};
use crate::tabs::Held;
use crate::{Compensation, Leads, Stepover, ToolpathWriter};

/// How many rings are laid at most: a block a thousand stepovers wider than its part, as the rings of a pocket.
const RINGS: CountRange = CountRange { min: 1, max: 1000 };
/// How far apart the places a ring is asked at stand, as a share of the radius of the flat of the cutter: a place of
/// the stock between two of them is nearer one of them than an eighth of it, which the reach asked is widened by.
const ALONG_RING: f64 = 0.25;

/// THE PASSES ASIDE ASKED: how far the stock stands and how far each ring stands from the one before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aside {
    /// The outline of the stock from above.
    pub stock: StockOutline,
    /// How far each ring stands from the one before: at most the radius of the cutter's flat.
    pub stepover: Stepover,
}

/// The outline of a stock from above, in the plane of the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StockOutline {
    /// A rectangle: a block, a bar lying down, the box of a stock of another shape.
    Square(Span2),
    /// A circle: a bar standing up.
    Round {
        /// Its centre.
        centre: Point2,
        /// Its radius.
        radius: Length,
    },
}

impl StockOutline {
    /// How far `p` stands outside the stock, mm; zero over it.
    fn off(self, p: Point2) -> f64 {
        match self {
            StockOutline::Square(Span2 { min, max }) => {
                let past = |below: f64, above: f64| below.max(above).max(0.0);
                past(min.x - p.x, p.x - max.x).hypot(past(min.y - p.y, p.y - max.y))
            }
            StockOutline::Round { centre, radius } => (centre.distance(p) - radius.mm).max(0.0),
        }
    }

    /// The box round it.
    fn bounds(self) -> Box2 {
        match self {
            StockOutline::Square(span) => Box2::Spanned(span),
            StockOutline::Round { centre, radius } => Box2::of_points([centre]).grown(radius),
        }
    }
}

/// An outline cut outside, run counter-clockwise, and its place in the list of the chains.
struct CutRound<T: Copy> {
    chain: usize,
    line: Contour<T>,
}

/// A loop round an outline, counter-clockwise, and the side of it the cutter stands on.
struct RoundLoop<T: Copy> {
    along: Contour<T>,
    side: OffsetSide,
}

/// What the rings are laid in: the plane round the outlines cut outside, out to past any ring.
pub(super) struct Around<T: Copy> {
    /// The place in the list of the first outline.
    pub(super) first: usize,
    /// The plane, the outlines its holes.
    plane: Region<T>,
    /// The farthest from an outline a place of the stock stands, mm.
    farthest: f64,
}

impl<T: Copy> ProfileJob<'_, T> {
    /// THE PLANE ROUND THE OUTLINES CUT OUTSIDE, for the passes aside; `None` where none are asked or nothing is cut
    /// outside. An outline standing inside another chain of the job is no edge of what is cut round: the stock round
    /// it is the part it stands in.
    pub(super) fn around(&self, keep: Keep) -> Result<Option<Around<T>>, ProfileRefusal> {
        let Some(aside) = self.aside else { return Ok(None) };
        aside.stepover.fits(self.tool).map_err(ProfileRefusal::Input)?;
        let within = |index: usize, chain: &Contour<T>| {
            self.chains.iter().enumerate().any(|(other, outer)| other != index && outer.chain.holds_whole(chain))
        };
        let outlines = self.chains.iter().enumerate().filter(|(index, one)| {
            one.side == Side::Outside && one.chain.closure() == Closure::Closed && !within(*index, &one.chain)
        });
        let outlines =
            outlines.map(|(chain, one)| CutRound { chain, line: one.chain.canonical(Winding::CounterClockwise) });
        let outlines: Vec<CutRound<T>> = outlines.collect();
        let Some(CutRound { chain: first, line }) = outlines.first() else { return Ok(None) };
        let first = *first;
        let not_laid = ProfileRefusal::PieceNotLaid { chain: first };
        let with = |all: Box2, one: &CutRound<T>| match one.line.bounds() {
            Box2::Spanned(span) => all.with(span.min).with(span.max),
            Box2::Empty => all,
        };
        let bounds = outlines.iter().fold(aside.stock.bounds(), with);
        let size = bounds.size();
        let farthest = size.x.hypot(size.y);
        // the edge of the plane, brought in by the farthest ring, still stands past that ring grown from the outlines
        let past = Length::mm(2.0 * (farthest + keep.beside + self.tool.diameter().length().mm));
        let tag = line.edges().first().ok_or(not_laid)?.tag;
        let Box2::Spanned(edge) = bounds.grown(past) else { return Ok(None) };
        let outer = box_loop(edge, tag).ok_or(not_laid)?;
        let holes = outlines.into_iter().map(|one| one.line).collect();
        Ok(Some(Around { first, plane: Region { outer, holes }, farthest }))
    }

    /// THE MOVES OF THE PASSES ASIDE, ring after ring from the outermost in, each down to its bottom before the next:
    /// the cutter takes a stepover from the side at every one, the outermost the edge of the stock. They come down as
    /// asked and are neither led nor told to the controller, which reads the walls alone. With tabs asked they stop at
    /// the tops of them, so the stock the tabs hold to stays.
    pub(super) fn cut_aside(
        &self,
        writer: &mut ToolpathWriter,
        around: &Around<T>,
        alike: &Alike<'_, T>,
    ) -> Result<(), ProfileRefusal> {
        let levels = self.levels_aside(&alike.levels)?;
        let beside = ProfileJob {
            leads: Leads::DIRECT,
            compensation: Compensation::InComputer,
            tabs: None,
            start: None,
            aside: None,
            ..*self
        };
        for ring in self.rings_aside(around, alike.beside)?.iter().rev() {
            for course in ring {
                let passway = &beside.passway(course, alike.band.as_ref())?;
                let held = &Held::free(&course.pieces);
                let laid = Laid { course, held, passway, levels: &levels, lane: None, told: None };
                beside.moves(writer, laid).map_err(ProfileRefusal::Move)?;
            }
        }
        Ok(())
    }

    /// The levels the passes aside are cut at: `levels`, or down to the tops of the tabs alone.
    fn levels_aside(&self, levels: &[Layer]) -> Result<Vec<Layer>, ProfileRefusal> {
        let Some(tabs) = self.tabs else { return Ok(levels.to_vec()) };
        let top = tabs.top_in(self.heights).map_err(ProfileRefusal::Input)?;
        let mut over: Vec<Layer> =
            levels.iter().copied().take_while(|layer| layer.z > top + tol::SAME_POINT.mm).collect();
        let above = over.last().map_or(self.heights.top(), |last| last.z);
        over.push(Layer { above, z: top });
        Ok(over)
    }

    /// The rings, the nearest to the walls first, each the loops of the plane `around` shrunk by a stepover more past
    /// `beside`, where the passes along the walls run. A loop is kept where the stock stands within what it cuts past
    /// the ring before it; the first ring none of whose loops does is the end, as the stock of a block and of a bar
    /// bulges nowhere out again.
    fn rings_aside(&self, around: &Around<T>, beside: f64) -> Result<Vec<Vec<Course>>, ProfileRefusal> {
        let Some(aside) = self.aside else { return Ok(Vec::new()) };
        let chain = around.first;
        let step = aside.stepover.length().mm;
        let flat = self.tool.flat_radius().mm;
        let apart = flat * ALONG_RING;
        let reach = (flat - step).max(0.0) + apart / 2.0;
        let most = steps_of(Stride { span: around.farthest, step }, RINGS)
            .ok_or(ProfileRefusal::TooManyAside { most: RINGS.max })?;
        let mut rings = Vec::new();
        for place in 1..=most {
            let off = Length::mm(beside + f64::from(place) * step);
            let rooms = around.plane.shrunk(off).map_err(|cause| ProfileRefusal::Offset { chain, cause })?;
            let mut ring = Vec::new();
            for RoundLoop { along, side } in loops_round(rooms) {
                let places = along_walls(&Region { outer: along.clone(), holes: Vec::new() }, apart);
                if places.into_iter().any(|p| aside.stock.off(p) < reach) {
                    let laid = self.course(chain, &along, Stand::Beside(side));
                    ring.push(laid.ok_or(ProfileRefusal::PieceNotLaid { chain })?);
                }
            }
            if ring.is_empty() {
                break;
            }
            rings.push(ring);
        }
        Ok(rings)
    }
}

/// The loops of `rooms` that go round an outline, each counter-clockwise with the side of it the cutter stands on: the
/// holes of every room from outside, the edge of a room shut in between outlines from inside. The edge of the widest
/// room is that of the plane, no loop of the cutter.
fn loops_round<T: Copy>(rooms: Vec<Region<T>>) -> Vec<RoundLoop<T>> {
    let across = |room: &Region<T>| room.outer.bounds().size().x;
    let widest = rooms.iter().map(across).fold(0.0, f64::max);
    let mut loops = Vec::new();
    for room in rooms {
        let shut_in = across(&room) < widest;
        let Region { outer, holes } = room;
        loops.extend(holes.into_iter().map(|along| RoundLoop { along, side: OffsetSide::Right }));
        if shut_in {
            loops.push(RoundLoop { along: outer, side: OffsetSide::Left });
        }
    }
    loops
}
