//! THE FEEDS AND SPEEDS OF A CUTTER IN A MATERIAL ON A MACHINE: a material's cutting data by class of cutter, the
//! limits of a machine and the engagement of a cut turned into turns per minute, a feed and a plunge. The one job owned
//! here: the one door of the rates ([`cutting_rates`]), read by the bar of an operation, the panel of the tools and
//! the checks alike, so no reader works a rate out by itself.
//!
//! The spindle is asked by the material as a cutting speed at the edge (`n = 1000 vc / (pi D)`, metals), as a share of
//! the machine's highest speed (a router in wood and plastics) or as turns typed; the feed is the chip per tooth of
//! the material at the diameter, by how stiff the machine is, times the turns and the flutes (`vf = n z fz`), raised by
//! the thinning of the chip of a narrow cut and lowered past a deep one; the machine holds both.

use qymcad_math::Length;
use serde::{Deserialize, Serialize};

use crate::{CutterClass, Feed, HoleCutter, InputRefusal, SpindleSpeed, Tap, ToolRecord};

/// What a cutter is made of: the numbers of a material differ for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CutterMaterial {
    /// High-speed steel.
    Hss,
    /// Solid carbide.
    Carbide,
}

/// How a material asks the spindle to turn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SpindleIntent {
    /// A cutting speed at the edge, m/min: the turns follow the diameter.
    Surface {
        /// The speed at the edge, metres per minute.
        metres_per_minute: f64,
    },
    /// A share of the machine's highest speed, above 0 and at most 1.
    ShareOfMax {
        /// The share.
        share: f64,
    },
    /// Turns per minute as typed.
    Fixed {
        /// The turns per minute.
        rpm: f64,
    },
}

/// The chip of a material at one diameter: a row of its table, read straight between rows. The chip is per tooth; of a
/// drill it is per turn, as the tables of drills give it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChipLoadPoint {
    /// The diameter of the cutter, mm.
    pub diameter: f64,
    /// The thinnest chip that cuts and does not rub, mm.
    pub low: f64,
    /// The chip its maker gives for a stiff machine, mm.
    pub high: f64,
}

/// A material's cutting data for one class of cutter made of one material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialCutting {
    /// The class of cutter.
    pub class: CutterClass,
    /// What the cutter is made of.
    pub cutter: CutterMaterial,
    /// How the spindle is asked.
    pub spindle: SpindleIntent,
    /// The chip per tooth by diameter, rows by rising diameter.
    pub chip_load: Vec<ChipLoadPoint>,
    /// The plunge as a share of the feed along.
    pub plunge_share: f64,
    /// Where the numbers come from: a table of a maker, or the rule they are worked out by.
    pub source: String,
}

/// How far a machine lets its spindle turn. An undescribed machine is a variant of its own, never a number: a limit of
/// zero or of an empty field read as a large one would turn a share of it into a speed no spindle has.
#[derive(Clone, Debug, PartialEq)]
pub enum SpindleLimits {
    /// No machine described: any speed asked stands, a share of the highest is refused.
    Unknown,
    /// Any speed between, turns per minute.
    Range {
        /// The lowest.
        min: f64,
        /// The highest.
        max: f64,
    },
    /// A dial of steps, turns per minute: the highest step not above the speed asked is taken.
    Steps {
        /// The steps.
        rpm: Vec<f64>,
    },
}

/// HOW STIFF A MACHINE IS: the chip of a table of a maker is that of an industrial machine, and a desktop router bends
/// and chatters under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MachineFrame {
    /// A desktop router: belts or light screws, a trimmer for a spindle. A machine not described is taken for one.
    #[default]
    Desktop,
    /// An industrial router or a mill.
    Rigid,
}

/// The limits of a machine the rates are held by.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineLimits {
    /// The spindle.
    pub spindle: SpindleLimits,
    /// The highest feed along X and Y, mm/min; `None`: not described.
    pub feed_xy: Option<f64>,
    /// The highest feed along Z, mm/min; `None`: not described.
    pub feed_z: Option<f64>,
    /// How stiff it is.
    pub frame: MachineFrame,
}

impl MachineLimits {
    /// A machine not described: nothing held, the chip of a desktop router.
    pub const UNKNOWN: MachineLimits =
        MachineLimits { spindle: SpindleLimits::Unknown, feed_xy: None, feed_z: None, frame: MachineFrame::Desktop };
}

