//! A drilling cycle of the toolpath as blocks: the controller's own cycle (`G98 G83 X Y Z R Q F` ... `G80`) where it
//! runs it, or the rapids and feeds the cycle stands for where it does not.
//!
//! One job: one [`DrillCycle`] -> blocks. The arrival over the first hole is the same for both forms; the spelt-out
//! form writes its moves through the motion blocks of [`crate::motion`], so its words follow the same modal rules as
//! every other move.

use qymcad_curve2::thread::Hand;
use qymcad_math::{Point2, Point3};
use qymcad_toolpath::{CycleMove, CycleReturn, DrillCycle, Peck};

use crate::PostRefusal;
use crate::emit::{Axis, Run};
use crate::motion::AxisRule;
use crate::number::{Places, Same};
use crate::problem::NumberRole;
use crate::schema::{CycleFallback, CycleName, Distance, FirstMove, Repeat};

/// The levels of one cycle in program units.
#[derive(Clone, Copy, Debug)]
struct Levels {
    /// Where the drill arrives over the first hole.
    start: f64,
    /// The plane it feeds down from (R).
    retract: f64,
    /// The deepest the tip goes.
    bottom: f64,
    /// Where it returns between holes and after the last.
    back: f64,
}

impl Run<'_> {
    /// A drilling cycle.
    pub(crate) fn drill(&mut self, cycle: &DrillCycle) -> Result<(), PostRefusal> {
        let spec = cycle.spec();
        let name = match spec.peck {
            Peck::Whole => CycleName::Drill,
            Peck::WholeDwell { .. } => CycleName::DrillDwell,
            Peck::Steps { .. } => CycleName::Peck,
            Peck::ChipBreak { .. } => CycleName::ChipBreak,
            Peck::Tapped { hand: Hand::Right } => CycleName::Tap,
            Peck::Tapped { hand: Hand::Left } => CycleName::TapLeft,
            Peck::FedOut { dwell: None } => CycleName::FeedOut,
            Peck::FedOut { dwell: Some(_) } => CycleName::FeedOutDwell,
        };
        let feed = self.feed_of(spec.feed)?;
        let levels = Levels {
            start: self.length_of(spec.start),
            retract: self.length_of(spec.retract),
            bottom: self.length_of(spec.bottom),
            back: match spec.back {
                CycleReturn::Start => self.length_of(spec.start),
                CycleReturn::Retract => self.length_of(spec.retract),
            },
        };
        let holes: Vec<Point2> = spec.holes.iter().map(|hole| self.plan_of(*hole)).collect();
        let Some(first) = holes.first() else {
            return Ok(());
        };
        self.arrive(*first, levels.start)?;
        let step = spec.peck.step().map(|step| self.length_of(step.mm));
        let dwell = match spec.peck {
            Peck::WholeDwell { dwell } | Peck::FedOut { dwell: Some(dwell) } => Some(dwell.time().as_secs_f64()),
            Peck::Whole
            | Peck::Steps { .. }
            | Peck::ChipBreak { .. }
            | Peck::Tapped { .. }
            | Peck::FedOut { dwell: None } => None,
        };
        // An incremental controller reads Z and R of its own cycle as steps; the cycle is spelt out instead, which
        // is exact in either distance mode.
        let controller = self.controller;
        let native = match controller.distance {
            Distance::Absolute => controller.cycles.native.iter().find(|cycle| cycle.kind == name),
            Distance::Incremental => None,
        };
        let run = CycleRun { levels, step, dwell, feed };
        // A tap spelt out in feeds runs with no spindle held to its feed and strips its thread or breaks: refused.
        let spelt = match spec.peck {
            Peck::Tapped { .. } => CycleFallback::Refuse,
            Peck::Whole
            | Peck::WholeDwell { .. }
            | Peck::Steps { .. }
            | Peck::ChipBreak { .. }
            | Peck::FedOut { .. } => controller.cycles.otherwise,
        };
        match native {
            Some(native) => {
                if let Some(word) = &native.spindle_word {
                    let speed = self.speed.ok_or(PostRefusal::CycleNotWritable { cycle: name })?;
                    let speed = format!("S{}", self.number(NumberRole::Spindle, speed)?);
                    self.writer.block(&[word.clone(), speed])?;
                }
                let code = native.code.clone();
                self.native(&NativeRun { code, back: spec.back, cycle: run }, &holes)
            }
            None => match spelt {
                CycleFallback::Expand => self.spelt_out(cycle, feed, name),
                CycleFallback::Refuse => Err(PostRefusal::CycleNotWritable { cycle: name }),
            },
        }
    }

    /// Over `hole` at `level`: up first where the tool stands lower, so it never crosses over the work below the level.
    fn arrive(&mut self, hole: Point2, level: f64) -> Result<(), PostRefusal> {
        let over = Point3 { x: hole.x, y: hole.y, z: level };
        let Some(z) = self.place.get(Axis::Z) else {
            return self.rapid(over);
        };
        self.first_move = FirstMove::AsWritten;
        if z < level {
            self.rapid_axes(over, AxisRule::HEIGHT)?;
            self.rapid_axes(over, AxisRule::PLAN)
        } else {
            self.rapid_axes(over, AxisRule::PLAN)?;
            self.rapid_axes(over, AxisRule::HEIGHT)
        }
    }

    /// The controller's own cycle over `holes`, then its cancel word.
    fn native(&mut self, run: &NativeRun, holes: &[Point2]) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let format = self.format(NumberRole::Axis);
        let every = controller.cycles.points == Repeat::Every;
        for (index, hole) in holes.iter().enumerate() {
            let full = index == 0 || every;
            let mut words = Vec::new();
            if index == 0 {
                words.push(match run.back {
                    CycleReturn::Start => controller.cycles.back_to.initial.clone(),
                    CycleReturn::Retract => controller.cycles.back_to.retract.clone(),
                });
                words.push(run.code.clone());
            }
            let over = Point3 { x: hole.x, y: hole.y, z: run.cycle.levels.bottom };
            for axis in [Axis::X, Axis::Y] {
                let target = format.rounded(axis.of(over));
                let changed =
                    self.place.get(axis).is_none_or(|old| format.same_digits(Places { old, new: target }) == Same::No);
                if full || changed {
                    words.push(format!("{}{}", axis.letter(), self.number(NumberRole::Axis, target)?));
                }
                self.place.set(axis, target);
            }
            if full {
                words.extend(self.cycle_words(run.cycle)?);
            }
            self.writer.block(&words)?;
        }
        self.place.set(Axis::Z, format.rounded(run.cycle.levels.back));
        self.writer.block(std::slice::from_ref(&controller.cycles.cancel))?;
        // The cancel word ends the motion mode: the next motion writes its word whatever it is.
        self.motion = None;
        Ok(())
    }

    /// The words of a full block of a cycle after its place: `Z` its bottom, `R` its retract plane, `Q` its peck, `P`
    /// its pause, `F` its feed - each where the cycle has it.
    fn cycle_words(&mut self, cycle: CycleRun) -> Result<Vec<String>, PostRefusal> {
        let mut words = vec![
            format!("Z{}", self.number(NumberRole::Axis, cycle.levels.bottom)?),
            format!("R{}", self.number(NumberRole::Axis, cycle.levels.retract)?),
        ];
        if let Some(step) = cycle.step {
            words.push(format!("Q{}", self.number(NumberRole::Axis, step)?));
        }
        if let Some(seconds) = cycle.dwell {
            words.push(self.dwell_word(seconds)?);
        }
        let feed = self.number(NumberRole::Feed, cycle.feed)?;
        words.push(format!("F{feed}"));
        self.feed = Some(feed);
        Ok(words)
    }

    /// The cycle spelt out in rapids, feeds and pauses ([`DrillCycle::spelt_out`]), at `feed` program units per
    /// minute; the arrival over the first hole is written already, so its move writes nothing.
    fn spelt_out(&mut self, cycle: &DrillCycle, feed: f64, name: CycleName) -> Result<(), PostRefusal> {
        for step in cycle.spelt_out() {
            match step {
                CycleMove::Across { to } => self.rapid_axes(self.point_of(to), AxisRule::PLAN)?,
                CycleMove::Rapid { to } => self.rapid_axes(self.point_of(to), AxisRule::HEIGHT)?,
                CycleMove::Feed { to } | CycleMove::FeedOut { to } => self.line(self.point_of(to), feed)?,
                CycleMove::Dwell { dwell } => self.dwell(dwell.time().as_secs_f64())?,
                // Only a tap turns the spindle within its cycle, and a tap is never spelt out.
                CycleMove::Spindle { .. } => return Err(PostRefusal::CycleNotWritable { cycle: name }),
            }
        }
        Ok(())
    }
}

/// One cycle in program units, in either form.
#[derive(Clone, Copy, Debug)]
struct CycleRun {
    /// Its levels.
    levels: Levels,
    /// The peck; none for a cycle in one stroke.
    step: Option<f64>,
    /// The pause at the bottom, seconds; none for a cycle with no pause.
    dwell: Option<f64>,
    /// The feed per minute.
    feed: f64,
}

/// What the controller's own cycle is written with.
#[derive(Clone, Debug)]
struct NativeRun {
    /// The word of the cycle (`G83`).
    code: String,
    /// Where it returns between holes.
    back: CycleReturn,
    /// The cycle.
    cycle: CycleRun,
}
