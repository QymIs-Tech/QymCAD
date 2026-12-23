//! ONE FIELD OF THE FILE OF A MACHINE WRITTEN AGAIN IN ITS TEXT, as a card of fields changes it: the value of the field
//! put in the place of the one the text holds, every other letter - the comments too - as it stands, and the text
//! read again by the one reader ([`Machine::parse`]), so a card never writes a file that does not read. The one job
//! owned here: the values a card puts, as the file writes them.

use qymcad_toolpath::{MachineFrame, RecordName, SpindleNose};

use qymcad_home::{Put, RonWrong, quoted, ron_line, with_field_added, with_values};
use serde::Serialize;

use crate::machine::{
    AxisRates, ChangeTimeFile, Machine, MachineProblem, NoseFile, NoseStepFile, RatesFile, SpindleFile, SpindleRange,
    Table, TableFile, ToolChange, ToolChangeFile, Travels, TravelsFile,
};

/// The travels of the three axes, mm, each above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TravelsPut {
    /// Along X.
    pub x_mm: f64,
    /// Along Y.
    pub y_mm: f64,
    /// Along Z.
    pub z_mm: f64,
}

/// The size of a plate of the table, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatePut {
    /// Along X.
    pub width_mm: f64,
    /// Along Y.
    pub depth_mm: f64,
    /// Down from its top; `None` where it is not told.
    pub thickness_mm: Option<f64>,
}

/// The slowest and the fastest speed of the spindle, turns a minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RpmPut {
    /// The slowest.
    pub min_rpm: f64,
    /// The fastest.
    pub max_rpm: f64,
}

/// The rates of the axes, mm a minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RatesPut {
    /// Along X and Y.
    pub xy_mm_min: f64,
    /// Along Z.
    pub z_mm_min: f64,
}

/// The nose of the spindle as one cylinder over the holder, mm: the body of a router's spindle round its collet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NosePut {
    /// How wide.
    pub diameter_mm: f64,
    /// How tall, from the face the holder stands out of up.
    pub height_mm: f64,
}

/// The nose of the spindle as a card shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoseShown {
    /// Not told.
    Unknown,
    /// One cylinder, its sizes in fields.
    Cylinder(NosePut),
    /// Steps or cones, changed in the text of the file: how many.
    Steps {
        /// How many steps.
        count: usize,
    },
}

impl NoseShown {
    /// THE NOSE `nose` AS A CARD SHOWS IT: one step as wide at its top as at its bottom in fields, any other in the
    /// text alone.
    #[must_use]
    pub fn of(nose: Option<&SpindleNose>) -> NoseShown {
        let Some(nose) = nose else { return NoseShown::Unknown };
        match nose.steps() {
            [step] if (step.top.mm - step.bottom.mm).abs() <= qymcad_math::tol::WELD.mm => {
                NoseShown::Cylinder(NosePut { diameter_mm: step.bottom.mm, height_mm: step.height.mm })
            }
            steps => NoseShown::Steps { count: steps.len() },
        }
    }
}

impl TravelsPut {
    /// The travels `travels` as a card shows them; `None` while not known.
    #[must_use]
    pub fn of(travels: Travels) -> Option<TravelsPut> {
        match travels {
            Travels::Unknown => None,
            Travels::Known(at) => Some(TravelsPut { x_mm: at.x().mm, y_mm: at.y().mm, z_mm: at.z().mm }),
        }
    }
}

impl PlatePut {
    /// The table `table` as a card shows it; `None` while its size is not told.
    #[must_use]
    pub fn of(table: Table) -> Option<PlatePut> {
        match table {
            Table::Unknown => None,
            Table::Plate(plate) => Some(PlatePut {
                width_mm: plate.width().mm,
                depth_mm: plate.depth().mm,
                thickness_mm: plate.thickness().map(|thick| thick.mm),
            }),
        }
    }
}

impl RpmPut {
    /// The range `spindle` turns in as a card shows it; `None` while not known, and for the steps of a dial, which a
    /// card does not put.
    #[must_use]
    pub fn of(spindle: &SpindleRange) -> Option<RpmPut> {
        match spindle {
            SpindleRange::Range(range) => Some(RpmPut { min_rpm: range.min().rpm(), max_rpm: range.max().rpm() }),
            SpindleRange::Unknown | SpindleRange::Steps(_) => None,
        }
    }
}

impl RatesPut {
    /// The rates `rates` as a card shows them; `None` while not known.
    #[must_use]
    pub fn of(rates: AxisRates) -> Option<RatesPut> {
        match rates {
            AxisRates::Unknown => None,
            AxisRates::Known(feeds) => {
                Some(RatesPut { xy_mm_min: feeds.xy.mm_per_min(), z_mm_min: feeds.z.mm_per_min() })
            }
        }
    }
}