/// How deep and how wide a cut engages the cutter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engagement {
    /// The depth of a pass.
    pub step_down: Length,
    /// The width of a pass; the diameter for a full slot.
    pub step_over: Length,
}

/// What the door of the rates is asked.
#[derive(Clone, Copy, Debug)]
pub struct CuttingAsk<'a> {
    /// The cutter.
    pub cutter: &'a ToolRecord,
    /// The cutting data of the material of the stock, by class of cutter.
    pub material: &'a [MaterialCutting],
    /// How the cut engages it.
    pub engagement: Engagement,
    /// The machine.
    pub limits: &'a MachineLimits,
}

/// A remark on the rates: what was held, and a chip that rubs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CuttingRemark {
    /// The rates are the cutter's own preset, not the material's table.
    FromPreset,
    /// The spindle was held by the machine.
    SpindleHeld {
        /// The turns asked.
        asked: f64,
        /// The turns held.
        held: f64,
    },
    /// The slowest the spindle turns is faster than the material takes: the cutter burns, whatever the feed.
    SpindleTooFast {
        /// The turns asked.
        asked: f64,
        /// The slowest of the machine.
        held: f64,
    },
    /// The speeds of the machine are not known: the turns were held by those of a common router.
    SpindleAssumed {
        /// The turns asked.
        asked: f64,
        /// The turns given.
        held: f64,
    },
    /// The feed was held by the machine.
    FeedHeld {
        /// The feed asked, mm/min.
        asked: f64,
        /// The feed held, mm/min.
        held: f64,
    },
    /// The chip left is thinner than the material's thinnest: the cutter rubs and heats.
    ChipTooThin {
        /// The chip per tooth the rates give, mm.
        chip: f64,
        /// The material's thinnest, mm.
        low: f64,
    },
}

/// The rates of one cutter in one material on one machine.
#[derive(Clone, Debug, PartialEq)]
pub struct CuttingPlan {
    /// Turns per minute.
    pub spindle: f64,
    /// The feed along, mm/min.
    pub feed: f64,
    /// The feed down, mm/min.
    pub plunge: f64,
    /// The chip per tooth the rates give, mm; of a drill per turn.
    pub chip_load: f64,
    /// What was held and why.
    pub remarks: Vec<CuttingRemark>,
}

/// Why no rates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CuttingRefusal {
    /// The sizes of the cutter are no cutter.
    Cutter(InputRefusal),
    /// The data of the material for the cutter do not read.
    Material(MaterialProblem),
    /// The material holds no data for the class of the cutter made of what it is.
    NoCuttingData {
        /// The class of the cutter.
        class: CutterClass,
    },
    /// A share of the highest speed asked of a machine whose highest speed is not described.
    NoSpindleMax,
    /// The engagement is not above zero, or the rates come out not above zero.
    NotPositive,
    /// A tap goes down one pitch a turn: at the slowest turns of the spindle that feed is past the fastest the machine
    /// feeds down, so the thread would be torn.
    TapPastFeed {
        /// The pitch of the tap.
        pitch: Length,
        /// The fastest feed down of the machine, mm/min.
        most: f64,
    },
}

/// The most the thinning of a narrow cut raises the chip per tooth, x: `1 / (2 sqrt(s (1 - s)))` at a share `s` of
/// the diameter is 3.0 at s = 0.029 (0.17 mm of a 6 mm cutter); a narrower cut would ask a feed past what a router
/// holds for a chip the edge no longer forms.
const MAX_THINNING: f64 = 3.0;

/// The chip per tooth kept past one diameter deep, x: the chip load charts of the makers of router bits give a chip
/// load at a depth up to the diameter and ask 25 % less past it, as the longer edge in the cut bends the bit.
const DEEP_SHARE: f64 = 0.75;

/// The chip per tooth kept past two diameters deep, x: the same charts ask half past two diameters.
const DEEPER_SHARE: f64 = 0.5;

/// Where between the thinnest chip that cuts and that of the maker a desktop router is asked, x: a quarter of the way.
/// For 6.35 mm in wood, 0.025 and 0.127 mm, it gives 0.05 mm - 1800 mm/min at 18 000 turns of two flutes, where the
/// maker of one such router gives 1524 of three for hard wood and the chart of the cutter 4570.
const DESKTOP_SHARE: f64 = 0.25;

