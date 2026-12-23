//! What an operation is asked with, each checked once where it is made: the heights, the step down, the leads,
//! and why one of them (or a rate, a cutter, a dwell, a drilling cycle) was not taken.
//!
//! Heights are absolute Z in the frame of the setup. The levels of the passes come from one door,
//! [`Heights::levels`], so the profile, the pocket and the face divide a depth alike.

use qymcad_math::{Angle, Length, Span2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::{EndMill, EntryRefusal, MaterialProblem};

/// The most passes or pecks one depth is divided into: 10 000 is 100 mm taken 0.01 mm at a time, past any depth a
/// 2.5D strategy cuts or a drill reaches; a step that asks more is a typing slip, and the program it would make is
/// millions of lines.
const MOST_PASSES: u32 = 10_000;

/// The longest a lead may be: 1000 mm, the reach of a large router table; a lead is a few millimetres.
const MOST_LEAD: Length = Length::mm(1000.0);

/// The four heights an operation is asked with, absolute Z in the frame of the setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightsSpec {
    /// Where the cutter travels between chains and arrives from: clear of the part, the stock and the clamps.
    pub clearance: f64,
    /// Where the cutter rises to between passes, and plunges from: above the top of the material.
    pub retract: f64,
    /// The top of the material the operation cuts.
    pub top: f64,
    /// The deepest the cutter goes.
    pub bottom: f64,
}

/// The four heights of an operation and the one it feeds from: `clearance >= retract >= feed > top > bottom`, all
/// finite. Made only by [`Heights::new`], which feeds from the retract, and [`Heights::feeding_from`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heights {
    spec: HeightsSpec,
    feed: f64,
}

impl Heights {
    /// Whether every height of it stands at the one of `other`, within [`tol::SAME_POINT`].
    #[must_use]
    pub fn level_with(self, other: Heights) -> bool {
        let same = |one: f64, two: f64| (one - two).abs() <= tol::SAME_POINT.mm;
        same(self.spec.clearance, other.spec.clearance)
            && same(self.spec.retract, other.spec.retract)
            && same(self.spec.top, other.spec.top)
            && same(self.spec.bottom, other.spec.bottom)
            && same(self.feed, other.feed)
    }

    /// The heights of `spec`, fed from the retract.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotFinite`] for a height that is not a finite number, [`InputRefusal::ClearanceBelowRetract`],
    /// [`InputRefusal::RetractNotAboveTop`] and [`InputRefusal::BottomNotBelowTop`] for heights out of their order.
    pub fn new(spec: HeightsSpec) -> Result<Heights, InputRefusal> {
        let HeightsSpec { clearance, retract, top, bottom } = spec;
        if !(clearance.is_finite() && retract.is_finite() && top.is_finite() && bottom.is_finite()) {
            return Err(InputRefusal::NotFinite);
        }
        if clearance < retract {
            return Err(InputRefusal::ClearanceBelowRetract { clearance, retract });
        }
        if retract <= top {
            return Err(InputRefusal::RetractNotAboveTop { retract, top });
        }
        if bottom >= top {
            return Err(InputRefusal::BottomNotBelowTop { top, bottom });
        }
        Ok(Heights { spec, feed: retract })
    }

    /// THE SAME HEIGHTS FED FROM `feed`: the cutter comes down past the retract to it at a rapid and feeds from there,
    /// so no feed is spent on the air between the two.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotFinite`], [`InputRefusal::FeedAboveRetract`] and [`InputRefusal::FeedNotAboveTop`].
    pub fn feeding_from(self, feed: f64) -> Result<Heights, InputRefusal> {
        let HeightsSpec { retract, top, .. } = self.spec;
        if !feed.is_finite() {
            return Err(InputRefusal::NotFinite);
        }
        if feed > retract {
            return Err(InputRefusal::FeedAboveRetract { feed, retract });
        }
        if feed <= top {
            return Err(InputRefusal::FeedNotAboveTop { feed, top });
        }
        Ok(Heights { feed, ..self })
    }

