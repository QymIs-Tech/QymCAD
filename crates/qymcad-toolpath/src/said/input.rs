//! The words of the refusals of what a job is asked with: a cutter, its feeds, its heights, its steps. The one job
//! owned here: a catalogue key per variant of [`InputRefusal`], its arguments and its tone.

use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

use super::of;
use crate::{InputRefusal, MaterialProblem};

impl Said for InputRefusal {
    #[expect(clippy::too_many_lines, reason = "one arm per refusal of an input: the table of their words")]
    fn phrase(&self) -> Phrase {
        match *self {
            InputRefusal::NotFinite => Phrase::new(key!("toolpath-not-finite")),
            InputRefusal::FeedNotPositive { mm_per_min } => Phrase::new(key!("toolpath-feed-not-positive"))
                .with("feed", Arg::Number(Measure { value: mm_per_min, precision: Precision::Whole })),
            InputRefusal::SpeedNotPositive { rpm } => Phrase::new(key!("toolpath-speed-not-positive"))
                .with("speed", Arg::Number(Measure { value: rpm, precision: Precision::Whole })),
            InputRefusal::DiameterNotPositive { diameter } => {
                of(key!("toolpath-diameter-not-positive"), "diameter", diameter)
            }
            InputRefusal::NoFlutes => Phrase::new(key!("toolpath-no-flutes")),
            InputRefusal::BodyNotPositive { size } => of(key!("toolpath-body-not-positive"), "size", size),
            InputRefusal::ShorterThanFlutes { length, flute_length } => {
                of(key!("toolpath-shorter-than-flutes"), "length", length).with("flutes", Arg::length(flute_length.mm))
            }
            InputRefusal::FluteLengthNotPositive { flute_length } => {
                of(key!("toolpath-flute-length-not-positive"), "length", flute_length)
            }
            InputRefusal::PresetTwice => Phrase::new(key!("toolpath-preset-twice")),
            InputRefusal::Preset { problem } => Phrase::new(match problem {
                MaterialProblem::Table { .. } => key!("toolpath-preset-chip"),
                MaterialProblem::Spindle { .. } => key!("toolpath-preset-spindle"),
                MaterialProblem::Plunge { .. } => key!("toolpath-preset-plunge"),
                // one preset holds one row, its own class and a source of the program: none of these is reached
                MaterialProblem::NoCutting | MaterialProblem::Twice { .. } | MaterialProblem::NoSource { .. } => {
                    key!("toolpath-preset-refused")
                }
            }),
            InputRefusal::HolderEmpty => Phrase::new(key!("toolpath-holder-empty")),
            InputRefusal::HolderTooManySteps { count, most } => Phrase::new(key!("toolpath-holder-too-many-steps"))
                .with("count", Arg::count(count))
                .with("most", Arg::count(most)),
            InputRefusal::HolderStepNotPositive { size } => of(key!("toolpath-holder-step-not-positive"), "size", size),
            InputRefusal::ToolNumberZero => Phrase::new(key!("toolpath-tool-number-zero")),
            InputRefusal::ToolNumberPastMost { most } => {
                Phrase::new(key!("toolpath-tool-number-past-most")).with("most", Arg::count(most))
            }
            InputRefusal::TipAngleOutOfRange { angle } => {
                Phrase::new(key!("toolpath-tip-angle-out-of-range")).with("angle", Arg::Angle(angle.to_degrees()))
            }
            InputRefusal::NotEndMill => Phrase::new(key!("toolpath-not-end-mill")),
            InputRefusal::NotTwistDrill => Phrase::new(key!("toolpath-not-twist-drill")),
            InputRefusal::NotCone => Phrase::new(key!("toolpath-not-cone")),
            InputRefusal::NotHoleCutter => Phrase::new(key!("toolpath-not-hole-cutter")),
            InputRefusal::NotThreadMill => Phrase::new(key!("toolpath-not-thread-mill")),
            InputRefusal::CycleNotOfCutter => Phrase::new(key!("toolpath-cycle-not-of-cutter")),
            InputRefusal::PitchOutOfRange { pitch, diameter } => {
                of(key!("toolpath-pitch-out-of-range"), "pitch", pitch).with("diameter", Arg::length(diameter.mm))
            }
            InputRefusal::NoRows => Phrase::new(key!("toolpath-no-rows")),
            InputRefusal::AcrossOutOfCone { across, diameter } => {
                of(key!("toolpath-across-out-of-cone"), "across", across).with("diameter", Arg::length(diameter.mm))
            }
            InputRefusal::PitchNotOfCutter { thread, cutter } => {
                of(key!("toolpath-pitch-not-of-cutter"), "thread", thread).with("cutter", Arg::length(cutter.mm))
            }
            InputRefusal::ChamferNotPositive { width } => of(key!("toolpath-chamfer-not-positive"), "width", width),
            InputRefusal::TipOffsetBelowZero { offset } => of(key!("toolpath-tip-offset-below-zero"), "offset", offset),
            InputRefusal::CornerPastRadius { corner, radius } => {
                of(key!("toolpath-corner-past-radius"), "corner", corner).with("radius", Arg::length(radius.mm))
            }
            InputRefusal::IncludedAngleOutOfRange { angle } => {
                Phrase::new(key!("toolpath-included-angle-out-of-range")).with("angle", Arg::Angle(angle.to_degrees()))
            }
            InputRefusal::FaceLeadOutOfRange { angle } => {
                Phrase::new(key!("toolpath-face-lead-out-of-range")).with("angle", Arg::Angle(angle.to_degrees()))
            }
            InputRefusal::TipPastDiameter { tip, diameter } => {
                of(key!("toolpath-tip-past-diameter"), "tip", tip).with("diameter", Arg::length(diameter.mm))
            }
            InputRefusal::StepoverNotPositive { stepover } => {
                of(key!("toolpath-stepover-not-positive"), "stepover", stepover)
            }
            InputRefusal::StepoverPastRing { stepover, most } => {
                of(key!("toolpath-stepover-past-ring"), "stepover", stepover).with("most", Arg::length(most.mm))
            }
            InputRefusal::StepoverPastRow { stepover, most } => {
                of(key!("toolpath-stepover-past-row"), "stepover", stepover).with("most", Arg::length(most.mm))
            }
            InputRefusal::TabsOfNothing => Phrase::new(key!("toolpath-tabs-of-nothing")),
            InputRefusal::TabsPastDepth { height, depth } => {
                of(key!("toolpath-tabs-past-depth"), "height", height).with("depth", Arg::length(depth.mm))
            }
            InputRefusal::DeeperThanFlutes { depth, flute_length } => {
                of(key!("toolpath-deeper-than-flutes"), "depth", depth).with("length", Arg::length(flute_length.mm))
            }
            InputRefusal::StockPastTool { stock, radius } => {
                of(key!("toolpath-stock-past-tool"), "stock", stock).with("radius", Arg::length(radius.mm))
            }
            InputRefusal::FinishNotPositive { stock } => of(key!("toolpath-finish-not-positive"), "stock", stock),
            InputRefusal::FinishPastRing { stock, most } => {
                of(key!("toolpath-finish-past-ring"), "stock", stock).with("most", Arg::length(most.mm))
            }
            InputRefusal::SlotNarrowerThanTool { width, diameter } => {
                of(key!("toolpath-slot-narrower-than-tool"), "width", width).with("diameter", Arg::length(diameter.mm))
            }
            InputRefusal::WideSlotNeedsFlat => Phrase::new(key!("toolpath-wide-slot-needs-flat")),
            InputRefusal::OvercutBelowZero { overcut } => of(key!("toolpath-overcut-below-zero"), "overcut", overcut),
            InputRefusal::StepDownNotPositive { step } => of(key!("toolpath-step-down-not-positive"), "step", step),
            InputRefusal::LeadOutOfRange { size, most } => {
                of(key!("toolpath-lead-out-of-range"), "size", size).with("most", Arg::length(most.mm))
            }
            InputRefusal::Entry(cause) => cause.phrase(),
            InputRefusal::RunOutOutOfRange { run_out, most } => Phrase::new(key!("toolpath-run-out-out-of-range"))
                .with("size", Arg::length(run_out.mm))
                .with("most", Arg::length(most.mm)),
            InputRefusal::DwellZero => Phrase::new(key!("toolpath-dwell-zero")),
            InputRefusal::ClearanceBelowRetract { clearance, retract } => {
                Phrase::new(key!("toolpath-clearance-below-retract"))
                    .with("clearance", Arg::length(clearance))
                    .with("retract", Arg::length(retract))
            }
            InputRefusal::RetractNotAboveTop { retract, top } => Phrase::new(key!("toolpath-retract-not-above-top"))
                .with("retract", Arg::length(retract))
                .with("top", Arg::length(top)),
            InputRefusal::FeedAboveRetract { feed, retract } => Phrase::new(key!("toolpath-feed-above-retract"))
                .with("feed", Arg::length(feed))
                .with("retract", Arg::length(retract)),
            InputRefusal::FeedNotAboveTop { feed, top } => Phrase::new(key!("toolpath-feed-not-above-top"))
                .with("feed", Arg::length(feed))
                .with("top", Arg::length(top)),
            InputRefusal::BottomNotBelowTop { top, bottom } => Phrase::new(key!("toolpath-bottom-not-below-top"))
                .with("top", Arg::length(top))
                .with("bottom", Arg::length(bottom)),
            InputRefusal::TooManyPasses { depth, step } => {
                of(key!("toolpath-too-many-passes"), "depth", depth).with("step", Arg::length(step.mm))
            }
            InputRefusal::NoHoles => Phrase::new(key!("toolpath-no-holes")),
            InputRefusal::RetractNotAboveBottom { retract, bottom } => {
                Phrase::new(key!("toolpath-drill-retract-not-above-bottom"))
                    .with("retract", Arg::length(retract))
                    .with("bottom", Arg::length(bottom))
            }
            InputRefusal::StartBelowRetract { start, retract } => {
                Phrase::new(key!("toolpath-drill-start-below-retract"))
                    .with("start", Arg::length(start))
                    .with("retract", Arg::length(retract))
            }
            InputRefusal::StepoverPastTool { stepover, most } => {
                of(key!("toolpath-stepover-past-tool"), "stepover", stepover).with("most", Arg::length(most.mm))
            }
            InputRefusal::EngravedDepthNotPositive { depth } => {
                of(key!("toolpath-engraved-depth-not-positive"), "depth", depth)
            }
            InputRefusal::TaperOutOfRange { taper, ball } => {
                of(key!("toolpath-taper-out-of-range"), "ball", ball).with("taper", Arg::Angle(taper.to_degrees()))
            }
            InputRefusal::SlopesOutOfRange { from, to } => Phrase::new(key!("toolpath-slopes-out-of-range"))
                .with("from", Arg::Angle(from.to_degrees()))
                .with("to", Arg::Angle(to.to_degrees())),
            InputRefusal::ScallopOutOfRange { height, least, most } => {
                let said = of(key!("toolpath-scallop-out-of-range"), "height", height);
                said.with("least", Arg::length(least.mm)).with("most", Arg::length(most.mm))
            }
            InputRefusal::LeaveBelowZero { leave } => of(key!("toolpath-leave-below-zero"), "leave", leave),
            InputRefusal::PassesPastMost { most } => {
                Phrase::new(key!("toolpath-passes-past-most")).with("most", Arg::count(most))
            }
            InputRefusal::CornerOutOfRange { corner, least, most } => Phrase::new(key!("toolpath-corner-out-of-range"))
                .with("corner", Arg::Angle(corner.to_degrees()))
                .with("least", Arg::Angle(least.to_degrees()))
                .with("most", Arg::Angle(most.to_degrees())),
            InputRefusal::PeckNotPositive { peck } => of(key!("toolpath-peck-not-positive"), "peck", peck),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            InputRefusal::StepoverPastTool { .. }
            | InputRefusal::EngravedDepthNotPositive { .. }
            | InputRefusal::TaperOutOfRange { .. }
            | InputRefusal::SlopesOutOfRange { .. }
            | InputRefusal::ScallopOutOfRange { .. }
            | InputRefusal::LeaveBelowZero { .. }
            | InputRefusal::PassesPastMost { .. }
            | InputRefusal::CornerOutOfRange { .. }
            | InputRefusal::NotFinite
            | InputRefusal::FeedNotPositive { .. }
            | InputRefusal::SpeedNotPositive { .. }
            | InputRefusal::DiameterNotPositive { .. }
            | InputRefusal::NoFlutes
            | InputRefusal::BodyNotPositive { .. }
            | InputRefusal::ShorterThanFlutes { .. }
            | InputRefusal::FluteLengthNotPositive { .. }
            | InputRefusal::PresetTwice
            | InputRefusal::Preset { .. }
            | InputRefusal::HolderEmpty
            | InputRefusal::HolderTooManySteps { .. }
            | InputRefusal::HolderStepNotPositive { .. }
            | InputRefusal::ToolNumberZero
            | InputRefusal::ToolNumberPastMost { .. }
            | InputRefusal::StepDownNotPositive { .. }
            | InputRefusal::TipAngleOutOfRange { .. }
            | InputRefusal::NotEndMill
            | InputRefusal::NotTwistDrill
            | InputRefusal::NotCone
            | InputRefusal::NotHoleCutter
            | InputRefusal::NotThreadMill
            | InputRefusal::CycleNotOfCutter
            | InputRefusal::PitchOutOfRange { .. }
            | InputRefusal::NoRows
            | InputRefusal::AcrossOutOfCone { .. }
            | InputRefusal::PitchNotOfCutter { .. }
            | InputRefusal::ChamferNotPositive { .. }
            | InputRefusal::TipOffsetBelowZero { .. }
            | InputRefusal::CornerPastRadius { .. }
            | InputRefusal::IncludedAngleOutOfRange { .. }
            | InputRefusal::FaceLeadOutOfRange { .. }
            | InputRefusal::TipPastDiameter { .. }
            | InputRefusal::StepoverNotPositive { .. }
            | InputRefusal::StepoverPastRing { .. }
            | InputRefusal::StepoverPastRow { .. }
            | InputRefusal::DeeperThanFlutes { .. }
            | InputRefusal::TabsOfNothing
            | InputRefusal::TabsPastDepth { .. }
            | InputRefusal::StockPastTool { .. }
            | InputRefusal::FinishNotPositive { .. }
            | InputRefusal::FinishPastRing { .. }
            | InputRefusal::SlotNarrowerThanTool { .. }
            | InputRefusal::WideSlotNeedsFlat
            | InputRefusal::OvercutBelowZero { .. }
            | InputRefusal::LeadOutOfRange { .. }
            | InputRefusal::RunOutOutOfRange { .. }
            | InputRefusal::DwellZero
            | InputRefusal::ClearanceBelowRetract { .. }
            | InputRefusal::RetractNotAboveTop { .. }
            | InputRefusal::FeedAboveRetract { .. }
            | InputRefusal::FeedNotAboveTop { .. }
            | InputRefusal::BottomNotBelowTop { .. }
            | InputRefusal::TooManyPasses { .. }
            | InputRefusal::NoHoles
            | InputRefusal::RetractNotAboveBottom { .. }
            | InputRefusal::StartBelowRetract { .. }
            | InputRefusal::PeckNotPositive { .. } => Tone::Refusal,
            InputRefusal::Entry(cause) => cause.tone(),
        }
    }
}
