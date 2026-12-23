//! The levels of a waterline: where each stands under the one above - a step asked, or the step that leaves a ridge
//! asked on the gentlest wall met there - with the level faces of the part among them, and what is cut at each. The one
//! job owned here: the list of levels.

use qymcad_math::{Angle, Length, tol};

use super::{WaterlineJob, WaterlineRefusal};
use crate::cut::Layer;
use crate::input::{Cut, passes};
use crate::over::Over;
use crate::surface::FreeAsk;
use crate::{Scallop, StepDown};

use super::stretches::Stretch;

/// How far down a level of a waterline stands from the one above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DownBy {
    /// The same everywhere.
    Step(StepDown),
    /// What leaves a ridge of a height on the gentlest wall cut at the level.
    Scallop {
        /// The ridge.
        scallop: Scallop,
        /// The most, on an upright wall too.
        most: StepDown,
    },
}

/// How many times a level is laid nearer the one above when its walls turned out gentler than those over it: the slope
/// of a wall changes little within a step, so the second try holds on every shape of the probes.
const MOST_TRIES: usize = 6;

/// How much past the step its slope asks a level may stand, as a share of it: a ridge 5 % higher at most, as it goes by
/// the square of the step.
const PAST: f64 = 1.025;

/// What is cut at a level.
pub(super) struct Level {
    /// The level and the one above it.
    pub(super) layer: Layer,
    /// The stretches of its loops of the slopes asked.
    pub(super) stretches: Vec<Stretch>,
}

/// A level laid, with the gentlest slope cut at it.
struct Laid {
    level: Level,
    gentlest: Option<Angle>,
}

/// The way down through the levels.
struct GoingDown {
    /// The heights a level stands at whatever the step: the floors under the top, and the bottom last, from the top
    /// down.
    stops: Vec<f64>,
}

impl GoingDown {
    /// The level `step` under `above`, or the stop before it: `None` past the bottom. A stop within a hair of the step
    /// is taken, so no level of nothing is cut under it.
    fn under(&self, above: f64, step: Length) -> Option<f64> {
        let floor = self.stops.iter().copied().find(|floor| *floor < above - tol::HELD.mm)?;
        let under = above - step.mm;
        Some(if under <= floor + tol::HELD.mm { floor } else { under })
    }
}

impl WaterlineJob<'_> {
    /// THE LEVELS FROM THE TOP DOWN with what is cut at each; one where nothing is cut is kept, as it ends the walls
    /// over it.
    pub(super) fn levels(&self, over: Over<'_>, stopped: &dyn Fn() -> bool) -> Result<Vec<Level>, WaterlineRefusal> {
        let (top, bottom) = (self.heights.top(), self.heights.bottom());
        // past the count of levels a strategy cuts, the least step asked is a typing slip
        let least = match self.down {
            DownBy::Step(step) => step.length(),
            DownBy::Scallop { scallop, most } => {
                Length::mm(scallop.down(self.over.cutter(), self.slopes.gentlest()).mm.min(most.length().mm))
            }
        };
        passes(Cut { depth: self.heights.depth(), step: least }).map_err(WaterlineRefusal::Input)?;
        let mut stops: Vec<f64> = self.floors.iter().copied().filter(|z| *z > bottom && *z < top).collect();
        stops.sort_by(|one, other| other.total_cmp(one));
        stops.push(bottom);
        let down = GoingDown { stops };
        let mut out = Vec::new();
        let mut above = top;
        let mut slope = self.slopes.gentlest();
        while let Some(first) = down.under(above, self.step(slope)) {
            let laid_at = |z: f64| {
                if stopped() { Err(WaterlineRefusal::Stopped) } else { self.laid(over, Layer { above, z }) }
            };
            let mut laid = laid_at(first)?;
            for _ in 0..MOST_TRIES {
                let asked = self.step(laid.gentlest.unwrap_or(slope));
                if above - laid.level.layer.z <= asked.mm * PAST {
                    break;
                }
                let Some(nearer) = down.under(above, asked) else { break };
                laid = laid_at(nearer)?;
            }
            above = laid.level.layer.z;
            // under a level of nothing the next wall may begin with the gentlest slope there is
            slope = laid.gentlest.unwrap_or(self.slopes.gentlest());
            out.push(laid.level);
        }
        Ok(out)
    }

    /// The step down on a wall of the slope `slope`.
    fn step(&self, slope: Angle) -> Length {
        match self.down {
            DownBy::Step(step) => step.length(),
            DownBy::Scallop { scallop, most } => {
                let slope = Angle::radians(slope.to_radians().max(self.slopes.gentlest().to_radians()));
                Length::mm(scallop.down(self.over.cutter(), slope).mm.min(most.length().mm))
            }
        }
    }

    /// What is cut at the level of `layer`.
    fn laid(&self, over: Over<'_>, layer: Layer) -> Result<Laid, WaterlineRefusal> {
        let free = self
            .over
            .free_at(FreeAsk { z: layer.z, over: self.window, tolerance: self.tolerance })
            .map_err(WaterlineRefusal::Surface)?;
        let mut stretches = Vec::new();
        let mut gentlest: Option<Angle> = None;
        for region in &free {
            for along in self.loops(region).ok_or(WaterlineRefusal::PieceNotLaid)? {
                let steep = self.steep(&along, over, layer.z).ok_or(WaterlineRefusal::PieceNotLaid)?;
                // a stretch shorter than a point is no cut
                stretches.extend(steep.stretches.into_iter().filter(|stretch| !stretch.pieces.is_empty()));
                gentlest = match (gentlest, steep.gentlest) {
                    (Some(one), Some(other)) if other.to_radians() < one.to_radians() => Some(other),
                    (one, other) => one.or(other),
                };
            }
        }
        Ok(Laid { level: Level { layer, stretches }, gentlest })
    }
}
