//! The engine: the program of one operation and one controller -> the text of one G-code file.
//!
//! One job: walk the steps of the program in order and decide, for each, which words a block holds, holding what the
//! controller believes - where the tool stands, which motion and feed are in force, which plane, which tool - so a
//! word is written only where the controller's modal rules ask it. The spelling of a line is the writer's
//! ([`crate::writer`]); motions and arcs are in [`crate::motion`], drilling cycles in [`crate::cycle`]. The engine
//! holds no fact of any controller: every word, format and switch comes from the [`Controller`].

use qymcad_math::{Point2, Point3};
use qymcad_toolpath::{CompSide, CompWord, Coolant, FeedRef, FeedTable, Spindle, SpindleTurn, Step, ToolChange};

use crate::controller::TemplateLine;
use crate::job::{Job, ProgramUnits};
use crate::number::NumberFormat;
use crate::problem::{CoolantName, NumberRole};
use crate::schema::{
    ArcPlane, BlockName, CompensationFile, Distance, DwellUnit, FirstMove, NameOnNumber, ProgramNumber, RegisterWord,
    SpindleOrder, Tape, ToolLength, UnitWords,
};
use crate::template::{Placeholder, Template};
use crate::writer::{Numbering, Writer};
use qymcad_value::LengthUnit;

use crate::{Controller, PostRefusal};

/// The word of absolute distance. The words of the distance modes and of the planes are the same on every
/// controller of RS274 descent; one that spells them otherwise is
/// a plugin's.
pub(crate) const ABSOLUTE: &str = "G90";

/// The word of incremental distance.
pub(crate) const INCREMENTAL: &str = "G91";

/// The text of one G-code file and the extension it is saved with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GCode {
    text: String,
    extension: String,
}

impl GCode {
    /// The text, every line ended by the controller's line end.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The extension of the file, without the dot.
    #[must_use]
    pub fn extension(&self) -> &str {
        &self.extension
    }
}

/// The program of `job` written for `controller`.
///
/// # Errors
///
/// The [`PostRefusal`] of the first step the controller cannot be told; no text is returned in part.
pub fn emit(job: Job<'_>, controller: &Controller) -> Result<GCode, PostRefusal> {
    let mut run = Run::new(job, controller);
    run.open()?;
    for (index, step) in job.program.steps().iter().enumerate() {
        run.step(index, step)?;
    }
    run.close()?;
    Ok(GCode { text: run.writer.finish(), extension: controller.extension.clone() })
}

/// A motion mode in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MotionMode {
    /// `G0`.
    Rapid,
    /// `G1`.
    Linear,
    /// `G2`.
    Clockwise,
    /// `G3`.
    Counter,
}

/// One linear axis of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

impl Axis {
    /// The three axes in the order their words are written.
    pub(crate) const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// The letter of the axis word.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        }
    }

    /// The coordinate of `point` on this axis.
    pub(crate) const fn of(self, point: Point3) -> f64 {
        match self {
            Axis::X => point.x,
            Axis::Y => point.y,
            Axis::Z => point.z,
        }
    }
}

/// Where the controller believes the tool stands: each axis in program units, rounded as it was written; none where
/// no block has told it since the start or the last tool change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Place {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
}

impl Place {
    /// The coordinate on `axis`.
    pub(crate) const fn get(self, axis: Axis) -> Option<f64> {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    /// The coordinate on `axis` set to `value`.
    pub(crate) fn set(&mut self, axis: Axis, value: f64) {
        match axis {
            Axis::X => self.x = Some(value),
            Axis::Y => self.y = Some(value),
            Axis::Z => self.z = Some(value),
        }
    }

    /// The place when every axis is known.
    pub(crate) fn known(self) -> Option<Point3> {
        Some(Point3 { x: self.x?, y: self.y?, z: self.z? })
    }
}

/// Whether something the controller asks after a tool change is still to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// Still to do on the next motion.
    Now,
    /// Done, or not asked.
    Done,
}

/// The state of one file being written.
pub(crate) struct Run<'a> {
    pub(crate) job: Job<'a>,
    pub(crate) controller: &'a Controller,
    pub(crate) writer: Writer<'a>,
    pub(crate) place: Place,
    /// Where the last motion of the toolpath ended as laid, in program units, before the rounding of `place`; none
    /// after a tool change or a drilling cycle.
    pub(crate) laid: Option<Point3>,
    pub(crate) motion: Option<MotionMode>,
    pub(crate) feed: Option<String>,
    pub(crate) plane: Option<ArcPlane>,
    pub(crate) feeds: Option<FeedTable>,
    pub(crate) tool: Option<&'a ToolChange>,
    /// How the next rapid is written: in two blocks while it is the first after a tool change.
    pub(crate) first_move: FirstMove,
    /// The tool length word on the first block that moves Z after a tool change: the tool number.
    pub(crate) length: Option<u32>,
    /// The speed the spindle was last started at, rpm: the speed word of a rigid tapping.
    pub(crate) speed: Option<f64>,
    /// The words of cutter compensation going on or off, written on the next straight feed; none for none asked.
    pub(crate) compensation: Vec<String>,
}

