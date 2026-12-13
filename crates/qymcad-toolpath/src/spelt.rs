//! A drilling cycle spelt out: the rapids, the feeds and the pauses a cycle stands for, hole by hole. The one job owned
//! here: what a cycle does, read one way by the post of a controller that runs no cycle and by the drawing of the path
//! of an operation.

use qymcad_math::{Length, Point3};

use crate::{
    CycleReturn, DrillCycle, Dwell, FeedTable, Motion, Move, MoveKind, MoveRefusal, Peck, Toolpath, ToolpathWriter,
};

/// How far above the bottom of the last peck a spelt-out peck cycle comes back down at a rapid before it feeds again:
/// 0.010 inch, the clearance a controller's own peck cycle (`G83`) leaves.
const PECK_REENTRY: Length = Length::mm(0.254);

/// How far a chip-breaking cycle backs off after each peck: 0.010 inch, the back-off a controller's own cycle (`G73`)
/// makes by default (`LinuxCNC`: "a small distance"; Fanuc: parameter 5114).
const CHIP_BACK_OFF: Length = Length::mm(0.254);

/// Where a peck stands when the drill comes back up between two strokes.
#[derive(Clone, Copy, Debug)]
struct PeckAt {
    /// The level the last stroke reached.
    reached: f64,
    /// The retract plane.
    retract: f64,
}

/// The levels the drill rises and comes back down to between two strokes of `peck`: out to the retract plane and back
/// to just over the last reach for [`Peck::Steps`], a back-off for [`Peck::ChipBreak`], none for one stroke.
fn between(peck: Peck, at: PeckAt) -> impl Iterator<Item = f64> {
    let PeckAt { reached, retract } = at;
    let levels = match peck {
        Peck::Steps { .. } => vec![retract, (reached + PECK_REENTRY.mm).min(retract)],
        Peck::ChipBreak { .. } => vec![(reached + CHIP_BACK_OFF.mm).min(retract)],
        Peck::Whole | Peck::WholeDwell { .. } => Vec::new(),
    };
    levels.into_iter()
}

/// One move of a cycle spelt out: what the machine does for the cycle where the controller runs none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CycleMove {
    /// Across to over a hole, at the level the drill stands at.
    Across {
        /// Where it ends.
        to: Point3,
    },
    /// Up or down through the air over a hole.
    Rapid {
        /// Where it ends.
        to: Point3,
    },
    /// Down into the hole at the feed of the cycle.
    Feed {
        /// Where it ends.
        to: Point3,
    },
    /// A pause where the drill stands.
    Dwell {
        /// How long.
        dwell: Dwell,
    },
}

impl DrillCycle {
    /// THE CYCLE SPELT OUT: every hole in order - across to over it at the level the drill stands at (the start level
    /// over the first), down to the retract plane at a rapid, the strokes down at the feed (back to the retract plane
    /// between pecks of [`Peck::Steps`], back by 0.254 mm between pecks of [`Peck::ChipBreak`], a pause at the bottom
    /// of [`Peck::WholeDwell`]), up to the level of [`CycleReturn`].
    #[must_use]
    pub fn spelt_out(&self) -> Vec<CycleMove> {
        let spec = self.spec();
        let back = match spec.back {
            CycleReturn::Start => spec.start,
            CycleReturn::Retract => spec.retract,
        };
        let mut moves = Vec::new();
        let mut level = spec.start;
        for hole in &spec.holes {
            let at = |z: f64| Point3::at(*hole, z);
            moves.push(CycleMove::Across { to: at(level) });
            moves.push(CycleMove::Rapid { to: at(spec.retract) });
            let mut reached = spec.retract;
            for stroke in 1..=self.strokes() {
                if stroke > 1 {
                    moves.extend(
                        between(spec.peck, PeckAt { reached, retract: spec.retract })
                            .map(|z| CycleMove::Rapid { to: at(z) }),
                    );
                }
                let depth = self.depth_of(stroke);
                moves.push(CycleMove::Feed { to: at(depth) });
                reached = depth;
            }
            if let Peck::WholeDwell { dwell } = spec.peck {
                moves.push(CycleMove::Dwell { dwell });
            }
            moves.push(CycleMove::Rapid { to: at(back) });
            level = back;
        }
        moves
    }

    /// The level the stroke `stroke` (from 1) goes down to: a step below the retract plane for each, the last to the
    /// bottom itself - the count of strokes allows a hair of slack.
    fn depth_of(&self, stroke: u32) -> f64 {
        let spec = self.spec();
        match spec.peck.step() {
            Some(step) if stroke < self.strokes() => (spec.retract - step.mm * f64::from(stroke)).max(spec.bottom),
            Some(_) | None => spec.bottom,
        }
    }

    /// THE CYCLE AS A TOOLPATH, to be drawn ([`Toolpath::drawn`]): its moves spelt out, the rapids up as retracts, the
    /// feeds as plunges, the pauses left out (a pause draws no line). Never written to a file: the program carries the
    /// cycle itself.
    ///
    /// # Errors
    ///
    /// The refusal of the writer of the moves.
    pub fn toolpath(&self, feeds: FeedTable) -> Result<Toolpath, MoveRefusal> {
        let mut writer = ToolpathWriter::new(feeds);
        let mut height = self.spec().start;
        for step in self.spelt_out() {
            let kind = match step {
                CycleMove::Rapid { to } if to.z > height => MoveKind::Retract,
                CycleMove::Across { .. } | CycleMove::Rapid { .. } => MoveKind::Rapid,
                CycleMove::Feed { .. } => MoveKind::Plunge,
                CycleMove::Dwell { .. } => continue,
            };
            let motion = match step {
                CycleMove::Feed { to } => Motion::Line { to, feed: self.spec().feed },
                CycleMove::Across { to } | CycleMove::Rapid { to } => Motion::Rapid { to },
                CycleMove::Dwell { .. } => continue,
            };
            height = motion.to().z;
            writer.push(Move::new(kind, motion)?)?;
        }
        Ok(writer.finish())
    }
}
