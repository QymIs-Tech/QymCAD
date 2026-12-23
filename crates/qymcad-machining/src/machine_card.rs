//! THE CARD OF A MACHINE: the travels of its axes, its table, the speeds of its spindle, its rapids and fastest feeds,
//! its frame, how a tool is changed and where its numbers come from, as fields over the text of its file. The one job
//! owned here: the fields of a machine read off its profile, and a field changed turned into the field of the file it
//! puts ([`MachinePut`]); the text is written again by the one writer of the file ([`Machine::rewritten`]).
//!
//! A group of numbers known together - three travels, a width and a depth, the slowest and the fastest speed, two
//! rates - is not known while any of it is not: a field of it left empty makes the group not known, and a number
//! typed into a group not known gives that number to every field of it, the others to be typed after.

use std::num::NonZeroU16;

use qymcad_phrase::{Arg, Measure, Phrase, Precision, key};
use qymcad_post::{
    Machine, MachinePut, NosePut, NoseShown, PlatePut, RatesPut, RpmPut, SpindleRange, ToolChange, TravelsPut,
};
use qymcad_tool::{NameEmpty, NumberEmpty};
use qymcad_toolpath::{ChangeSeconds, MachineFrame};
use qymcad_value::{CountRange, Quantity, ValueSpec, count_of};

use crate::card_fields::{CardPart, Choosable, Given, Holds, NAME, Numeric, Offered, Worded, field};
use crate::tool_parts::{bounded_spec, count_spec};

/// The longest travel or side of a table a field takes, mm: a gantry router of the largest sheets.
const MOST_TRAVEL: f64 = 20_000.0;

/// The thickest table a field takes, mm.
const MOST_THICKNESS: f64 = 1_000.0;

/// The fastest spindle a field takes, turns a minute.
const MOST_RPM: f64 = 100_000.0;

/// The widest or tallest nose of a spindle a field takes, mm: the head of a large mill.
const MOST_NOSE: f64 = 1_000.0;

/// The fastest rate of an axis a field takes, mm a minute.
const MOST_RATE: f64 = 200_000.0;

/// The longest change of the cutter a field takes, seconds: an hour, a change by hand with every tool measured anew.
const MOST_CHANGE: f64 = 3_600.0;

/// The most pockets of a changer a field takes.
const MOST_POCKETS: u32 = 999;

// The codes of the fields of the card: the one spelling the parts and what a field given puts both read.
/// The code of a field of the card.
const TRAVEL_X: &str = "travel-x";
/// The code of a field of the card.
const TRAVEL_Y: &str = "travel-y";
/// The code of a field of the card.
const TRAVEL_Z: &str = "travel-z";
/// The code of a field of the card.
const TABLE_WIDTH: &str = "table-width";
/// The code of a field of the card.
const TABLE_DEPTH: &str = "table-depth";
/// The code of a field of the card.
const TABLE_THICK: &str = "table-thick";
/// The code of a field of the card.
const RPM_MIN: &str = "rpm-min";
/// The code of a field of the card.
const RPM_MAX: &str = "rpm-max";
/// The code of a field of the card.
const NOSE_DIAMETER: &str = "nose-diameter";
/// The code of a field of the card.
const NOSE_HEIGHT: &str = "nose-height";
/// The code of a field of the card.
const RAPID_XY: &str = "rapid-xy";
/// The code of a field of the card.
const RAPID_Z: &str = "rapid-z";
/// The code of a field of the card.
const FEED_XY: &str = "feed-xy";
/// The code of a field of the card.
const FEED_Z: &str = "feed-z";
/// The code of a field of the card.
const FRAME: &str = "frame";
/// The code of a field of the card.
const CHANGE: &str = "change";
/// The code of a field of the card.
const POCKETS: &str = "pockets";
/// The code of a field of the card.
const CHANGE_TIME: &str = "change-time";
/// The code of a field of the card.
const SOURCE: &str = "source";

/// The frames of a machine.
const FRAMES: [Offered<MachineFrame>; 2] = [
    Offered::new(MachineFrame::Desktop, Choosable { code: "desktop", word: key!("cam-machine-frame-desktop") }),
    Offered::new(MachineFrame::Rigid, Choosable { code: "rigid", word: key!("cam-machine-frame-rigid") }),
];

