//! THE PROFILE OF A MACHINE TOOL: the controller it is driven by, how far its axes travel, its table, the range of its
//! spindle, its rapids and its fastest feeds, and how a tool is changed - each "not known" said as such, never as a
//! zero. A profile is a resource: a person brings a RON file, the built-in ones (`generic-*`) are the same files baked
//! in. The one job owned here: the one reader of a profile, checked whole at the boundary, and the name it is shown
//! by.

use std::num::NonZeroU16;

use include_dir::{Dir, include_dir};
use qymcad_home::{
    BuiltIn, Limits, Put, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, RonFault, RonPlaced, RonWrong,
    quoted, ron_file, ron_format, with_values,
};
use qymcad_math::Length;
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, Said, Tone, key};
use qymcad_toolpath::{
    AxisFeeds, ChangeSeconds, Feed, HolderStep, InputRefusal, MachineFrame, MachineLimits, RecordName, SpindleLimits,
    SpindleNose, SpindleSpeed,
};
use serde::{Deserialize, Serialize};

use crate::copy::CopyAs;

/// The largest profile file read: a profile is some twenty lines; 16 KiB holds one with long comments.
const MAX_MACHINE_BYTES: u64 = 16 * 1024;

/// The format of the profile files this build reads.
const FORMAT: u32 = 1;

/// The built-in profiles, embedded at build time from `machines` beside this crate's manifest. Read only.
static BUILT_IN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/machines");

/// The keys of the catalogue the built-in profiles name themselves by.
const KNOWN_NAMES: [Key; 7] = [
    key!("cam-machine-generic-router"),
    key!("cam-machine-generic-mill"),
    key!("cam-machine-typical-3018"),
    key!("cam-machine-typical-hobby"),
    key!("cam-machine-typical-workshop"),
    key!("cam-machine-typical-bench-mill"),
    key!("cam-machine-typical-vmc"),
];

/// The built-in profiles as the resource engine takes them.
#[must_use]
pub fn built_in_machines() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN, ResourceKind::Machine)
}

/// A PROFILE OF A MACHINE TOOL, every part of it checked. Made only by [`Machine::parse`] (or [`Resource::read`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    id: ResourceId,
    name: RecordName,
    controller: ResourceId,
    travels: Travels,
    table: Table,
    spindle: SpindleRange,
    rapid: AxisRates,
    feed_most: AxisRates,
    frame: MachineFrame,
    tool_change: ToolChange,
    change_time: Option<ChangeSeconds>,
    spindle_nose: Option<SpindleNose>,
    source: String,
}

/// How far the axes travel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Travels {
    /// Not known.
    Unknown,
    /// Known.
    Known(TravelBox),
}

/// The travels of the three axes, each above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TravelBox {
    x: Length,
    y: Length,
    z: Length,
}

impl TravelBox {
    /// The travel of X.
    #[must_use]
    pub fn x(self) -> Length {
        self.x
    }

    /// The travel of Y.
    #[must_use]
    pub fn y(self) -> Length {
        self.y
    }

    /// The travel of Z.
    #[must_use]
    pub fn z(self) -> Length {
        self.z
    }
}

/// The table the parts stand on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Table {
    /// Its size is not told.
    Unknown,
    /// A plate of a size.
    Plate(PlateSize),
}

/// The size of a table, each number above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateSize {
    width: Length,
    depth: Length,
    thickness: Option<Length>,
}

impl PlateSize {
    /// Along X.
    #[must_use]
    pub fn width(self) -> Length {
        self.width
    }

    /// Along Y.
    #[must_use]
    pub fn depth(self) -> Length {
        self.depth
    }

    /// Down from its top; `None` where it is not told.
    #[must_use]
    pub fn thickness(self) -> Option<Length> {
        self.thickness
    }
}

/// The speeds the spindle turns at.
#[derive(Clone, Debug, PartialEq)]
pub enum SpindleRange {
    /// Not known.
    Unknown,
    /// From the slowest to the fastest.
    Range(RpmRange),
    /// The steps of a dial turned by hand, rising: what a trimmer held for a spindle turns at.
    Steps(Vec<SpindleSpeed>),
}

impl SpindleRange {
    /// The slowest and the fastest; `None` while not known.
    #[must_use]
    pub fn ends(&self) -> Option<RpmRange> {
        match self {
            SpindleRange::Unknown => None,
            SpindleRange::Range(range) => Some(*range),
            SpindleRange::Steps(steps) => Some(RpmRange { min: *steps.first()?, max: *steps.last()? }),
        }
    }
}