impl<'a> Run<'a> {
    /// A file not yet begun.
    fn new(job: Job<'a>, controller: &'a Controller) -> Run<'a> {
        Run {
            job,
            controller,
            writer: Writer::new(controller),
            place: Place::default(),
            laid: None,
            motion: None,
            feed: None,
            plane: None,
            feeds: None,
            tool: None,
            first_move: FirstMove::AsWritten,
            length: None,
            speed: None,
            compensation: Vec::new(),
        }
    }

    /// The opening mark, the program number and the start and safe-start blocks.
    fn open(&mut self) -> Result<(), PostRefusal> {
        let controller = self.controller;
        if controller.program.tape == Tape::Percent {
            self.writer.plain("%")?;
        }
        let number = self.job.info.number;
        if let (ProgramNumber::Word { max, name, .. }, Some(code)) =
            (&controller.program.number, controller.number_word(number))
        {
            if number > *max {
                return Err(PostRefusal::ProgramNumberOutOfFormat { number, max: *max });
            }
            let said = self.job.names.name(&self.job.info.name);
            let comment = match name {
                NameOnNumber::Comment => Some(said.as_str()),
                NameOnNumber::Bare => None,
            };
            self.writer.code(&code, comment, Numbering::Unnumbered)?;
        }
        self.blocks(BlockName::Start, 0)?;
        self.blocks(BlockName::SafeStart, 0)
    }

    /// The end blocks and the closing mark.
    fn close(&mut self) -> Result<(), PostRefusal> {
        self.blocks(BlockName::End, self.job.program.steps().len())?;
        if self.controller.program.tape == Tape::Percent {
            self.writer.plain("%")?;
        }
        Ok(())
    }

    /// The step at `index`.
    fn step(&mut self, index: usize, step: &'a Step) -> Result<(), PostRefusal> {
        match step {
            Step::Note(name) => {
                let text = self.job.names.name(name);
                self.writer.comment(&text)
            }
            Step::ToolChange(change) => self.change_tool(index, change),
            Step::Spindle(spindle) => self.spindle(*spindle),
            Step::Coolant(coolant) => self.coolant(*coolant),
            Step::Feeds(table) => {
                self.feeds = Some(*table);
                Ok(())
            }
            Step::Dwell(dwell) => self.dwell(dwell.time().as_secs_f64()),
            Step::Move(motion) => self.motion(motion.motion()),
            Step::Drill(cycle) => {
                self.laid = None;
                self.drill(cycle)
            }
            Step::Compensation(word) => self.compensate(*word),
        }
    }

    /// The words of cutter compensation `word` held for the next straight feed, which they go on or off along.
    fn compensate(&mut self, word: CompWord) -> Result<(), PostRefusal> {
        let CompensationFile::Words { left, right, off, register } = &self.controller.compensation else {
            return Err(PostRefusal::CompensationNotRead);
        };
        if !self.compensation.is_empty() {
            return Err(PostRefusal::OutOfOrder);
        }
        self.compensation = match word {
            CompWord::Off => vec![off.clone()],
            CompWord::On { side, register: number } => {
                let side = match side {
                    CompSide::Left => left.clone(),
                    CompSide::Right => right.clone(),
                };
                match register {
                    RegisterWord::Letter(letter) => vec![side, format!("{letter}{}", number.get())],
                    RegisterWord::WithTool => vec![side],
                }
            }
        };
        Ok(())
    }

    /// A tool change: its blocks, then nobody knows where the tool stands.
    fn change_tool(&mut self, index: usize, change: &'a ToolChange) -> Result<(), PostRefusal> {
        self.tool = Some(change);
        self.blocks(BlockName::ToolChange, index)?;
        self.place = Place::default();
        self.laid = None;
        self.first_move = self.controller.tool_change.first_move;
        self.length = match self.controller.tool_change.length {
            ToolLength::WithFirstZ { .. } => Some(change.number.get()),
            ToolLength::ByBlocks => None,
        };
        Ok(())
    }

    /// The spindle started or stopped.
    fn spindle(&mut self, spindle: Spindle) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let words = &controller.spindle;
        match spindle {
            Spindle::On { speed, turn } => {
                self.speed = Some(speed.rpm());
                let speed = format!("S{}", self.number(NumberRole::Spindle, speed.rpm())?);
                let turn = match turn {
                    SpindleTurn::Clockwise => words.clockwise.clone(),
                    SpindleTurn::CounterClockwise => words.counter.clone(),
                };
                let block = match words.order {
                    SpindleOrder::SpeedFirst => [speed, turn],
                    SpindleOrder::TurnFirst => [turn, speed],
                };
                self.writer.block(&block)
            }
            Spindle::Off => self.writer.block(std::slice::from_ref(&words.stop)),
        }
    }

    /// The coolant.
    fn coolant(&mut self, coolant: Coolant) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let words = &controller.coolant;
        let word = match coolant {
            Coolant::Off => words.off.clone(),
            Coolant::Flood => {
                words.flood.clone().ok_or(PostRefusal::CoolantNotWritable { coolant: CoolantName::Flood })?
            }
            Coolant::Mist => {
                words.mist.clone().ok_or(PostRefusal::CoolantNotWritable { coolant: CoolantName::Mist })?
            }
        };
        self.writer.block(&[word])
    }

    /// A pause of `seconds`.
    pub(crate) fn dwell(&mut self, seconds: f64) -> Result<(), PostRefusal> {
        let block = [self.controller.dwell.code.clone(), self.dwell_word(seconds)?];
        self.writer.block(&block)
    }

    /// THE WORD OF A PAUSE of `seconds` (`P0.5`, `P500`): its letter and the time in the controller's unit and format -
    /// the one for a pause of its own and for the pause of a drilling cycle (`G82`).
    pub(crate) fn dwell_word(&self, seconds: f64) -> Result<String, PostRefusal> {
        Ok(format!("{}{}", self.controller.dwell.letter, self.dwell_time(seconds)?))
    }

    /// The time of a pause of `seconds` in the unit and the format of the controller.
    pub(crate) fn dwell_time(&self, seconds: f64) -> Result<String, PostRefusal> {
        let time = match self.controller.dwell.unit {
            DwellUnit::Seconds => seconds,
            DwellUnit::Milliseconds => seconds * 1000.0,
        };
        self.number(NumberRole::Dwell, time)
    }

    /// The lines of the block list `block`, filled for the step at `index`.
    fn blocks(&mut self, block: BlockName, index: usize) -> Result<(), PostRefusal> {
        let controller = self.controller;
        for line in controller.blocks.list(block) {
            match line {
                TemplateLine::Code(code) => {
                    let text = self.fill(code, block, index)?;
                    self.writer.code(&text, None, Numbering::Numbered)?;
                }
                TemplateLine::Comment(comment) => {
                    let text = self.fill(comment, block, index)?;
                    self.writer.comment(&text)?;
                }
                TemplateLine::CodeComment { code, comment } => {
                    let words = self.fill(code, block, index)?;
                    let text = self.fill(comment, block, index)?;
                    self.writer.code(&words, Some(&text), Numbering::Numbered)?;
                }
            }
            let names_plane = match line {
                TemplateLine::Code(code) | TemplateLine::CodeComment { code, .. } => code.mentions(Placeholder::Plane),
                TemplateLine::Comment(_) => false,
            };
            if names_plane {
                self.plane = Some(ArcPlane::Xy);
            }
        }
        Ok(())
    }

    /// `template` filled for a line of `block`, for the step at `index`.
    fn fill(&self, template: &Template, block: BlockName, index: usize) -> Result<String, PostRefusal> {
        template.fill(|slot| self.value(slot, block, index))
    }

    /// The value of `slot` in a line of `block`, for the step at `index`.
    fn value(&self, slot: Placeholder, block: BlockName, index: usize) -> Result<String, PostRefusal> {
        let controller = self.controller;
        match slot {
            Placeholder::ProgramName => Ok(self.job.names.name(&self.job.info.name)),
            Placeholder::ProgramNumber => Ok(match &controller.program.number {
                ProgramNumber::Word { digits, .. } => {
                    format!("{:0width$}", self.job.info.number, width = usize::from(*digits))
                }
                ProgramNumber::NotWritten => self.job.info.number.to_string(),
            }),
            Placeholder::Units => Ok(match &controller.units {
                UnitWords::Words { metric, inch } => match self.job.info.units {
                    ProgramUnits::Millimetres => metric.clone(),
                    ProgramUnits::Inches => inch.clone(),
                },
                UnitWords::Omitted => String::new(),
            }),
            Placeholder::Distance => Ok(match controller.distance {
                Distance::Absolute => ABSOLUTE.to_owned(),
                Distance::Incremental => INCREMENTAL.to_owned(),
            }),
            Placeholder::Plane => Ok(plane_word(ArcPlane::Xy).to_owned()),
            Placeholder::Offset => self.offset_word(),
            Placeholder::ToolNumber => self.tool_for(block).map(|tool| tool.number.get().to_string()),
            Placeholder::ToolName => self.tool_for(block).map(|tool| self.job.names.name(&tool.about)),
            Placeholder::ToolDiameter => {
                let tool = self.tool_for(block)?;
                self.number(NumberRole::Axis, self.length_of(tool.diameter.length().mm))
            }
            Placeholder::SpindleRpm => {
                let speed = self.job.program.steps().iter().skip(index).find_map(|step| match step {
                    Step::Spindle(Spindle::On { speed, .. }) => Some(*speed),
                    Step::Spindle(Spindle::Off)
                    | Step::Note(_)
                    | Step::ToolChange(_)
                    | Step::Coolant(_)
                    | Step::Feeds(_)
                    | Step::Dwell(_)
                    | Step::Move(_)
                    | Step::Drill(_)
                    | Step::Compensation(_) => None,
                });
                let speed = speed.ok_or(PostRefusal::NoSpindleSpeed { block })?;
                self.number(NumberRole::Spindle, speed.rpm())
            }
        }
    }

    /// The tool a line of `block` names: in the header, the first tool of the program; elsewhere, the tool in hand.
    fn tool_for(&self, block: BlockName) -> Result<&'a ToolChange, PostRefusal> {
        let tool = match block {
            BlockName::Start | BlockName::SafeStart => self.job.program.steps().iter().find_map(|step| match step {
                Step::ToolChange(change) => Some(change),
                Step::Note(_)
                | Step::Spindle(_)
                | Step::Coolant(_)
                | Step::Feeds(_)
                | Step::Dwell(_)
                | Step::Move(_)
                | Step::Drill(_)
                | Step::Compensation(_) => None,
            }),
            BlockName::ToolChange | BlockName::End => self.tool,
        };
        tool.ok_or(PostRefusal::NoTool { block })
    }

    /// The word of the program's work offset.
    fn offset_word(&self) -> Result<String, PostRefusal> {
        let offset = self.job.info.offset;
        self.controller.offset_word(offset).ok_or(PostRefusal::OffsetNotWritable { index: offset.index() })
    }

    /// The digits of `value` in the format of `role`.
    pub(crate) fn number(&self, role: NumberRole, value: f64) -> Result<String, PostRefusal> {
        self.format(role).write(value).ok_or(PostRefusal::NumberOutOfFormat { role, value })
    }

    /// The format of `role`.
    pub(crate) fn format(&self, role: NumberRole) -> NumberFormat {
        let formats = &self.controller.numbers;
        match role {
            NumberRole::Axis => formats.axis,
            NumberRole::Feed => formats.feed,
            NumberRole::Spindle => formats.spindle,
            NumberRole::Dwell => formats.dwell,
        }
    }

    /// A length of the toolpath (millimetres) in program units.
    pub(crate) fn length_of(&self, mm: f64) -> f64 {
        match self.job.info.units {
            ProgramUnits::Millimetres => mm,
            ProgramUnits::Inches => mm / LengthUnit::Inch.millimetres(),
        }
    }

    /// A point of the toolpath in program units.
    pub(crate) fn point_of(&self, point: Point3) -> Point3 {
        Point3 { x: self.length_of(point.x), y: self.length_of(point.y), z: self.length_of(point.z) }
    }

    /// A point of the plane in program units.
    pub(crate) fn plan_of(&self, point: Point2) -> Point2 {
        Point2 { x: self.length_of(point.x), y: self.length_of(point.y) }
    }

    /// The feed `which` names, in program units per minute.
    pub(crate) fn feed_of(&self, which: FeedRef) -> Result<f64, PostRefusal> {
        let table = self.feeds.ok_or(PostRefusal::OutOfOrder)?;
        Ok(self.length_of(table.feed(which).mm_per_min()))
    }
}

/// The word of `plane`.
pub(crate) const fn plane_word(plane: ArcPlane) -> &'static str {
    match plane {
        ArcPlane::Xy => "G17",
        ArcPlane::Xz => "G18",
        ArcPlane::Yz => "G19",
    }
}