/// The most turns offered where the machine does not say its own, turns per minute: the top of the spindles most
/// routers carry. A millimetre cutter in aluminium asks 97 000, which none of them makes.
const ASSUMED_MOST: f64 = 24_000.0;

/// The share of the diameter from which a cut is as wide as the chip is thick: an edge leaving the cut at a width of
/// half the diameter or more crosses the feed square to it, so the thickest chip is the feed per tooth itself.
const FULL_CHIP_SHARE: f64 = 0.5;

/// THE FEEDS AND SPEEDS OF A CUTTER IN A MATERIAL ON A MACHINE: the material's data for the class of the cutter made of
/// what it is, its spindle asked and held by the machine, the chip per tooth at the diameter - the maker's on a stiff
/// machine, nearer the thinnest on a desktop one, thickened for a narrow cut, thinned for a deep one - times the turns
/// and the flutes (a drill feeds by the turn, at any depth), the feed held
/// by the machine, the plunge its share of the feed held by the machine's Z. A chip the edge leaves thinner than the
/// material's thinnest at that depth - a feed held - is said to rub. A tap goes down one pitch a turn ([`Tap::feed`]),
/// its turns lowered to the fastest feed down of the machine.
///
/// # Errors
///
/// [`CuttingRefusal`]: the cutter refused by its sizes, no data for its class, a share of no highest speed, a number
/// not above zero or out of order; [`CuttingRefusal::TapPastFeed`] for a tap the machine cannot feed slowly enough.
pub fn cutting_rates(ask: CuttingAsk<'_>) -> Result<CuttingPlan, CuttingRefusal> {
    let data = data_of(&ask)?;
    if let Ok(HoleCutter::Tap(tap)) = ask.cutter.shape.hole_cutter() {
        return tapped(&ask, data, tap);
    }
    let shape = &ask.cutter.shape;
    let diameter = shape.rated_diameter().mm;
    let Teeth { flutes, thinned, depth, most } = teeth(&ask, data.class);
    let chip = chip_at(&data.chip_load, diameter)?;
    let asked_chip = match ask.limits.frame {
        MachineFrame::Desktop => chip.low + DESKTOP_SHARE * (chip.high - chip.low),
        MachineFrame::Rigid => chip.high,
    };
    let mut remarks = Vec::new();
    let spindle = spindle_of(data.spindle, diameter, &ask.limits.spindle, &mut remarks)?;
    let asked_feed = spindle * flutes * asked_chip * thinned * depth;
    let feed = most.map_or(asked_feed, |most| asked_feed.min(most));
    if feed < asked_feed {
        remarks.push(CuttingRemark::FeedHeld { asked: asked_feed, held: feed });
    }
    let chip_load = feed / (spindle * flutes);
    // the chip the edge leaves is the feed per tooth over the thinning, against the thinnest at this depth
    if chip_load / thinned < chip.low * depth {
        remarks.push(CuttingRemark::ChipTooThin { chip: chip_load / thinned, low: chip.low * depth });
    }
    let plunge = ask.limits.feed_z.map_or(feed * data.plunge_share, |most| (feed * data.plunge_share).min(most));
    let plan = CuttingPlan { spindle, feed, plunge, chip_load, remarks };
    let rated = positive(plan.spindle) && positive(plan.feed) && positive(plan.plunge) && positive(plan.chip_load);
    if rated { Ok(plan) } else { Err(CuttingRefusal::NotPositive) }
}