/// The slowest and the fastest speed of the spindle, the slowest not above the fastest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RpmRange {
    min: SpindleSpeed,
    max: SpindleSpeed,
}

impl RpmRange {
    /// The slowest.
    #[must_use]
    pub fn min(self) -> SpindleSpeed {
        self.min
    }

    /// The fastest.
    #[must_use]
    pub fn max(self) -> SpindleSpeed {
        self.max
    }
}

/// The rates of the axes: the rapids, or the fastest feed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AxisRates {
    /// Not known.
    Unknown,
    /// Known.
    Known(AxisFeeds),
}

/// How a tool is changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolChange {
    /// By the person, the program stopped.
    ByHand,
    /// By a changer of pockets.
    Changer {
        /// How many tools it holds.
        pockets: NonZeroU16,
    },
}

/// Why a file is no profile of a machine.
#[derive(Clone, Debug, PartialEq)]
pub enum MachineProblem {
    /// A folder was given where a profile is one file.
    NotAFile,
    /// The file is larger than any profile.
    TooBig {
        /// The largest profile file read, in bytes.
        limit: u64,
    },
    /// The file is not text.
    NotText,
    /// The text is not a profile in RON (a field misspelt, a value of the wrong kind, a field missing).
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// The file is of a format this build does not read.
    Newer {
        /// The format of the file.
        format: u32,
    },
    /// The id is empty, holds a control character, or has spaces at its ends.
    BadId,
    /// The id of the controller is no id.
    BadController,
    /// A travel of an axis is not above zero.
    TravelNotPositive,
    /// A size of the table is not above zero.
    PlateNotPositive,
    /// A speed of the spindle is not above zero, or the slowest is above the fastest.
    SpindleRangeBad,
    /// A rapid or a fastest feed is not above zero.
    RateNotPositive,
    /// A changer of no pockets.
    NoPockets,
    /// The time of a tool change is not above zero.
    ChangeTimeNotPositive,
    /// The nose of the spindle has no step, more than sixteen, or a size not above zero.
    NoseBad {
        /// What of its steps does not hold, in the words of the law of a holder.
        why: InputRefusal,
    },
}

impl From<RonFault> for MachineProblem {
    fn from(fault: RonFault) -> MachineProblem {
        match fault {
            RonFault::TooBig { limit } => MachineProblem::TooBig { limit },
            RonFault::NotText => MachineProblem::NotText,
            RonFault::NotRon(RonPlaced { line, column, wrong }) => MachineProblem::NotRon { line, column, wrong },
        }
    }
}

