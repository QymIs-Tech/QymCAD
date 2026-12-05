//! A drilling cycle of the toolpath as blocks: the controller's own cycle (`G98 G83 X Y Z R Q F` ... `G80`) where it
//! runs it, or the rapids and feeds the cycle stands for where it does not.
//!
//! One job: one [`DrillCycle`] -> blocks. The arrival over the first hole is the same for both forms; the spelt-out
//! form writes its moves through the motion blocks of [`crate::motion`], so its words follow the same modal rules as
//! every other move.

use qymcad_math::{Point2, Point3};
use qymcad_toolpath::{CycleReturn, DrillCycle, Peck};

use crate::PostRefusal;
use crate::emit::{Axis, Due, Run};
use crate::motion::AxisRule;
use crate::number::{Places, Same};
use crate::problem::NumberRole;
use crate::schema::{CycleFallback, CycleName, Distance, Repeat};

/// How far above the bottom of the last peck a spelt-out peck cycle comes back down at a rapid before it feeds again:
/// 0.010 inch, the clearance a controller's own peck cycle (`G83`) leaves.
const PECK_REENTRY_MM: f64 = 0.254;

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
            Peck::Steps { .. } => CycleName::Peck,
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
        let step = match spec.peck {
            Peck::Whole => None,
            Peck::Steps { step } => Some(self.length_of(step.mm)),
        };
        // An incremental controller reads Z and R of its own cycle as steps; the cycle is spelt out instead, which
        // is exact in either distance mode.
        let controller = self.controller;
        let native = match controller.distance {
            Distance::Absolute => controller.cycles.native.iter().find(|cycle| cycle.kind == name),
            Distance::Incremental => None,
        };
        let cycle = CycleRun { levels, step, strokes: cycle.strokes(), feed };
        match native {
            Some(native) => {
                let code = native.code.clone();
                self.native(&NativeRun { code, back: spec.back, cycle }, &holes)
            }
            None => match controller.cycles.otherwise {
                CycleFallback::Expand => self.spelt_out(cycle, &holes),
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
        self.split = Due::Done;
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
                words.push(format!("Z{}", self.number(NumberRole::Axis, run.cycle.levels.bottom)?));
                words.push(format!("R{}", self.number(NumberRole::Axis, run.cycle.levels.retract)?));
                if let Some(step) = run.cycle.step {
                    words.push(format!("Q{}", self.number(NumberRole::Axis, step)?));
                }
                let feed = self.number(NumberRole::Feed, run.cycle.feed)?;
                words.push(format!("F{feed}"));
                self.feed = Some(feed);
            }
            self.writer.block(&words)?;
        }
        self.place.set(Axis::Z, format.rounded(run.cycle.levels.back));
        self.writer.block(std::slice::from_ref(&controller.cycles.cancel))?;
        // The cancel word ends the motion mode: the next motion writes its word whatever it is.
        self.motion = None;
        Ok(())
    }

    /// The cycle spelt out in rapids and feeds over `holes`.
    fn spelt_out(&mut self, cycle: CycleRun, holes: &[Point2]) -> Result<(), PostRefusal> {
        let CycleRun { levels, step, strokes, feed } = cycle;
        let reentry = self.length_of(PECK_REENTRY_MM);
        for hole in holes {
            let here = self.place.get(Axis::Z).ok_or(PostRefusal::OutOfOrder)?;
            self.rapid_axes(Point3 { x: hole.x, y: hole.y, z: here }, AxisRule::PLAN)?;
            let at = |z: f64| Point3 { x: hole.x, y: hole.y, z };
            self.rapid_axes(at(levels.retract), AxisRule::HEIGHT)?;
            match step {
                None => self.line(at(levels.bottom), feed)?,
                Some(step) => {
                    let mut reached = levels.retract;
                    for peck in 1..=strokes {
                        if peck > 1 {
                            self.rapid_axes(at(levels.retract), AxisRule::HEIGHT)?;
                            self.rapid_axes(at((reached + reentry).min(levels.retract)), AxisRule::HEIGHT)?;
                        }
                        // the last stroke goes to the bottom itself: the count allows a hair of slack
                        let depth = if peck == strokes {
                            levels.bottom
                        } else {
                            (levels.retract - step * f64::from(peck)).max(levels.bottom)
                        };
                        self.line(at(depth), feed)?;
                        reached = depth;
                    }
                }
            }
            self.rapid_axes(at(levels.back), AxisRule::HEIGHT)?;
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
    /// How many strokes down each hole ([`DrillCycle::strokes`]).
    strokes: u32,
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