/// The rates of `tap`: it goes down one pitch a turn whatever the material ([`Tap::feed`]), so the chip is the pitch;
/// where the machine does not feed that fast down, the turns are lowered to the feed it does, as a rigid tapping cycle
/// keeps the two locked.
fn tapped(ask: &CuttingAsk<'_>, data: &MaterialCutting, tap: Tap) -> Result<CuttingPlan, CuttingRefusal> {
    let mut remarks = Vec::new();
    let asked = spindle_of(data.spindle, ask.cutter.shape.rated_diameter().mm, &ask.limits.spindle, &mut remarks)?;
    let feed_at = |turns: f64| -> Result<f64, CuttingRefusal> {
        let speed = SpindleSpeed::new(turns).map_err(|_| CuttingRefusal::NotPositive)?;
        tap.feed(speed).map(Feed::mm_per_min).map_err(|_| CuttingRefusal::NotPositive)
    };
    let pitch = tap.size().pitch;
    let spindle = match ask.limits.feed_z {
        Some(most) if feed_at(asked)? > most => {
            let held = lowered(asked, TapFed { pitch, most, limits: &ask.limits.spindle })?;
            // one remark of the turns: what the material asked, and what the tap turns at
            let first = match remarks.pop() {
                Some(CuttingRemark::SpindleHeld { asked, .. } | CuttingRemark::SpindleAssumed { asked, .. }) => asked,
                Some(other) => {
                    remarks.push(other);
                    asked
                }
                None => asked,
            };
            remarks.push(CuttingRemark::SpindleHeld { asked: first, held });
            held
        }
        Some(_) | None => asked,
    };
    let feed = feed_at(spindle)?;
    Ok(CuttingPlan { spindle, feed, plunge: feed, chip_load: pitch.mm, remarks })
}

/// A tap fed down by a machine: its pitch, the fastest feed down of the machine, mm/min, and its spindle.
#[derive(Clone, Copy)]
struct TapFed<'a> {
    pitch: Length,
    most: f64,
    limits: &'a SpindleLimits,
}

/// The turns a tap fed by `fed` is lowered to from `asked`, so one pitch a turn is no faster than the machine feeds
/// down: those of that feed, or the step of the dial under them.
///
/// # Errors
///
/// [`CuttingRefusal::TapPastFeed`] where the slowest turns of the spindle are past them.
fn lowered(asked: f64, fed: TapFed<'_>) -> Result<f64, CuttingRefusal> {
    let fastest = (fed.most / fed.pitch.mm).min(asked);
    match held_spindle(fastest, fed.limits)? {
        Spindle::AsAsked => Ok(fastest),
        Spindle::Held { turns } if turns <= fastest => Ok(turns),
        Spindle::Held { .. } => Err(CuttingRefusal::TapPastFeed { pitch: fed.pitch, most: fed.most }),
    }
}

/// How the teeth of a cutter meet the material, and the fastest the machine feeds them.
struct Teeth {
    /// How many feeds of a tooth a turn makes: one of a drill, fed by the turn.
    flutes: f64,
    /// How much the chip is thickened for a narrow cut, x.
    thinned: f64,
    /// How much of the chip is kept at the depth, x.
    depth: f64,
    /// The fastest feed of the axes the cutter is fed along: down for a drill.
    most: Option<f64>,
}

/// The teeth of a cutter of `class` in the cut `ask`.
fn teeth(ask: &CuttingAsk<'_>, class: CutterClass) -> Teeth {
    if class == CutterClass::Drill {
        return Teeth { flutes: 1.0, thinned: 1.0, depth: 1.0, most: ask.limits.feed_z };
    }
    let shape = &ask.cutter.shape;
    let diameter = shape.rated_diameter().mm;
    Teeth {
        flutes: f64::from(shape.flutes()),
        thinned: thinning(ask.engagement.step_over.mm / diameter),
        depth: depth_share(ask.engagement.step_down.mm / diameter),
        most: ask.limits.feed_xy,
    }
}

/// The material's data for the cutter asked, the cutter and the engagement checked.
fn data_of<'a>(ask: &CuttingAsk<'a>) -> Result<&'a MaterialCutting, CuttingRefusal> {
    if let Some(refusal) = ask.cutter.refused() {
        return Err(CuttingRefusal::Cutter(refusal));
    }
    let class = ask.cutter.class();
    let of = |class| ask.material.iter().find(|data| data.class == class && data.cutter == ask.cutter.made_of);
    let data = of(class).or_else(|| class.stands_in().and_then(of)).ok_or(CuttingRefusal::NoCuttingData { class })?;
    if let Some(problem) = data.problem() {
        return Err(CuttingRefusal::Material(problem));
    }
    let engaged = positive(ask.engagement.step_over.mm) && positive(ask.engagement.step_down.mm);
    if engaged { Ok(data) } else { Err(CuttingRefusal::NotPositive) }
}

