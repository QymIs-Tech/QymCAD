//! THE ENGRAVING OF CURVES ON A SURFACE: curves of a plane run by the centre of the cutter as seen from above, lowered
//! onto the part and as deep into it as asked. The one job owned here.
//!
//! THE DEPTH IS MEASURED ALONG THE AXIS OF THE CUTTER, from where the cutter comes to touch the part: the whole cutter
//! goes down by it from a place it cuts nothing at. So no place of the part is cut deeper than asked, whatever the
//! cutter and the slope; on a slope of `a` the groove is `cos(a)` times as deep square to the surface (half at 60 deg),
//! and in a valley narrower than the cutter it is shallower.

use qymcad_curve2::{Closure, Contour};
use qymcad_math::{Length, Point2, Point3, tol};

use crate::entry::plunge;
use crate::input::{Cut, passes, positive};
use crate::link::{Links, TooHigh, away, fed_along, under_flight};
use crate::over::{Over, held_over};
use crate::surface::{Dropped, SurfaceRefusal};
use crate::{Between, FeedTable, Heights, InputRefusal, MoveKind, MoveRefusal, StepDown, Toolpath, ToolpathWriter};

/// How deep an engraving goes under the surface it is laid on, along the axis of the cutter: finite and above zero.
/// Made only by [`EngravedDepth::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngravedDepth {
    depth: Length,
}

impl EngravedDepth {
    /// `depth` under the surface.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::EngravedDepthNotPositive`] for a depth not finite or not above zero.
    pub fn new(depth: Length) -> Result<EngravedDepth, InputRefusal> {
        if positive(depth.mm) {
            Ok(EngravedDepth { depth })
        } else {
            Err(InputRefusal::EngravedDepthNotPositive { depth })
        }
    }

    /// How deep.
    #[must_use]
    pub fn length(self) -> Length {
        self.depth
    }
}

/// An engraving on a surface asked.
#[derive(Clone, Copy, Debug)]
pub struct ProjectJob<'a, T: Copy> {
    /// The curves, seen from above in the plane of the setup, in the order cut.
    pub chains: &'a [Contour<T>],
    /// The cutter over the part.
    pub over: Dropped<'a>,
    /// How deep under the surface.
    pub depth: EngravedDepth,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How the cutter goes from one pass of a curve to the next: up and down again; or down where it stands - round a
    /// closed curve on, along an open one back.
    pub between: Between,
    /// How far the path strays from the curves and from the surface.
    pub tolerance: Length,
    /// The heights: the bottom is as low as the tip goes, the top is not read.
    pub heights: Heights,
    /// The feeds the moves name.
    pub feeds: FeedTable,
}

/// Why an engraving on a surface was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectRefusal {
    /// No curve.
    NoChains,
    /// No curve stands over the part.
    OffPart,
    /// The part stands as high as the plane the cutter flies at or higher.
    PartOverRetract {
        /// The highest the tip runs, Z.
        part: f64,
        /// The height it feeds from, Z.
        feed: f64,
    },
    /// The part, the cutter or the tolerance is not one a path is laid by.
    Surface(SurfaceRefusal),
    /// A value refused as an input.
    Input(InputRefusal),
    /// The path was stopped before it was laid.
    Stopped,
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// A stretch of a curve over the part, lowered onto it.
struct Groove {
    /// The tip where it touches the part, from the start to the end.
    path: Vec<Point3>,
    closure: Closure,
}