/// How a tool is changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    ByHand,
    Changer,
}

/// The ways a tool is changed.
const CHANGES: [Offered<Change>; 2] = [
    Offered::new(Change::ByHand, Choosable { code: "by-hand", word: key!("cam-machine-change-by-hand") }),
    Offered::new(Change::Changer, Choosable { code: "changer", word: key!("cam-machine-change-changer") }),
];

/// A number of a group known together: its field left empty makes the group not known.
fn group_number(value: Option<f64>, spec: ValueSpec) -> Holds {
    Holds::Number(Numeric { value, spec, empty: NumberEmpty::Unknown })
}

/// THE PARTS OF THE CARD OF `machine`, top to bottom, under its name.
pub(crate) fn machine_parts(machine: &Machine) -> Vec<CardPart> {
    let travel = bounded_spec(Quantity::Length, MOST_TRAVEL);
    let travels = TravelsPut::of(machine.travels());
    let plate = PlatePut::of(machine.table());
    let rpm = bounded_spec(Quantity::Turns, MOST_RPM);
    let rate = bounded_spec(Quantity::Feed, MOST_RATE);
    let rapid = RatesPut::of(machine.rapid());
    let feed = RatesPut::of(machine.feed_most());
    let mut parts = vec![
        CardPart::Title(Phrase::new(key!("cam-machine-card-travels"))),
        field(TRAVEL_X, key!("cam-machine-field-x"), group_number(travels.map(|at| at.x_mm), travel)),
        field(TRAVEL_Y, key!("cam-machine-field-y"), group_number(travels.map(|at| at.y_mm), travel)),
        field(TRAVEL_Z, key!("cam-machine-field-z"), group_number(travels.map(|at| at.z_mm), travel)),
        CardPart::Title(Phrase::new(key!("cam-machine-card-table"))),
        field(TABLE_WIDTH, key!("cam-machine-field-width"), group_number(plate.map(|at| at.width_mm), travel)),
        field(TABLE_DEPTH, key!("cam-machine-field-depth"), group_number(plate.map(|at| at.depth_mm), travel)),
    ];
    if let Some(plate) = plate {
        let thick = bounded_spec(Quantity::Length, MOST_THICKNESS);
        parts.push(field(TABLE_THICK, key!("cam-machine-field-thickness"), group_number(plate.thickness_mm, thick)));
    }
    parts.push(CardPart::Title(Phrase::new(key!("cam-machine-card-spindle"))));
    match machine.spindle() {
        SpindleRange::Steps(steps) => {
            let rpm: Vec<Arg> = steps
                .iter()
                .map(|step| Arg::Number(Measure { value: step.rpm(), precision: Precision::Whole }))
                .collect();
            parts.push(CardPart::Title(Phrase::new(key!("cam-machine-card-steps")).with("rpm", Arg::List(rpm))));
        }
        spindle @ (SpindleRange::Unknown | SpindleRange::Range(_)) => {
            let range = RpmPut::of(spindle);
            parts.extend([
                field(RPM_MIN, key!("cam-machine-field-slowest"), group_number(range.map(|at| at.min_rpm), rpm)),
                field(RPM_MAX, key!("cam-machine-field-fastest"), group_number(range.map(|at| at.max_rpm), rpm)),
            ]);
        }
    }
    parts.extend(nose_parts(machine));
    parts.extend([
        CardPart::Title(Phrase::new(key!("cam-machine-card-rates"))),
        field(RAPID_XY, key!("cam-machine-field-rapid-xy"), group_number(rapid.map(|at| at.xy_mm_min), rate)),
        field(RAPID_Z, key!("cam-machine-field-rapid-z"), group_number(rapid.map(|at| at.z_mm_min), rate)),
        field(FEED_XY, key!("cam-machine-field-feed-xy"), group_number(feed.map(|at| at.xy_mm_min), rate)),
        field(FEED_Z, key!("cam-machine-field-feed-z"), group_number(feed.map(|at| at.z_mm_min), rate)),
        CardPart::Title(Phrase::new(key!("cam-machine-card-build"))),
        field(FRAME, key!("cam-machine-field-frame"), Offered::field(&FRAMES, machine.limits().frame)),
    ]);
    let change = match machine.tool_change() {
        ToolChange::ByHand => Change::ByHand,
        ToolChange::Changer { .. } => Change::Changer,
    };
    parts.push(field(CHANGE, key!("cam-machine-field-change"), Offered::field(&CHANGES, change)));
    parts.extend(change_parts(machine));
    let source = Worded { text: machine.source().to_owned(), empty: NameEmpty::Given };
    parts.push(field(SOURCE, key!("cam-machine-field-source"), Holds::Text(source)));
    parts
}