    /// The clearance height.
    #[must_use]
    pub fn clearance(self) -> f64 {
        self.spec.clearance
    }

    /// The retract height.
    #[must_use]
    pub fn retract(self) -> f64 {
        self.spec.retract
    }

    /// The feed height: where the cutter comes down to at a rapid and feeds from.
    #[must_use]
    pub fn feed(self) -> f64 {
        self.feed
    }

    /// The top of the material.
    #[must_use]
    pub fn top(self) -> f64 {
        self.spec.top
    }

    /// The bottom of the cut.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.spec.bottom
    }

    /// How deep the operation cuts: from the top to the bottom.
    #[must_use]
    pub fn depth(self) -> Length {
        Length::mm(self.spec.top - self.spec.bottom)
    }

    /// THE Z OF EVERY PASS, from the top down: `ceil(depth / step)` passes, each a full step below the one before,
    /// the last one exactly at the bottom. A depth that is a whole number of steps to within [`tol::VALUE`] of the
    /// ratio takes that number: 6 mm at 2 mm is three passes, not four with the last of 1e-15 mm.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::TooManyPasses`] for more passes than a 2.5D strategy cuts.
    pub fn levels(self, step: StepDown) -> Result<Vec<f64>, InputRefusal> {
        let passes = passes(Cut { depth: self.depth(), step: step.length() })?;
        Ok((1..=passes)
            .map(
                |pass| {
                    if pass == passes { self.spec.bottom } else { self.spec.top - f64::from(pass) * step.length().mm }
                },
            )
            .collect())
    }
}

/// How deep one pass cuts below the one before: finite and above zero. Made only by [`StepDown::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepDown {
    step: Length,
}

impl StepDown {
    /// The step down of `step`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::StepDownNotPositive`] for a step that is not finite or not above zero.
    pub fn new(step: Length) -> Result<StepDown, InputRefusal> {
        if positive(step.mm) { Ok(StepDown { step }) } else { Err(InputRefusal::StepDownNotPositive { step }) }
    }

    /// The step.
    #[must_use]
    pub fn length(self) -> Length {
        self.step
    }
}

/// How far each ring of a pocket stands from the one before: finite and above zero. Made only by [`Stepover::new`];
/// whether it fits a cutter - at most its radius, so the rings leave no ridge between them - is [`Stepover::fits`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stepover {
    step: Length,
}

impl Stepover {
    /// The stepover of `step`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::StepoverNotPositive`] for a step not finite or not above zero.
    pub fn new(step: Length) -> Result<Stepover, InputRefusal> {
        if positive(step.mm) {
            Ok(Stepover { step })
        } else {
            Err(InputRefusal::StepoverNotPositive { stepover: step })
        }
    }

    /// WHETHER THE STEPOVER FITS `tool`: at most the radius of the flat of its tip, so the rings it lays leave no ridge
    /// between them.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::StepoverPastRing`] for a step past that radius.
    pub fn fits(self, tool: EndMill) -> Result<(), InputRefusal> {
        past_ring(self.step, tool)
            .map_or(Ok(()), |most| Err(InputRefusal::StepoverPastRing { stepover: self.step, most }))
    }

    /// WHETHER STRAIGHT ROWS CUT BY `tool` THIS FAR APART LEAVE NO RIDGE: at most the width of the flat of its tip, the
    /// next row taking up where the one before ended, as a facing lays them.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::StepoverPastRow`] for a step past that width.
    pub fn leaves_no_ridge(self, tool: EndMill) -> Result<(), InputRefusal> {
        let most = Length::mm(2.0 * tool.flat_radius().mm);
        if self.step.mm > most.mm + tol::SAME_POINT.mm {
            return Err(InputRefusal::StepoverPastRow { stepover: self.step, most });
        }
        Ok(())
    }

    /// The step.
    #[must_use]
    pub fn length(self) -> Length {
        self.step
    }
}