impl Said for MachineProblem {
    fn phrase(&self) -> Phrase {
        match self {
            MachineProblem::NotAFile => Phrase::new(key!("machine-problem-not-a-file")),
            MachineProblem::TooBig { limit } => {
                Phrase::new(key!("machine-problem-too-big")).with("limit", Arg::count(*limit))
            }
            MachineProblem::NotText => Phrase::new(key!("machine-problem-not-text")),
            MachineProblem::NotRon { line, column, wrong } => Phrase::new(key!("machine-problem-not-ron"))
                .with("line", Arg::count(*line))
                .with("column", Arg::count(*column))
                .with("wrong", wrong.said()),
            MachineProblem::Newer { format } => {
                Phrase::new(key!("machine-problem-newer")).with("format", Arg::count(*format))
            }
            MachineProblem::BadId => Phrase::new(key!("machine-problem-bad-id")),
            MachineProblem::BadController => Phrase::new(key!("machine-problem-bad-controller")),
            MachineProblem::TravelNotPositive => Phrase::new(key!("machine-problem-travel-not-positive")),
            MachineProblem::PlateNotPositive => Phrase::new(key!("machine-problem-plate-not-positive")),
            MachineProblem::SpindleRangeBad => Phrase::new(key!("machine-problem-spindle-range-bad")),
            MachineProblem::RateNotPositive => Phrase::new(key!("machine-problem-rate-not-positive")),
            MachineProblem::NoPockets => Phrase::new(key!("machine-problem-no-pockets")),
            MachineProblem::ChangeTimeNotPositive => Phrase::new(key!("machine-problem-change-time")),
            MachineProblem::NoseBad { why } => {
                Phrase::new(key!("machine-problem-nose-bad")).with("why", Arg::Phrase(Box::new(why.phrase())))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MachineProblem::NotAFile
            | MachineProblem::TooBig { .. }
            | MachineProblem::NotText
            | MachineProblem::NotRon { .. }
            | MachineProblem::Newer { .. }
            | MachineProblem::BadId
            | MachineProblem::BadController
            | MachineProblem::TravelNotPositive
            | MachineProblem::PlateNotPositive
            | MachineProblem::SpindleRangeBad
            | MachineProblem::RateNotPositive
            | MachineProblem::NoPockets
            | MachineProblem::ChangeTimeNotPositive
            | MachineProblem::NoseBad { .. } => Tone::Refusal,
        }
    }
}

/// A profile as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename = "Machine")]
struct MachineFile {
    #[expect(dead_code, reason = "read by `ron_format` first; named here so the file's every field is known")]
    format: u32,
    id: String,
    name: RecordName,
    controller: String,
    travels: TravelsFile,
    table: TableFile,
    spindle: SpindleFile,
    rapid: RatesFile,
    feed_most: RatesFile,
    #[serde(default)]
    frame: MachineFrame,
    tool_change: ToolChangeFile,
    #[serde(default)]
    tool_change_time: ChangeTimeFile,
    #[serde(default)]
    spindle_nose: NoseFile,
    #[serde(default)]
    source: String,
}

/// The nose of the spindle as the file writes it: told where the maker of the machine gives its sizes, or, of a
/// typical machine, as the machines of its kind carry.
#[derive(Clone, Default, Deserialize, Serialize)]
pub(crate) enum NoseFile {
    #[default]
    Unknown,
    Steps {
        steps: Vec<NoseStepFile>,
    },
}

/// A step of the nose as the file writes it, from the face of the spindle up.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_field_names, reason = "every size of the file of a machine names its unit, as its others do")]
pub(crate) struct NoseStepFile {
    pub(crate) height_mm: f64,
    pub(crate) bottom_mm: f64,
    pub(crate) top_mm: f64,
}

/// The tool change as the file writes it.
#[derive(Deserialize, Serialize)]
pub(crate) enum ToolChangeFile {
    ByHand,
    Changer { pockets: u16 },
}

/// The time of a tool change as the file writes it: `Known(seconds: 8.0)`; not known where the file does not say.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub(crate) enum ChangeTimeFile {
    #[default]
    Unknown,
    Known {
        seconds: f64,
    },
}

/// The travels as the file writes them.
#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) enum TravelsFile {
    Unknown,
    Known { x_mm: f64, y_mm: f64, z_mm: f64 },
}

/// The table as the file writes it.
#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) enum TableFile {
    /// A file may call it `AroundParts` as well, as it is drawn around the parts where the travels are not told either.
    #[serde(alias = "AroundParts")]
    Unknown,
    Plate {
        width_mm: f64,
        depth_mm: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thickness_mm: Option<f64>,
    },
}

/// The spindle as the file writes it.
#[derive(Clone, Deserialize, Serialize)]
pub(crate) enum SpindleFile {
    Unknown,
    Range { min_rpm: f64, max_rpm: f64 },
    Steps { rpm: Vec<f64> },
}

/// Rates as the file writes them.
#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) enum RatesFile {
    Unknown,
    Known { xy_mm_min: f64, z_mm_min: f64 },
}

/// The nose of the spindle a file tells, checked by the law of the steps of a holder; `None` where it is not told.
fn nose_of(file: NoseFile) -> Result<Option<SpindleNose>, MachineProblem> {
    match file {
        NoseFile::Unknown => Ok(None),
        NoseFile::Steps { steps } => {
            let steps = steps
                .into_iter()
                .map(|step| HolderStep {
                    height: Length::mm(step.height_mm),
                    bottom: Length::mm(step.bottom_mm),
                    top: Length::mm(step.top_mm),
                })
                .collect();
            SpindleNose::of(steps).map(Some).map_err(|why| MachineProblem::NoseBad { why })
        }
    }
}

/// The time of a tool change of the file, above zero; `None` where it is not told.
fn change_time_of(file: ChangeTimeFile) -> Result<Option<ChangeSeconds>, MachineProblem> {
    match file {
        ChangeTimeFile::Unknown => Ok(None),
        ChangeTimeFile::Known { seconds } => {
            ChangeSeconds::new(seconds).map(Some).ok_or(MachineProblem::ChangeTimeNotPositive)
        }
    }
}