/// THE NUMBERS OF THE TOOL CHANGE of `machine`: the pockets of a changer, and how long a change takes - what the time
/// of a setup sheet counts each change by, not known while its field is empty.
fn change_parts(machine: &Machine) -> Vec<CardPart> {
    let mut parts = Vec::new();
    if let ToolChange::Changer { pockets } = machine.tool_change() {
        let count = Numeric::known(f64::from(pockets.get()), count_spec(MOST_POCKETS));
        parts.push(field(POCKETS, key!("cam-machine-field-pockets"), Holds::Number(count)));
    }
    let seconds = machine.change_time().map(ChangeSeconds::get);
    let spec = bounded_spec(Quantity::Time, MOST_CHANGE);
    parts.push(field(CHANGE_TIME, key!("cam-machine-field-change-time"), group_number(seconds, spec)));
    parts
}

/// THE PARTS OF THE NOSE OF THE SPINDLE of `machine`: the body over the holder a simulation draws the tool up into -
/// one cylinder in two fields known together, steps told in the text alone said so.
fn nose_parts(machine: &Machine) -> Vec<CardPart> {
    let title = CardPart::Title(Phrase::new(key!("cam-machine-card-nose")));
    let size = bounded_spec(Quantity::Length, MOST_NOSE);
    let cylinder = match NoseShown::of(machine.spindle_nose()) {
        NoseShown::Unknown => None,
        NoseShown::Cylinder(nose) => Some(nose),
        NoseShown::Steps { count } => {
            let said = Phrase::new(key!("cam-machine-card-nose-steps")).with("count", Arg::count(count));
            return vec![title, CardPart::Title(said)];
        }
    };
    vec![
        title,
        field(
            NOSE_DIAMETER,
            key!("cam-machine-field-nose-diameter"),
            group_number(cylinder.map(|at| at.diameter_mm), size),
        ),
        field(NOSE_HEIGHT, key!("cam-machine-field-nose-height"), group_number(cylinder.map(|at| at.height_mm), size)),
    ]
}

/// A group of numbers known together as a card changes it.
#[derive(Clone, Copy)]
struct Group<T> {
    /// The group as the machine holds it; `None` while not known.
    now: Option<T>,
    /// The group of one number in every member, for a group not known.
    whole: fn(f64) -> T,
    /// The field of the file the group puts.
    put: fn(Option<T>) -> MachinePut,
}

/// THE FIELD OF THE FILE `group` PUTS with `given` in the member `member` sets: not known for a field left empty; of
/// a group not known, every member the number typed.
fn in_group<T: Copy>(group: Group<T>, given: &Given, member: fn(&mut T, f64)) -> Option<MachinePut> {
    match given {
        Given::Unknown => Some((group.put)(None)),
        Given::Number(value) => {
            let mut now = group.now.unwrap_or_else(|| (group.whole)(*value));
            member(&mut now, *value);
            Some((group.put)(Some(now)))
        }
        Given::Text(_) | Given::Choice(_) | Given::Pressed => None,
    }
}