impl<T: Copy + Sync> ProjectJob<'_, T> {
    /// THE TOOLPATH OF THE ENGRAVING: every curve in its turn, the stretches of it over the part, each to its whole
    /// depth pass by pass; from the clearance over the first to the clearance over the last. What stands off the part
    /// is left out ([`ProjectJob::left_out`]). `stopped` is asked between batches of curves, 32 for each thread.
    ///
    /// # Errors
    ///
    /// [`ProjectRefusal::NoChains`]; [`ProjectRefusal::OffPart`] for curves none of which stands over the part;
    /// [`ProjectRefusal::PartOverRetract`]; [`ProjectRefusal::Input`] with [`InputRefusal::TooManyPasses`], or
    /// [`InputRefusal::NotFinite`] for a tolerance not above zero;
    /// [`ProjectRefusal::Stopped`] once `stopped` says so; [`ProjectRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<Toolpath, ProjectRefusal> {
        if self.chains.is_empty() {
            return Err(ProjectRefusal::NoChains);
        }
        if !positive(self.tolerance.mm) {
            return Err(ProjectRefusal::Input(InputRefusal::NotFinite));
        }
        under_flight(&self.over, self.heights)
            .map_err(|TooHigh { part, feed }| ProjectRefusal::PartOverRetract { part, feed })?;
        let depths = self.depths().map_err(ProjectRefusal::Input)?;
        let laid = self.over.surface().abreast(self.chains, stopped, |chain| self.grooves(chain));
        let laid: Result<Vec<Vec<Groove>>, SurfaceRefusal> = laid.ok_or(ProjectRefusal::Stopped)?.into_iter().collect();
        let grooves: Vec<Groove> = laid.map_err(ProjectRefusal::Surface)?.into_iter().flatten().collect();
        if grooves.is_empty() {
            return Err(ProjectRefusal::OffPart);
        }
        let mut writer = ToolpathWriter::new(self.feeds);
        self.cut(&mut writer, &grooves, &depths).map_err(ProjectRefusal::Move)?;
        Ok(writer.finish())
    }

    /// HOW MUCH OF THE CURVES STANDS OFF THE PART and is left out: their length there, to the tolerance.
    ///
    /// # Errors
    ///
    /// The refusal of [`Dropped::lowered`].
    pub fn left_out(&self) -> Result<Length, SurfaceRefusal> {
        let off = |chain: &Contour<T>| -> Result<f64, SurfaceRefusal> {
            let line = self.line(chain);
            let runs = self.over.lowered(&line, self.half())?;
            if crossed_whole(&line, &runs) {
                return Ok(0.0);
            }
            let seen: f64 = runs.iter().map(|run| length(&flat(run))).sum();
            Ok((length(&line) - seen).max(0.0))
        };
        let off = self.over.surface().abreast(self.chains, &|| false, off).unwrap_or_default();
        let off: f64 = off.into_iter().collect::<Result<Vec<f64>, SurfaceRefusal>>()?.into_iter().sum();
        Ok(Length::mm(off))
    }

    /// How deep under the surface each pass goes, the last the whole depth.
    fn depths(&self) -> Result<Vec<Length>, InputRefusal> {
        let (depth, step) = (self.depth.length(), self.step_down.length());
        let count = passes(Cut { depth, step })?;
        let of = |pass: u32| if pass == count { depth } else { Length::mm(f64::from(pass) * step.mm) };
        Ok((1..=count).map(of).collect())
    }

    /// Half of the tolerance: the curves laid as chords and those lowered onto the part each stray by it.
    fn half(&self) -> Length {
        Length::mm(self.tolerance.mm / 2.0)
    }

    /// `chain` as points, a closed one back to its first.
    fn line(&self, chain: &Contour<T>) -> Vec<Point2> {
        let mut points = chain.points(self.half());
        if let (Closure::Closed, Some(first), Some(last)) = (chain.closure(), points.first(), points.last())
            && first.distance(*last) > tol::SAME_POINT.mm
        {
            points.push(*first);
        }
        points
    }

    /// The stretches of `chain` over the part, lowered onto it. A closed curve over the part at its start is cut on
    /// through it.
    fn grooves(&self, chain: &Contour<T>) -> Result<Vec<Groove>, SurfaceRefusal> {
        let line = self.line(chain);
        let mut runs = self.over.lowered(&line, self.half())?;
        let open = |path| Groove { path, closure: Closure::Open };
        if chain.closure() == Closure::Open {
            return Ok(runs.into_iter().map(open).collect());
        }
        if crossed_whole(&line, &runs) {
            return Ok(runs.into_iter().map(|path| Groove { path, closure: Closure::Closed }).collect());
        }
        if runs.len() > 1 && begins(&line, runs.first()) && ends(&line, runs.last()) {
            let first = runs.remove(0);
            if let Some(last) = runs.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
        Ok(runs.into_iter().map(open).collect())
    }

    /// The moves of `grooves`, each through all of `depths`; from one groove to the next up and over.
    fn cut(&self, writer: &mut ToolpathWriter, grooves: &[Groove], depths: &[Length]) -> Result<(), MoveRefusal> {
        let links = Links { over: Over::new(&self.over, self.tolerance), heights: self.heights, low_within: None };
        for groove in grooves {
            let mut back = groove.path.clone();
            back.reverse();
            for (pass, depth) in depths.iter().enumerate() {
                let stays = self.between == Between::StayDown && pass > 0;
                let returns = stays && groove.closure == Closure::Open && pass % 2 == 1;
                let path = self.sunk(if returns { &back } else { &groove.path }, *depth);
                let Some(first) = path.first().copied() else { continue };
                if !stays {
                    links.above(writer, first.flat())?;
                }
                plunge(writer, first)?;
                fed_along(writer, MoveKind::Cut, &path)?;
            }
        }
        away(writer, links.heights)
    }

    /// `path` as much as `depth` lower, no lower than the bottom.
    fn sunk(&self, path: &[Point3], depth: Length) -> Vec<Point3> {
        let lower: Vec<Point3> = path.iter().map(|tip| Point3 { z: tip.z - depth.mm, ..*tip }).collect();
        held_over(&lower, self.heights.bottom())
    }
}

/// A run seen from above.
fn flat(run: &[Point3]) -> Vec<Point2> {
    run.iter().map(|tip| tip.flat()).collect()
}

/// How long `line` is.
fn length(line: &[Point2]) -> f64 {
    line.windows(2).map(|pair| if let [from, to] = pair { from.distance(*to) } else { 0.0 }).sum()
}

/// Whether `run` begins where `line` does.
fn begins(line: &[Point2], run: Option<&Vec<Point3>>) -> bool {
    let (Some(at), Some(tip)) = (line.first(), run.and_then(|run| run.first())) else { return false };
    at.distance(tip.flat()) <= tol::WELD.mm
}

/// Whether `run` ends where `line` does.
fn ends(line: &[Point2], run: Option<&Vec<Point3>>) -> bool {
    let (Some(at), Some(tip)) = (line.last(), run.and_then(|run| run.last())) else { return false };
    at.distance(tip.flat()) <= tol::WELD.mm
}

/// Whether the one run of `runs` is the whole of `line`.
fn crossed_whole(line: &[Point2], runs: &[Vec<Point3>]) -> bool {
    runs.len() == 1 && begins(line, runs.first()) && ends(line, runs.last())
}