/// The turns the material asks of a cutter of `diameter`, held by the machine, what was held said in `remarks`.
fn spindle_of(
    intent: SpindleIntent,
    diameter: f64,
    limits: &SpindleLimits,
    remarks: &mut Vec<CuttingRemark>,
) -> Result<f64, CuttingRefusal> {
    let asked = match intent {
        SpindleIntent::Surface { metres_per_minute } => {
            let asked = 1000.0 * metres_per_minute / (std::f64::consts::PI * diameter);
            if *limits == SpindleLimits::Unknown && asked > ASSUMED_MOST {
                remarks.push(CuttingRemark::SpindleAssumed { asked, held: ASSUMED_MOST });
                return Ok(ASSUMED_MOST);
            }
            asked
        }
        SpindleIntent::ShareOfMax { share } => share * spindle_max(limits)?,
        SpindleIntent::Fixed { rpm } => rpm,
    };
    match held_spindle(asked, limits)? {
        Spindle::AsAsked => Ok(asked),
        Spindle::Held { turns } if turns > asked => {
            remarks.push(CuttingRemark::SpindleTooFast { asked, held: turns });
            Ok(turns)
        }
        Spindle::Held { turns } => {
            remarks.push(CuttingRemark::SpindleHeld { asked, held: turns });
            Ok(turns)
        }
    }
}

/// Whether `number` is finite and above zero.
fn positive(number: f64) -> bool {
    number.is_finite() && number > 0.0
}

/// How much thicker the chip per tooth is asked of a cut `share` of the diameter wide, so the chip the edge leaves is
/// as thick as at half the diameter: `1 / (2 sqrt(s (1 - s)))` under half, 1 from half on, at most [`MAX_THINNING`].
fn thinning(share: f64) -> f64 {
    if share >= FULL_CHIP_SHARE {
        return 1.0;
    }
    let factor = 2.0 * (share * (1.0 - share)).sqrt();
    if factor > 0.0 { (1.0 / factor).min(MAX_THINNING) } else { MAX_THINNING }
}

/// The share of the chip per tooth kept at a depth `depth` diameters deep.
fn depth_share(depth: f64) -> f64 {
    if depth > 2.0 {
        DEEPER_SHARE
    } else if depth > 1.0 {
        DEEP_SHARE
    } else {
        1.0
    }
}

/// The chip per tooth of a table at `diameter`: straight between the rows around it; past the last row that row,
/// the table not stretched past what it holds; before the first that row in proportion to the diameter, as a thinner
/// cutter bends and breaks under the chip of a thicker one.
///
/// # Errors
///
/// [`CuttingRefusal::NotPositive`] for an empty table, a row not above zero, a low past its high or rows not by rising
/// diameter.
fn chip_at(rows: &[ChipLoadPoint], diameter: f64) -> Result<ChipLoadPoint, CuttingRefusal> {
    let first = rows.first().ok_or(CuttingRefusal::NotPositive)?;
    let last = rows.last().ok_or(CuttingRefusal::NotPositive)?;
    if !table_sound(rows) {
        return Err(CuttingRefusal::NotPositive);
    }
    if diameter <= first.diameter {
        let thinner = diameter / first.diameter;
        return Ok(ChipLoadPoint { diameter, low: first.low * thinner, high: first.high * thinner });
    }
    if diameter >= last.diameter {
        return Ok(*last);
    }
    let after = rows.iter().position(|row| row.diameter >= diameter).ok_or(CuttingRefusal::NotPositive)?;
    let below = after.checked_sub(1).and_then(|at| rows.get(at)).ok_or(CuttingRefusal::NotPositive)?;
    let above = rows.get(after).ok_or(CuttingRefusal::NotPositive)?;
    let t = (diameter - below.diameter) / (above.diameter - below.diameter);
    Ok(ChipLoadPoint {
        diameter,
        low: below.low + t * (above.low - below.low),
        high: below.high + t * (above.high - below.high),
    })
}

/// WHETHER A TABLE OF THE CHIP PER TOOTH READS: at least one row, every number above zero, no low past its high, the
/// rows by rising diameter - the one rule of the table, for the door of the rates and the check of a material alike.
pub(crate) fn table_sound(rows: &[ChipLoadPoint]) -> bool {
    let sound = rows.iter().all(|row| positive(row.diameter) && positive(row.low) && row.high >= row.low);
    let rising = rows.windows(2).all(|pair| pair.first().map(|row| row.diameter) < pair.last().map(|row| row.diameter));
    !rows.is_empty() && sound && rising
}