/// ONE FIELD OF A MACHINE AS A CARD PUTS IT; `None` of a field that may be not known puts it not known.
#[derive(Clone, Debug, PartialEq)]
pub enum MachinePut {
    /// The name it is listed by.
    Name(String),
    /// How far the axes travel.
    Travels(Option<TravelsPut>),
    /// The table.
    Table(Option<PlatePut>),
    /// The speeds of the spindle, from the slowest to the fastest.
    Spindle(Option<RpmPut>),
    /// The rapids.
    Rapid(Option<RatesPut>),
    /// The fastest feed.
    FeedMost(Option<RatesPut>),
    /// What frame it is built on.
    Frame(MachineFrame),
    /// How a tool is changed.
    ToolChange(ToolChange),
    /// How long a change of the cutter takes, seconds.
    ChangeTime(Option<f64>),
    /// Where its numbers come from.
    Source(String),
    /// The nose of the spindle, one cylinder.
    Nose(Option<NosePut>),
}

impl MachinePut {
    /// The name of its field in the file.
    fn field(&self) -> &'static str {
        match self {
            MachinePut::Name(_) => "name",
            MachinePut::Travels(_) => "travels",
            MachinePut::Table(_) => "table",
            MachinePut::Spindle(_) => "spindle",
            MachinePut::Rapid(_) => "rapid",
            MachinePut::FeedMost(_) => "feed_most",
            MachinePut::Frame(_) => "frame",
            MachinePut::ToolChange(_) => "tool_change",
            MachinePut::ChangeTime(_) => "tool_change_time",
            MachinePut::Source(_) => "source",
            MachinePut::Nose(_) => "spindle_nose",
        }
    }

    /// Its value as the file writes it: the types the reader reads the file by, written by RON on one line.
    fn value(&self) -> String {
        match self {
            MachinePut::Name(name) => one_line(&RecordName::Typed(name.clone())),
            MachinePut::Travels(travels) => one_line(&travels.map_or(TravelsFile::Unknown, |at| TravelsFile::Known {
                x_mm: at.x_mm,
                y_mm: at.y_mm,
                z_mm: at.z_mm,
            })),
            MachinePut::Table(plate) => one_line(&plate.map_or(TableFile::Unknown, |plate| TableFile::Plate {
                width_mm: plate.width_mm,
                depth_mm: plate.depth_mm,
                thickness_mm: plate.thickness_mm,
            })),
            MachinePut::Spindle(range) => one_line(&range.map_or(SpindleFile::Unknown, |range| SpindleFile::Range {
                min_rpm: range.min_rpm,
                max_rpm: range.max_rpm,
            })),
            MachinePut::Rapid(rates) | MachinePut::FeedMost(rates) => {
                one_line(&rates.map_or(RatesFile::Unknown, |rates| RatesFile::Known {
                    xy_mm_min: rates.xy_mm_min,
                    z_mm_min: rates.z_mm_min,
                }))
            }
            MachinePut::Frame(frame) => one_line(frame),
            MachinePut::ToolChange(change) => one_line(&match change {
                ToolChange::ByHand => ToolChangeFile::ByHand,
                ToolChange::Changer { pockets } => ToolChangeFile::Changer { pockets: pockets.get() },
            }),
            MachinePut::ChangeTime(seconds) => {
                one_line(&seconds.map_or(ChangeTimeFile::Unknown, |seconds| ChangeTimeFile::Known { seconds }))
            }
            MachinePut::Source(source) => quoted(source),
            MachinePut::Nose(nose) => one_line(&nose.map_or(NoseFile::Unknown, |nose| NoseFile::Steps {
                steps: vec![NoseStepFile {
                    height_mm: nose.height_mm,
                    bottom_mm: nose.diameter_mm,
                    top_mm: nose.diameter_mm,
                }],
            })),
        }
    }
}

/// `value` as RON writes it on one line ([`ron_line`]). RON fails to write only a value its types cannot hold, which
/// these have none of; the empty text given then does not read, and the reader that checks every text written refuses
/// it.
pub(crate) fn one_line<T: Serialize>(value: &T) -> String {
    ron_line(value).unwrap_or_default()
}

impl Machine {
    /// THE FILE `text` OF A MACHINE WITH THE FIELD `put` WRITTEN AGAIN: its value in the place of the one the text
    /// holds - a field the text leaves out, as a file of an older day may, added before the closing bracket - every
    /// other letter as it stands.
    ///
    /// # Errors
    ///
    /// The [`MachineProblem`] of the text written, when it does not read: a value the profile refuses.
    pub fn rewritten(text: &str, put: &MachinePut) -> Result<String, MachineProblem> {
        let put = Put { field: put.field(), value: put.value() };
        let written = match with_values(text, std::slice::from_ref(&put)) {
            Ok(written) => written,
            Err(RonWrong::Missing { .. }) => with_field_added(text, &put),
            Err(wrong @ (RonWrong::Unknown { .. } | RonWrong::Twice { .. } | RonWrong::Spelling)) => {
                return Err(MachineProblem::NotRon { line: 1, column: 1, wrong });
            }
        };
        Machine::parse(written.as_bytes()).map(|_| written)
    }
}