/// `mm` as a length above zero.
fn positive(mm: f64, problem: MachineProblem) -> Result<Length, MachineProblem> {
    if mm.is_finite() && mm > 0.0 { Ok(Length::mm(mm)) } else { Err(problem) }
}

/// The travels of the file, each above zero.
fn travels_of(file: TravelsFile) -> Result<Travels, MachineProblem> {
    match file {
        TravelsFile::Unknown => Ok(Travels::Unknown),
        TravelsFile::Known { x_mm, y_mm, z_mm } => {
            let travel = |mm| positive(mm, MachineProblem::TravelNotPositive);
            Ok(Travels::Known(TravelBox { x: travel(x_mm)?, y: travel(y_mm)?, z: travel(z_mm)? }))
        }
    }
}

/// The table of the file, each size above zero.
fn table_of(file: TableFile) -> Result<Table, MachineProblem> {
    match file {
        TableFile::Unknown => Ok(Table::Unknown),
        TableFile::Plate { width_mm, depth_mm, thickness_mm } => {
            let size = |mm| positive(mm, MachineProblem::PlateNotPositive);
            Ok(Table::Plate(PlateSize {
                width: size(width_mm)?,
                depth: size(depth_mm)?,
                thickness: thickness_mm.map(size).transpose()?,
            }))
        }
    }
}

/// The speeds of the spindle of the file, each above zero, the slowest not above the fastest, the steps of a dial
/// rising.
fn spindle_of(file: SpindleFile) -> Result<SpindleRange, MachineProblem> {
    match file {
        SpindleFile::Unknown => Ok(SpindleRange::Unknown),
        SpindleFile::Range { min_rpm, max_rpm } => {
            let speed = |rpm| SpindleSpeed::new(rpm).map_err(|_| MachineProblem::SpindleRangeBad);
            let range = RpmRange { min: speed(min_rpm)?, max: speed(max_rpm)? };
            if range.min.rpm() > range.max.rpm() {
                Err(MachineProblem::SpindleRangeBad)
            } else {
                Ok(SpindleRange::Range(range))
            }
        }
        SpindleFile::Steps { rpm } => {
            let rising = rpm.windows(2).all(|pair| pair.first() < pair.last());
            let steps: Result<Vec<SpindleSpeed>, _> = rpm.into_iter().map(SpindleSpeed::new).collect();
            match steps {
                Ok(steps) if rising && !steps.is_empty() => Ok(SpindleRange::Steps(steps)),
                Ok(_) | Err(_) => Err(MachineProblem::SpindleRangeBad),
            }
        }
    }
}

/// The rates of the file, each above zero.
fn rates_of(file: RatesFile) -> Result<AxisRates, MachineProblem> {
    match file {
        RatesFile::Unknown => Ok(AxisRates::Unknown),
        RatesFile::Known { xy_mm_min, z_mm_min } => {
            let feed = |rate| Feed::new(rate).map_err(|_| MachineProblem::RateNotPositive);
            Ok(AxisRates::Known(AxisFeeds { xy: feed(xy_mm_min)?, z: feed(z_mm_min)? }))
        }
    }
}

impl Machine {
    /// THE ONE READER OF A PROFILE: the bytes of a file, checked whole.
    ///
    /// # Errors
    ///
    /// The [`MachineProblem`] that names what does not hold.
    pub fn parse(bytes: &[u8]) -> Result<Machine, MachineProblem> {
        qymcad_math::work::did(qymcad_math::work::WorkKind::KitRead, 1);
        if let Some(format) = ron_format(bytes, MAX_MACHINE_BYTES)?.filter(|format| *format > FORMAT) {
            return Err(MachineProblem::Newer { format });
        }
        let file: MachineFile = ron_file(bytes, MAX_MACHINE_BYTES)?;
        Ok(Machine {
            id: ResourceId::new(&file.id).ok_or(MachineProblem::BadId)?,
            name: file.name,
            controller: ResourceId::new(&file.controller).ok_or(MachineProblem::BadController)?,
            travels: travels_of(file.travels)?,
            table: table_of(file.table)?,
            spindle: spindle_of(file.spindle)?,
            rapid: rates_of(file.rapid)?,
            feed_most: rates_of(file.feed_most)?,
            frame: file.frame,
            change_time: change_time_of(file.tool_change_time)?,
            spindle_nose: nose_of(file.spindle_nose)?,
            source: file.source,
            tool_change: match file.tool_change {
                ToolChangeFile::ByHand => ToolChange::ByHand,
                ToolChangeFile::Changer { pockets } => {
                    ToolChange::Changer { pockets: NonZeroU16::new(pockets).ok_or(MachineProblem::NoPockets)? }
                }
            },
        })
    }