/// Why the cutting data of a material do not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialProblem {
    /// The material holds no cutting data.
    NoCutting,
    /// A table of the chip per tooth is empty, has a number not above zero, a low past its high, or rows not by rising
    /// diameter.
    Table {
        /// The class of cutter of the data.
        class: CutterClass,
    },
    /// The spindle is asked as a speed or turns not above zero, or a share not above 0 or past 1.
    Spindle {
        /// The class of cutter of the data.
        class: CutterClass,
    },
    /// The plunge is a share not above 0 or past 1 of the feed.
    Plunge {
        /// The class of cutter of the data.
        class: CutterClass,
    },
    /// Two data are given for one class of cutter made of one material.
    Twice {
        /// The class of cutter.
        class: CutterClass,
    },
    /// No source of the numbers is named.
    NoSource {
        /// The class of cutter of the data.
        class: CutterClass,
    },
}

/// Whether `value` is a share: above 0 and at most 1.
fn share(value: f64) -> bool {
    positive(value) && value <= 1.0
}

impl SpindleIntent {
    /// Whether the intent can turn a spindle: a speed or turns above zero, a share above 0 and at most 1.
    #[must_use]
    pub fn sound(self) -> bool {
        match self {
            SpindleIntent::Surface { metres_per_minute } => positive(metres_per_minute),
            SpindleIntent::ShareOfMax { share: asked } => share(asked),
            SpindleIntent::Fixed { rpm } => positive(rpm),
        }
    }
}

impl MaterialCutting {
    /// WHY THE DATA DO NOT READ, or `None`: the one law of the data of a material, for the check of a library and the
    /// door of the rates alike - a sound table ([`table_sound`]), a spindle that turns ([`SpindleIntent::sound`]), a
    /// plunge a share of the feed, a source named.
    #[must_use]
    pub fn problem(&self) -> Option<MaterialProblem> {
        let class = self.class;
        if !table_sound(&self.chip_load) {
            Some(MaterialProblem::Table { class })
        } else if !self.spindle.sound() {
            Some(MaterialProblem::Spindle { class })
        } else if !share(self.plunge_share) {
            Some(MaterialProblem::Plunge { class })
        } else {
            self.source.trim().is_empty().then_some(MaterialProblem::NoSource { class })
        }
    }
}

/// Whether the machine turned the spindle as asked.
enum Spindle {
    /// As asked.
    AsAsked,
    /// Held at other turns.
    Held {
        /// The turns held.
        turns: f64,
    },
}

/// The speed `asked` held by the machine: into its range, or down to the highest step not above it (the lowest step
/// under them all).
///
/// # Errors
///
/// [`CuttingRefusal::NotPositive`] for a range turned upside down or a dial of no step.
fn held_spindle(asked: f64, limits: &SpindleLimits) -> Result<Spindle, CuttingRefusal> {
    let turns = match limits {
        SpindleLimits::Unknown => return Ok(Spindle::AsAsked),
        SpindleLimits::Range { min, max } if min <= max => {
            if asked < *min {
                *min
            } else if asked > *max {
                *max
            } else {
                return Ok(Spindle::AsAsked);
            }
        }
        SpindleLimits::Range { .. } => return Err(CuttingRefusal::NotPositive),
        SpindleLimits::Steps { rpm } => {
            let under = rpm.iter().copied().filter(|step| *step <= asked).reduce(f64::max);
            under.or_else(|| rpm.iter().copied().reduce(f64::min)).ok_or(CuttingRefusal::NotPositive)?
        }
    };
    Ok(Spindle::Held { turns })
}

/// The machine's highest speed.
fn spindle_max(limits: &SpindleLimits) -> Result<f64, CuttingRefusal> {
    match limits {
        SpindleLimits::Unknown => Err(CuttingRefusal::NoSpindleMax),
        SpindleLimits::Range { max, .. } => Ok(*max),
        SpindleLimits::Steps { rpm } => rpm.iter().copied().reduce(f64::max).ok_or(CuttingRefusal::NoSpindleMax),
    }
}