/// The most two rings cut by `tool` stand apart with no ridge between them, where `apart` is more: the radius of the
/// flat of its tip.
fn past_ring(apart: Length, tool: EndMill) -> Option<Length> {
    let most = tool.flat_radius();
    (apart.mm > most.mm + tol::SAME_POINT.mm).then_some(most)
}

/// What the passes by the step down leave on the walls for a finishing pass: finite and above zero. Made only by
/// [`FinishStock::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishStock {
    stock: Length,
}

impl FinishStock {
    /// The layer `stock` thick.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::FinishNotPositive`] for a thickness not finite or not above zero.
    pub fn new(stock: Length) -> Result<FinishStock, InputRefusal> {
        if positive(stock.mm) { Ok(FinishStock { stock }) } else { Err(InputRefusal::FinishNotPositive { stock }) }
    }

    /// WHETHER A RING ALONG THE WALLS OF A POCKET THIS FAR FROM THE RINGS BEFORE IT LEAVES NO RIDGE on the floor: at
    /// most the radius of the flat of the tip of `tool`, as a stepover.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::FinishPastRing`] for a layer past that radius.
    pub fn fits(self, tool: EndMill) -> Result<(), InputRefusal> {
        past_ring(self.stock, tool).map_or(Ok(()), |most| Err(InputRefusal::FinishPastRing { stock: self.stock, most }))
    }

    /// How thick it is.
    #[must_use]
    pub fn length(self) -> Length {
        self.stock
    }
}

/// The size of a lead: its length if straight, its radius if an arc; longer than [`tol::SAME_POINT`] (an arc of a
/// shorter radius has no centre to turn about) and at most 1000 mm. Made only by
/// [`LeadSize::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeadSize {
    size: Length,
}

impl LeadSize {
    /// The lead size `size`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::LeadOutOfRange`] for a size that is not finite, not above zero or past 1000 mm.
    pub fn new(size: Length) -> Result<LeadSize, InputRefusal> {
        if size.mm.is_finite() && size.mm > tol::SAME_POINT.mm && size.mm <= MOST_LEAD.mm {
            Ok(LeadSize { size })
        } else {
            Err(InputRefusal::LeadOutOfRange { size, most: MOST_LEAD })
        }
    }

    /// The size.
    #[must_use]
    pub fn length(self) -> Length {
        self.size
    }
}

/// How the cutter enters or leaves a pass at its level. A lead lies on the side of the path away from the material,
/// so the cutter meets the wall moving along it, not into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lead {
    /// No lead: the cutter plunges onto the path and rises from it.
    Direct,
    /// A straight line square to the path, of the given length, from (or to) the side away from the material.
    Straight(LeadSize),
    /// A quarter of a circle of the given radius, tangent to the path where it meets it, on the side away from the
    /// material.
    Arc(LeadSize),
}

/// The lead into every pass and the lead out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leads {
    /// How the cutter enters a pass.
    pub lead_in: Lead,
    /// How the cutter leaves a pass.
    pub lead_out: Lead,
}

impl Leads {
    /// No lead in and none out.
    pub const DIRECT: Leads = Leads { lead_in: Lead::Direct, lead_out: Lead::Direct };

    /// Whether there is none of them.
    #[must_use]
    pub fn is_direct(self) -> bool {
        matches!(self, Leads { lead_in: Lead::Direct, lead_out: Lead::Direct })
    }
}