    /// THE FILE `text` OF A PROFILE WRITTEN AGAIN as the copy `to`: its id and its name changed - a name of the
    /// catalogue made a typed one - every other letter of it, the comments too, as it stands.
    ///
    /// # Errors
    ///
    /// The [`MachineProblem`] of the copy, when it does not read, or of a text that holds no id or name.
    pub fn copied(text: &str, to: CopyAs<'_>) -> Result<String, MachineProblem> {
        let puts = [
            Put { field: "id", value: quoted(to.id.as_str()) },
            Put { field: "name", value: format!("Typed({})", quoted(to.name)) },
        ];
        let copy = with_values(text, &puts).map_err(|wrong| MachineProblem::NotRon { line: 1, column: 1, wrong })?;
        Machine::parse(copy.as_bytes()).map(|_| copy)
    }

    /// The stable id a setup names the profile by.
    #[must_use]
    pub fn id(&self) -> &ResourceId {
        &self.id
    }

    /// THE NAME AS SHOWN: its own, a built-in one in the person's language, else its id.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        self.name.shown(&KNOWN_NAMES, || DisplayName::Given(self.id.as_str().to_owned()))
    }

    /// The id of the controller it is driven by.
    #[must_use]
    pub fn controller(&self) -> &ResourceId {
        &self.controller
    }

    /// How far its axes travel.
    #[must_use]
    pub fn travels(&self) -> Travels {
        self.travels
    }

    /// Its table.
    #[must_use]
    pub fn table(&self) -> Table {
        self.table
    }

    /// The speeds of its spindle.
    #[must_use]
    pub fn spindle(&self) -> &SpindleRange {
        &self.spindle
    }

    /// WHAT THE RATES ARE HELD BY ON IT ([`qymcad_toolpath::cutting_rates`]): its spindle, its fastest feeds, how stiff
    /// it is.
    #[must_use]
    pub fn limits(&self) -> MachineLimits {
        let spindle = match &self.spindle {
            SpindleRange::Unknown => SpindleLimits::Unknown,
            SpindleRange::Range(range) => SpindleLimits::Range { min: range.min.rpm(), max: range.max.rpm() },
            SpindleRange::Steps(steps) => SpindleLimits::Steps { rpm: steps.iter().map(|step| step.rpm()).collect() },
        };
        let feeds = match self.feed_most {
            AxisRates::Unknown => None,
            AxisRates::Known(feeds) => Some(feeds),
        };
        MachineLimits {
            spindle,
            feed_xy: feeds.map(|feeds| feeds.xy.mm_per_min()),
            feed_z: feeds.map(|feeds| feeds.z.mm_per_min()),
            frame: self.frame,
        }
    }

    /// Where its numbers come from: the page of its maker; empty where the file names none.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Its rapids.
    #[must_use]
    pub fn rapid(&self) -> AxisRates {
        self.rapid
    }

    /// Its fastest feeds.
    #[must_use]
    pub fn feed_most(&self) -> AxisRates {
        self.feed_most
    }

    /// How a tool is changed on it.
    #[must_use]
    pub fn tool_change(&self) -> ToolChange {
        self.tool_change
    }

    /// How long a change of the cutter takes on it; `None` where the profile does not say.
    #[must_use]
    pub fn change_time(&self) -> Option<ChangeSeconds> {
        self.change_time
    }

    /// The nose of its spindle over the holder, where the maker tells it.
    #[must_use]
    pub fn spindle_nose(&self) -> Option<&SpindleNose> {
        self.spindle_nose.as_ref()
    }
}

impl Resource for Machine {
    const KIND: ResourceKind = ResourceKind::Machine;
    const LIMITS: Limits = Limits { max_bytes: MAX_MACHINE_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<Machine, Refusal> {
        match bytes {
            ResourceBytes::File(data) => Machine::parse(&data).map_err(|problem| Refusal::new(problem.phrase())),
            ResourceBytes::Folder(_) => Err(Refusal::new(MachineProblem::NotAFile.phrase())),
        }
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}