/// THE FIELD OF THE FILE `given` IN THE FIELD `field` OF THE CARD OF `machine` PUTS; `None` for a field the card has
/// not, or a thing given that is none.
pub(crate) fn machine_put(machine: &Machine, field: &str, given: &Given) -> Option<MachinePut> {
    let travels = Group {
        now: TravelsPut::of(machine.travels()),
        whole: |mm| TravelsPut { x_mm: mm, y_mm: mm, z_mm: mm },
        put: MachinePut::Travels,
    };
    let table = Group {
        now: PlatePut::of(machine.table()),
        whole: |mm| PlatePut { width_mm: mm, depth_mm: mm, thickness_mm: None },
        put: MachinePut::Table,
    };
    let spindle = Group {
        now: RpmPut::of(machine.spindle()),
        whole: |rpm| RpmPut { min_rpm: rpm, max_rpm: rpm },
        put: MachinePut::Spindle,
    };
    let whole = |rate| RatesPut { xy_mm_min: rate, z_mm_min: rate };
    let rapid = Group { now: RatesPut::of(machine.rapid()), whole, put: MachinePut::Rapid };
    let feed = Group { now: RatesPut::of(machine.feed_most()), whole, put: MachinePut::FeedMost };
    let nose = Group {
        now: match NoseShown::of(machine.spindle_nose()) {
            NoseShown::Cylinder(nose) => Some(nose),
            NoseShown::Unknown | NoseShown::Steps { .. } => None,
        },
        whole: |mm| NosePut { diameter_mm: mm, height_mm: mm },
        put: MachinePut::Nose,
    };
    match field {
        NAME => Some(MachinePut::Name(given.text()?.to_owned())),
        // a nose of steps is changed in the text alone: a field never writes a cylinder over it
        NOSE_DIAMETER | NOSE_HEIGHT if matches!(NoseShown::of(machine.spindle_nose()), NoseShown::Steps { .. }) => None,
        NOSE_DIAMETER => in_group(nose, given, |at, mm| at.diameter_mm = mm),
        NOSE_HEIGHT => in_group(nose, given, |at, mm| at.height_mm = mm),
        TRAVEL_X => in_group(travels, given, |at, mm| at.x_mm = mm),
        TRAVEL_Y => in_group(travels, given, |at, mm| at.y_mm = mm),
        TRAVEL_Z => in_group(travels, given, |at, mm| at.z_mm = mm),
        TABLE_WIDTH => in_group(table, given, |at, mm| at.width_mm = mm),
        TABLE_DEPTH => in_group(table, given, |at, mm| at.depth_mm = mm),
        TABLE_THICK => {
            let plate = PlatePut::of(machine.table())?;
            let thickness_mm = match given {
                Given::Unknown => None,
                Given::Number(mm) => Some(*mm),
                Given::Text(_) | Given::Choice(_) | Given::Pressed => return None,
            };
            Some(MachinePut::Table(Some(PlatePut { thickness_mm, ..plate })))
        }
        RPM_MIN => in_group(spindle, given, |at, rpm| at.min_rpm = rpm),
        RPM_MAX => in_group(spindle, given, |at, rpm| at.max_rpm = rpm),
        RAPID_XY => in_group(rapid, given, |at, rate| at.xy_mm_min = rate),
        RAPID_Z => in_group(rapid, given, |at, rate| at.z_mm_min = rate),
        FEED_XY => in_group(feed, given, |at, rate| at.xy_mm_min = rate),
        FEED_Z => in_group(feed, given, |at, rate| at.z_mm_min = rate),
        FRAME => Some(MachinePut::Frame(Offered::given(&FRAMES, given)?)),
        CHANGE => Some(MachinePut::ToolChange(match Offered::given(&CHANGES, given)? {
            Change::ByHand => ToolChange::ByHand,
            // a changer chosen holds the pockets it held, else one: the person types how many
            Change::Changer => match machine.tool_change() {
                held @ ToolChange::Changer { .. } => held,
                ToolChange::ByHand => ToolChange::Changer { pockets: NonZeroU16::MIN },
            },
        })),
        POCKETS => {
            let pockets = count_of(given.number()?, CountRange { min: 1, max: MOST_POCKETS })?;
            let pockets = NonZeroU16::new(u16::try_from(pockets).ok()?)?;
            Some(MachinePut::ToolChange(ToolChange::Changer { pockets }))
        }
        CHANGE_TIME => {
            let now = machine.change_time().map(ChangeSeconds::get);
            in_group(Group { now, whole: |seconds| seconds, put: MachinePut::ChangeTime }, given, |at, to| *at = to)
        }
        SOURCE => Some(MachinePut::Source(given.text()?.to_owned())),
        _ => None,
    }
}