/// Why a value an operation or a program is asked with was not taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputRefusal {
    /// A value of the job (a height, a coordinate, the stock) is not a finite number.
    NotFinite,
    /// A feed is not above zero.
    FeedNotPositive {
        /// The feed asked, mm/min.
        mm_per_min: f64,
    },
    /// A spindle speed is not above zero.
    SpeedNotPositive {
        /// The speed asked, turns per minute.
        rpm: f64,
    },
    /// A cutter diameter is not above zero.
    DiameterNotPositive {
        /// The diameter asked.
        diameter: Length,
    },
    /// A cutter has no flutes.
    NoFlutes,
    /// A flute length is not above zero.
    FluteLengthNotPositive {
        /// The flute length asked.
        flute_length: Length,
    },
    /// The shank, the length or the stickout of a tool is not above zero.
    BodyNotPositive {
        /// The size given.
        size: Length,
    },
    /// A tool is shorter than its flutes.
    ShorterThanFlutes {
        /// Its whole length.
        length: Length,
        /// How long its flutes are.
        flute_length: Length,
    },
    /// Two presets of a cutter are for one stock.
    PresetTwice,
    /// A preset of a cutter gives cutting data refused as a material's are.
    Preset {
        /// Why its data are refused.
        problem: MaterialProblem,
    },
    /// A holder of no step.
    HolderEmpty,
    /// A holder of more steps than are told.
    HolderTooManySteps {
        /// How many it has.
        count: u32,
        /// The most told.
        most: u32,
    },
    /// A size of a step of a holder is not above zero.
    HolderStepNotPositive {
        /// The size.
        size: Length,
    },
    /// A tool number of zero.
    ToolNumberZero,
    /// A tool number higher than a tool takes.
    ToolNumberPastMost {
        /// The highest.
        most: u32,
    },
    /// A step down is not above zero.
    StepDownNotPositive {
        /// The step asked.
        step: Length,
    },
    /// The point angle of a drill is not above 0 and under 180 deg.
    TipAngleOutOfRange {
        /// The angle asked.
        angle: Angle,
    },
    /// A strategy of walls and floors is asked to cut with a cutter that is no end mill.
    NotEndMill,
    /// A drilling is asked to cut with a cutter that is no twist drill.
    NotTwistDrill,
    /// A V-carving or a chamfer is asked to cut with a cutter that is no cone: a V-bit or a chamfer mill.
    NotCone,
    /// A drilling is asked to cut with a cutter fed down no axis: an end mill, a V-bit, a thread mill.
    NotHoleCutter,
    /// A thread milling is asked to cut with a cutter that is no thread mill.
    NotThreadMill,
    /// A drilling cycle is asked of a cutter it breaks or marks: a tap fed as a drill, a reamer out at a rapid.
    CycleNotOfCutter,
    /// The pitch of a tap or of the rows of a thread mill is not above zero and under its diameter.
    PitchOutOfRange {
        /// The pitch asked.
        pitch: Length,
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// A thread mill of rows is asked with no row.
    NoRows,
    /// A cone fed down its axis is asked to stand wider than it is, or no wider than the flat of its point.
    AcrossOutOfCone {
        /// The width asked.
        across: Length,
        /// The diameter of the cone.
        diameter: Length,
    },
    /// A thread mill of rows of one pitch is asked to cut a thread of another.
    PitchNotOfCutter {
        /// The pitch of the thread.
        thread: Length,
        /// The pitch of its rows.
        cutter: Length,
    },
    /// A chamfer is not wider than nothing.
    ChamferNotPositive {
        /// The width asked.
        width: Length,
    },
    /// The point of a cone is asked to stay over the foot of its chamfer.
    TipOffsetBelowZero {
        /// The offset asked.
        offset: Length,
    },
    /// The corner of a bull nose is not above zero or runs past half its diameter.
    CornerPastRadius {
        /// The corner asked.
        corner: Length,
        /// Half the diameter of the cutter.
        radius: Length,
    },
    /// The angle between the flanks of a cone cutter is not above 0 and under 180 deg.
    IncludedAngleOutOfRange {
        /// The angle asked.
        angle: Angle,
    },
    /// The lead of the inserts of a face mill is under [`crate::FaceMillSize::LEAST_LEAD`] or past 90 deg.
    FaceLeadOutOfRange {
        /// The angle asked.
        angle: Angle,
    },
    /// The flat at the point of a cone cutter is below zero or not under its diameter.
    TipPastDiameter {
        /// The flat asked.
        tip: Length,
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// A stepover is not above zero.
    StepoverNotPositive {
        /// The stepover asked.
        stepover: Length,
    },
    /// The rings of a pocket stand farther apart than half the flat of the tip: ridges would be left between them.
    StepoverPastRing {
        /// The stepover asked.
        stepover: Length,
        /// The most this cutter takes: the radius of its flat.
        most: Length,
    },
    /// The rows of a facing stand farther apart than the flat of the tip is wide: strips would be left between them.
    StepoverPastRow {
        /// The stepover asked.
        stepover: Length,
        /// The most this cutter takes: the width of its flat.
        most: Length,
    },
    /// The depth runs past the flutes: the shank would rub the wall.
    DeeperThanFlutes {
        /// The depth asked.
        depth: Length,
        /// The flute length of the cutter.
        flute_length: Length,
    },
    /// Stock below zero by the radius of the cutter or more: the centre would stand on the walls or past them.
    StockPastTool {
        /// The stock asked.
        stock: Length,
        /// The radius of the cutter.
        radius: Length,
    },
    /// What is left for a finishing pass is not above zero.
    FinishNotPositive {
        /// The thickness asked.
        stock: Length,
    },
    /// What a pocket leaves for its finishing pass is wider than half the flat of the tip: a ridge would be left on the
    /// floor along the walls.
    FinishPastRing {
        /// The thickness asked.
        stock: Length,
        /// The most this cutter takes: the radius of its flat.
        most: Length,
    },
    /// A slot asked narrower than its cutter.
    SlotNarrowerThanTool {
        /// The width asked.
        width: Length,
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// A slot wider than its cutter asked of a ball, which leaves ridges on a floor.
    WideSlotNeedsFlat,
    /// A cut asked to go less than nothing under its bottom.
    OvercutBelowZero {
        /// How far it is asked to go.
        overcut: Length,
    },
    /// A lead is not above zero or longer than the longest taken.
    LeadOutOfRange {
        /// The size asked.
        size: Length,
        /// The longest taken.
        most: Length,
    },
    /// The way down into the material is refused.
    Entry(EntryRefusal),
    /// The rows of a facing asked to run less than nothing past its edge, or farther than is taken.
    RunOutOutOfRange {
        /// How far they are asked to.
        run_out: Length,
        /// The farthest taken.
        most: Length,
    },
    /// A dwell of no time.
    DwellZero,
    /// The clearance height stands below the retract height.
    ClearanceBelowRetract {
        /// The clearance Z.
        clearance: f64,
        /// The retract Z.
        retract: f64,
    },
    /// The retract height does not stand above the top of the material.
    RetractNotAboveTop {
        /// The retract Z.
        retract: f64,
        /// The top Z.
        top: f64,
    },
    /// The feed height stands above the retract height.
    FeedAboveRetract {
        /// The feed height, Z.
        feed: f64,
        /// The retract Z.
        retract: f64,
    },
    /// The feed height does not stand above the top of the material.
    FeedNotAboveTop {
        /// The feed height, Z.
        feed: f64,
        /// The top Z.
        top: f64,
    },
    /// The bottom does not stand below the top.
    BottomNotBelowTop {
        /// The top Z.
        top: f64,
        /// The bottom Z.
        bottom: f64,
    },
    /// The step down divides the depth into more passes than a strategy cuts.
    TooManyPasses {
        /// The depth.
        depth: Length,
        /// The step down.
        step: Length,
    },
    /// Tabs of which there are none, or of no width or no height.
    TabsOfNothing,
    /// Tabs as high as the cut is deep or higher: nothing would be cut under them.
    TabsPastDepth {
        /// How high they are asked.
        height: Length,
        /// How deep the cut goes.
        depth: Length,
    },
    /// A drilling cycle with no hole.
    NoHoles,
    /// The retract plane of a drilling cycle does not stand above its bottom.
    RetractNotAboveBottom {
        /// The retract Z.
        retract: f64,
        /// The bottom Z.
        bottom: f64,
    },
    /// The start level of a drilling cycle stands below its retract plane.
    StartBelowRetract {
        /// The start Z.
        start: f64,
        /// The retract Z.
        retract: f64,
    },
    /// Rows over a surface stand farther apart than the cutter is wide: strips would be left uncut between them.
    StepoverPastTool {
        /// The stepover asked.
        stepover: Length,
        /// The most this cutter takes: its diameter.
        most: Length,
    },
    /// The depth of an engraving under a surface is not above zero.
    EngravedDepthNotPositive {
        /// The depth asked.
        depth: Length,
    },
    /// The taper of a tapered ball nose is not above 0 and under 90 deg from its axis, or its ball does not fit under
    /// its diameter.
    TaperOutOfRange {
        /// The taper asked, from the axis.
        taper: Angle,
        /// The diameter of the ball.
        ball: Length,
    },
    /// The slopes a finishing takes run from no angle to a larger one between 0 and 90 deg.
    SlopesOutOfRange {
        /// The gentlest asked, from the level.
        from: Angle,
        /// The steepest.
        to: Angle,
    },
    /// The ridge left between two courses is no finishing: under the least, or past the most.
    ScallopOutOfRange {
        /// The height asked.
        height: Length,
        /// The lowest taken.
        least: Length,
        /// The highest taken.
        most: Length,
    },
    /// What is left on a surface is below zero.
    LeaveBelowZero {
        /// What was asked.
        leave: Length,
    },
    /// More passes than are laid beside a joint.
    PassesPastMost {
        /// The most.
        most: u32,
    },
    /// The corner a pencil is asked along is not between 90 and 175 deg.
    CornerOutOfRange {
        /// The corner asked, between its two faces.
        corner: Angle,
        /// The least taken.
        least: Angle,
        /// The most taken.
        most: Angle,
    },
    /// A peck of a drilling cycle is not above zero.
    PeckNotPositive {
        /// The peck asked.
        peck: Length,
    },
}

/// Whether a number of the job is a size at all: finite and above zero. A NaN fails the comparison and an infinity
/// the finite test, so neither passes as a size.
pub(crate) fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// The numbers of a finishing over a surface that no type of theirs checks.
#[derive(Clone, Copy)]
pub(crate) struct OverNumbers<'a> {
    /// The window it is laid in.
    pub(crate) window: Span2,
    /// The lengths that may be nothing.
    pub(crate) sizes: &'a [Length],
    /// How near the part the path is laid.
    pub(crate) tolerance: Length,
}

impl OverNumbers<'_> {
    /// # Errors
    ///
    /// [`InputRefusal::NotFinite`] for one that is none, a length below zero, a tolerance not above it.
    pub(crate) fn checked(self) -> Result<(), InputRefusal> {
        let window = self.window.min.is_finite() && self.window.max.is_finite();
        let sized = self.sizes.iter().all(|size| size.mm.is_finite() && size.mm >= 0.0);
        if window && sized && positive(self.tolerance.mm) { Ok(()) } else { Err(InputRefusal::NotFinite) }
    }
}

/// A depth taken a step at a time: the passes of a profile, the pecks of a drill.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    /// How deep it goes in all.
    pub(crate) depth: Length,
    /// How deep each pass or peck goes, above zero.
    pub(crate) step: Length,
}

/// How many passes `cut` takes: `ceil(depth / step)`, a whole number of steps to within [`tol::VALUE`] of the ratio
/// taking that number, at least one.
///
/// # Errors
///
/// [`InputRefusal::TooManyPasses`] past [`MOST_PASSES`]: a step that asks more is a typing slip.
pub(crate) fn passes(cut: Cut) -> Result<u32, InputRefusal> {
    steps_of(Stride { span: cut.depth.mm, step: cut.step.mm }, CountRange { min: 1, max: MOST_PASSES })
        .ok_or(InputRefusal::TooManyPasses { depth: cut.depth, step: cut.step })
}
