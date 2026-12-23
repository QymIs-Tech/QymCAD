//! How the refusals of the toolpath are told to the person: a catalogue key per variant, its arguments and its tone,
//! every match exhaustive, so a new variant without words does not build.
//!
//! A refusal of what the person asked (a height, a size, a side) is a refusal; a move the strategy laid against the
//! language is an error, since the person did not cause it.

mod over_surface;

use qymcad_math::Length;
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Said, Tone, key};

use crate::{
    BlockRefusal, CutterClass, CuttingRefusal, CuttingRemark, EntryRefusal, InputRefusal, MaterialProblem, MotionShape,
    MoveKind, MoveRefusal, ProfileRefusal, ProgramRefusal, SurfaceRefusal,
};

impl Said for BlockRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            BlockRefusal::NoBox => Phrase::new(key!("toolpath-block-no-box")),
            BlockRefusal::NoCell => Phrase::new(key!("toolpath-block-no-cell")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            BlockRefusal::NoBox => Tone::Refusal,
            BlockRefusal::NoCell => Tone::Error,
        }
    }
}

/// The refusal `key` that names one length, as `name`.
fn of(key: Key, name: &'static str, length: Length) -> Phrase {
    Phrase::new(key).with(name, Arg::length(length.mm))
}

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

impl Said for EntryRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            EntryRefusal::SlopeOutOfRange { slope, least, most } => Phrase::new(key!("toolpath-slope-out-of-range"))
                .with("slope", Arg::Angle(slope.to_degrees()))
                .with("least", Arg::Angle(least.to_degrees()))
                .with("most", Arg::Angle(most.to_degrees())),
            EntryRefusal::HelixOutOfRange { radius, least, most } => Phrase::new(key!("toolpath-helix-out-of-range"))
                .with("radius", Arg::length(radius.mm))
                .with("least", Arg::length(least.mm))
                .with("most", Arg::length(most.mm)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            EntryRefusal::SlopeOutOfRange { .. } | EntryRefusal::HelixOutOfRange { .. } => Tone::Refusal,
        }
    }
}

/// The name of a kind of move, as a phrase to nest in a message.
fn kind_phrase(kind: MoveKind) -> Arg {
    let phrase = match kind {
        MoveKind::Rapid => Phrase::new(key!("toolpath-kind-rapid")),
        MoveKind::Cut => Phrase::new(key!("toolpath-kind-cut")),
        MoveKind::Plunge => Phrase::new(key!("toolpath-kind-plunge")),
        MoveKind::Ramp => Phrase::new(key!("toolpath-kind-ramp")),
        MoveKind::LeadIn => Phrase::new(key!("toolpath-kind-lead-in")),
        MoveKind::LeadOut => Phrase::new(key!("toolpath-kind-lead-out")),
        MoveKind::Retract => Phrase::new(key!("toolpath-kind-retract")),
    };
    Arg::Phrase(Box::new(phrase))
}

/// The name of a shape of motion, as a phrase to nest in a message.
fn motion_phrase(motion: MotionShape) -> Arg {
    let phrase = match motion {
        MotionShape::Rapid => Phrase::new(key!("toolpath-motion-rapid")),
        MotionShape::Line => Phrase::new(key!("toolpath-motion-line")),
        MotionShape::Arc => Phrase::new(key!("toolpath-motion-arc")),
    };
    Arg::Phrase(Box::new(phrase))
}

impl Said for MoveRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            MoveRefusal::NotFinite => Phrase::new(key!("toolpath-move-not-finite")),
            MoveRefusal::KindAndMotion { kind, motion } => Phrase::new(key!("toolpath-move-kind-and-motion"))
                .with("kind", kind_phrase(kind))
                .with("motion", motion_phrase(motion)),
            MoveRefusal::FedFromNowhere { kind } => {
                Phrase::new(key!("toolpath-move-fed-from-nowhere")).with("kind", kind_phrase(kind))
            }
            MoveRefusal::WholeTurn => Phrase::new(key!("toolpath-move-whole-turn")),
            MoveRefusal::CompensationOffStraight { kind } => {
                Phrase::new(key!("toolpath-move-compensation-off-straight")).with("kind", kind_phrase(kind))
            }
            MoveRefusal::RapidCompensated => Phrase::new(key!("toolpath-move-rapid-compensated")),
            MoveRefusal::CompensationTwice => Phrase::new(key!("toolpath-move-compensation-twice")),
            MoveRefusal::CompensationNotOn => Phrase::new(key!("toolpath-move-compensation-not-on")),
            MoveRefusal::ToldOffSpan => Phrase::new(key!("toolpath-move-told-off-span")),
            MoveRefusal::ArcEndsOffCircle { start, end } => Phrase::new(key!("toolpath-move-arc-off-circle"))
                .with("start", Arg::length(start.mm))
                .with("end", Arg::length(end.mm)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MoveRefusal::NotFinite
            | MoveRefusal::KindAndMotion { .. }
            | MoveRefusal::FedFromNowhere { .. }
            | MoveRefusal::WholeTurn
            | MoveRefusal::ArcEndsOffCircle { .. }
            | MoveRefusal::CompensationOffStraight { .. }
            | MoveRefusal::RapidCompensated
            | MoveRefusal::CompensationTwice
            | MoveRefusal::CompensationNotOn
            | MoveRefusal::ToldOffSpan => Tone::Error,
        }
    }
}

impl Said for ProgramRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            ProgramRefusal::NoTool => Phrase::new(key!("toolpath-program-no-tool")),
            ProgramRefusal::SpindleOff => Phrase::new(key!("toolpath-program-spindle-off")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ProgramRefusal::NoTool | ProgramRefusal::SpindleOff => Tone::Refusal,
        }
    }
}

impl Said for ProfileRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            ProfileRefusal::NoChains => Phrase::new(key!("toolpath-profile-no-chains")),
            ProfileRefusal::SideOfOpenChain { chain } => {
                Phrase::new(key!("toolpath-profile-side-of-open-chain")).with("chain", Arg::place(chain))
            }
            ProfileRefusal::ToolTooBig { chain, diameter } => Phrase::new(key!("toolpath-profile-tool-too-big"))
                .with("chain", Arg::place(chain))
                .with("diameter", Arg::length(diameter.mm)),
            ProfileRefusal::Offset { cause, .. } => cause.phrase(),
            ProfileRefusal::StockOnCentreline { stock } => {
                of(key!("toolpath-profile-stock-on-centreline"), "stock", stock)
            }
            ProfileRefusal::LeadOnCentreline => Phrase::new(key!("toolpath-profile-lead-on-centreline")),
            ProfileRefusal::LeadHitsPart { chain } => {
                Phrase::new(key!("toolpath-profile-lead-hits-part")).with("chain", Arg::place(chain))
            }
            ProfileRefusal::HelixOnCentreline => Phrase::new(key!("toolpath-profile-helix-on-centreline")),
            ProfileRefusal::HelixHitsPart { chain, radius } => Phrase::new(key!("toolpath-profile-helix-hits-part"))
                .with("chain", Arg::place(chain))
                .with("radius", Arg::length(radius.mm)),
            ProfileRefusal::TabsTooMany { .. } => Phrase::new(key!("toolpath-profile-tabs-too-many")),
            ProfileRefusal::PieceNotLaid { chain } => {
                Phrase::new(key!("toolpath-profile-piece-not-laid")).with("chain", Arg::place(chain))
            }
            ProfileRefusal::Input(cause) => cause.phrase(),
            ProfileRefusal::Move(cause) => cause.phrase(),
            ProfileRefusal::CompensationOnCentreline => {
                Phrase::new(key!("toolpath-profile-compensation-on-centreline"))
            }
            ProfileRefusal::CompensationNeedsLead => Phrase::new(key!("toolpath-profile-compensation-needs-lead")),
            ProfileRefusal::CompensationWithRelief => Phrase::new(key!("toolpath-profile-compensation-with-relief")),
            ProfileRefusal::CompensationWithTabs => Phrase::new(key!("toolpath-profile-compensation-with-tabs")),
            ProfileRefusal::CompensationGouges { chain, diameter } => {
                Phrase::new(key!("toolpath-profile-compensation-gouges"))
                    .with("chain", Arg::place(chain))
                    .with("diameter", Arg::length(diameter.mm))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ProfileRefusal::NoChains
            | ProfileRefusal::SideOfOpenChain { .. }
            | ProfileRefusal::ToolTooBig { .. }
            | ProfileRefusal::StockOnCentreline { .. }
            | ProfileRefusal::LeadOnCentreline
            | ProfileRefusal::LeadHitsPart { .. }
            | ProfileRefusal::HelixOnCentreline
            | ProfileRefusal::HelixHitsPart { .. }
            | ProfileRefusal::TabsTooMany { .. }
            | ProfileRefusal::CompensationOnCentreline
            | ProfileRefusal::CompensationNeedsLead
            | ProfileRefusal::CompensationWithRelief
            | ProfileRefusal::CompensationWithTabs
            | ProfileRefusal::CompensationGouges { .. } => Tone::Refusal,
            ProfileRefusal::PieceNotLaid { .. } | ProfileRefusal::Offset { .. } => Tone::Error,
            ProfileRefusal::Input(cause) => cause.tone(),
            ProfileRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for crate::PocketRefusal {
    fn phrase(&self) -> Phrase {
        use crate::PocketRefusal;
        match *self {
            PocketRefusal::NoRegions => Phrase::new(key!("toolpath-pocket-no-regions")),
            PocketRefusal::HelixTooWide { radius } => of(key!("toolpath-pocket-helix-too-wide"), "radius", radius),
            PocketRefusal::ToolTooBig { diameter } => of(key!("toolpath-pocket-tool-too-big"), "diameter", diameter),
            PocketRefusal::LeadHitsWall => Phrase::new(key!("toolpath-pocket-lead-hits-wall")),
            PocketRefusal::TooManyRings { most } => {
                Phrase::new(key!("toolpath-pocket-too-many-rings")).with("most", Arg::count(most))
            }
            PocketRefusal::NoRoomToEnter { radius } => of(key!("toolpath-pocket-no-room-to-enter"), "radius", radius),
            PocketRefusal::TooManySteps { most } => {
                Phrase::new(key!("toolpath-pocket-too-many-steps")).with("most", Arg::count(most))
            }
            PocketRefusal::Input(cause) => cause.phrase(),
            PocketRefusal::Offset(cause) => cause.phrase(),
            PocketRefusal::PieceNotLaid => Phrase::new(key!("toolpath-pocket-piece-not-laid")),
            PocketRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        use crate::PocketRefusal;
        match self {
            PocketRefusal::NoRegions
            | PocketRefusal::ToolTooBig { .. }
            | PocketRefusal::HelixTooWide { .. }
            | PocketRefusal::LeadHitsWall
            | PocketRefusal::TooManyRings { .. }
            | PocketRefusal::NoRoomToEnter { .. }
            | PocketRefusal::TooManySteps { .. } => Tone::Refusal,
            PocketRefusal::Offset(_) | PocketRefusal::PieceNotLaid => Tone::Error,
            PocketRefusal::Input(cause) => cause.tone(),
            PocketRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for crate::CarveRefusal {
    fn phrase(&self) -> Phrase {
        use crate::CarveRefusal;
        match *self {
            CarveRefusal::NoRegions => Phrase::new(key!("toolpath-carve-no-regions")),
            CarveRefusal::TooManyPlaces { most } => {
                Phrase::new(key!("toolpath-carve-too-many-places")).with("most", Arg::count(most))
            }
            CarveRefusal::FloorTooWide { most } => {
                Phrase::new(key!("toolpath-carve-floor-too-wide")).with("most", Arg::count(most))
            }
            CarveRefusal::Input(cause) => cause.phrase(),
            CarveRefusal::Laid(cause) => cause.phrase(),
            CarveRefusal::Offset(cause) => cause.phrase(),
            CarveRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        use crate::CarveRefusal;
        match self {
            CarveRefusal::NoRegions | CarveRefusal::TooManyPlaces { .. } | CarveRefusal::FloorTooWide { .. } => {
                Tone::Refusal
            }
            CarveRefusal::Laid(_) | CarveRefusal::Offset(_) => Tone::Error,
            CarveRefusal::Input(cause) => cause.tone(),
            CarveRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for crate::FaceRefusal {
    fn phrase(&self) -> Phrase {
        use crate::FaceRefusal;
        match *self {
            FaceRefusal::TooManyRows { most } => {
                Phrase::new(key!("toolpath-face-too-many-rows")).with("most", Arg::count(most))
            }
            FaceRefusal::Input(cause) => cause.phrase(),
            FaceRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        use crate::FaceRefusal;
        match self {
            FaceRefusal::TooManyRows { .. } => Tone::Refusal,
            FaceRefusal::Input(cause) => cause.tone(),
            FaceRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for CuttingRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            CuttingRefusal::Cutter(refusal) => refusal.phrase(),
            CuttingRefusal::Material(problem) => problem.phrase(),
            CuttingRefusal::NoCuttingData { class } => {
                Phrase::new(key!("toolpath-no-cutting-data")).with("class", Arg::Phrase(Box::new(class_word(class))))
            }
            CuttingRefusal::NoSpindleMax => Phrase::new(key!("toolpath-no-spindle-max")),
            CuttingRefusal::NotPositive => Phrase::new(key!("toolpath-rates-not-positive")),
            CuttingRefusal::TapPastFeed { pitch, most } => Phrase::new(key!("toolpath-tap-past-feed"))
                .with("pitch", Arg::length(pitch.mm))
                .with("feed", Arg::Number(Measure { value: most, precision: Precision::Whole })),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CuttingRefusal::Cutter(refusal) => refusal.tone(),
            CuttingRefusal::Material(problem) => problem.tone(),
            CuttingRefusal::NoCuttingData { .. }
            | CuttingRefusal::NoSpindleMax
            | CuttingRefusal::NotPositive
            | CuttingRefusal::TapPastFeed { .. } => Tone::Refusal,
        }
    }
}

impl Said for MaterialProblem {
    fn phrase(&self) -> Phrase {
        let of = |key, class| Phrase::new(key).with("class", Arg::Phrase(Box::new(class_word(class))));
        match *self {
            MaterialProblem::NoCutting => Phrase::new(key!("toolpath-material-no-cutting")),
            MaterialProblem::Table { class } => of(key!("toolpath-material-table"), class),
            MaterialProblem::Spindle { class } => of(key!("toolpath-material-spindle"), class),
            MaterialProblem::Plunge { class } => of(key!("toolpath-material-plunge"), class),
            MaterialProblem::Twice { class } => of(key!("toolpath-material-twice"), class),
            MaterialProblem::NoSource { class } => of(key!("toolpath-material-no-source"), class),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MaterialProblem::NoCutting
            | MaterialProblem::Table { .. }
            | MaterialProblem::Spindle { .. }
            | MaterialProblem::Plunge { .. }
            | MaterialProblem::Twice { .. }
            | MaterialProblem::NoSource { .. } => Tone::Refusal,
        }
    }
}

impl Said for CuttingRemark {
    fn phrase(&self) -> Phrase {
        let turns = |key, asked: f64, held: f64| {
            let whole = |value| Arg::Number(Measure { value, precision: Precision::Whole });
            Phrase::new(key).with("asked", whole(asked)).with("held", whole(held))
        };
        match *self {
            CuttingRemark::FromPreset => Phrase::new(key!("toolpath-remark-from-preset")),
            CuttingRemark::SpindleHeld { asked, held } => turns(key!("toolpath-remark-spindle-held"), asked, held),
            CuttingRemark::SpindleTooFast { asked, held } => turns(key!("toolpath-remark-too-fast"), asked, held),
            CuttingRemark::SpindleAssumed { asked, held } => {
                turns(key!("toolpath-remark-spindle-assumed"), asked, held)
            }
            CuttingRemark::FeedHeld { asked, held } => turns(key!("toolpath-remark-feed-held"), asked, held),
            CuttingRemark::ChipTooThin { chip, low } => Phrase::new(key!("toolpath-remark-chip-thin"))
                .with("chip", Arg::length(chip))
                .with("low", Arg::length(low)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CuttingRemark::FromPreset | CuttingRemark::SpindleHeld { .. } | CuttingRemark::FeedHeld { .. } => {
                Tone::Info
            }
            CuttingRemark::SpindleTooFast { .. }
            | CuttingRemark::SpindleAssumed { .. }
            | CuttingRemark::ChipTooThin { .. } => Tone::Warning,
        }
    }
}

/// THE WORD OF A CLASS OF CUTTERS.
#[must_use]
pub fn class_word(class: CutterClass) -> Phrase {
    Phrase::new(class_key(class))
}

/// THE KEY OF THE WORD OF A CLASS OF CUTTERS, for a table of choices built at compile time.
#[must_use]
pub const fn class_key(class: CutterClass) -> Key {
    match class {
        CutterClass::EndMill => key!("toolpath-class-end-mill"),
        CutterClass::SingleFlute => key!("toolpath-class-single-flute"),
        CutterClass::Compression => key!("toolpath-class-compression"),
        CutterClass::Ball => key!("toolpath-class-ball"),
        CutterClass::Cone => key!("toolpath-class-cone"),
        CutterClass::Drill => key!("toolpath-class-drill"),
        CutterClass::Tap => key!("toolpath-class-tap"),
        CutterClass::Reamer => key!("toolpath-class-reamer"),
        CutterClass::ThreadMill => key!("toolpath-class-thread-mill"),
    }
}

impl Said for crate::BoreRefusal {
    fn phrase(&self) -> Phrase {
        use crate::BoreRefusal;
        match *self {
            BoreRefusal::NoHoles => Phrase::new(key!("toolpath-bore-no-holes")),
            BoreRefusal::ToolNotNarrower { tool, hole } => {
                of(key!("toolpath-bore-tool-not-narrower"), "tool", tool).with("hole", Arg::length(hole.mm))
            }
            BoreRefusal::CoreStands { hole } => of(key!("toolpath-bore-core-stands"), "hole", hole),
            BoreRefusal::TooSteep { pitch, radius } => {
                of(key!("toolpath-bore-too-steep"), "pitch", pitch).with("radius", Arg::length(radius.mm))
            }
            BoreRefusal::TooManyRings { most } => {
                Phrase::new(key!("toolpath-bore-too-many-rings")).with("most", Arg::count(most))
            }
            BoreRefusal::Input(cause) => cause.phrase(),
            BoreRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        use crate::BoreRefusal;
        match self {
            BoreRefusal::NoHoles
            | BoreRefusal::ToolNotNarrower { .. }
            | BoreRefusal::CoreStands { .. }
            | BoreRefusal::TooSteep { .. }
            | BoreRefusal::TooManyRings { .. } => Tone::Refusal,
            BoreRefusal::Input(cause) => cause.tone(),
            BoreRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for crate::ThreadRefusal {
    fn phrase(&self) -> Phrase {
        use crate::ThreadRefusal;
        match *self {
            ThreadRefusal::NoThreads => Phrase::new(key!("toolpath-thread-no-threads")),
            ThreadRefusal::CutterTooWide { cutter, hole } => {
                of(key!("toolpath-thread-cutter-too-wide"), "cutter", cutter).with("hole", Arg::length(hole.mm))
            }
            ThreadRefusal::NoDepth { major, hole } => {
                of(key!("toolpath-thread-no-depth"), "major", major).with("hole", Arg::length(hole.mm))
            }
            ThreadRefusal::TipFillsHole { tip, depth } => {
                of(key!("toolpath-thread-tip-fills-hole"), "tip", tip).with("depth", Arg::length(depth.mm))
            }
            ThreadRefusal::PassesOutOfRange { passes, most } => {
                Phrase::new(key!("toolpath-thread-passes-out-of-range"))
                    .with("passes", Arg::count(passes))
                    .with("most", Arg::count(most))
            }
            ThreadRefusal::TooManyTurns { most } => {
                Phrase::new(key!("toolpath-thread-too-many-turns")).with("most", Arg::count(most))
            }
            ThreadRefusal::Input(cause) => cause.phrase(),
            ThreadRefusal::Move(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        use crate::ThreadRefusal;
        match self {
            ThreadRefusal::NoThreads
            | ThreadRefusal::TipFillsHole { .. }
            | ThreadRefusal::CutterTooWide { .. }
            | ThreadRefusal::NoDepth { .. }
            | ThreadRefusal::PassesOutOfRange { .. }
            | ThreadRefusal::TooManyTurns { .. } => Tone::Refusal,
            ThreadRefusal::Input(cause) => cause.tone(),
            ThreadRefusal::Move(cause) => cause.tone(),
        }
    }
}

impl Said for SurfaceRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            SurfaceRefusal::NoTriangles => Phrase::new(key!("toolpath-surface-no-triangles")),
            SurfaceRefusal::NotFinite { triangle } => {
                Phrase::new(key!("toolpath-surface-not-finite")).with("triangle", Arg::place(triangle))
            }
            SurfaceRefusal::NoCutter => Phrase::new(key!("toolpath-surface-no-cutter")),
            SurfaceRefusal::NoTolerance => Phrase::new(key!("toolpath-surface-no-tolerance")),
            SurfaceRefusal::NoBox => Phrase::new(key!("toolpath-surface-no-box")),
            SurfaceRefusal::TooFine { tolerance } => of(key!("toolpath-surface-too-fine"), "tolerance", tolerance),
            SurfaceRefusal::LoopOpen | SurfaceRefusal::LoopNotLaid { .. } => Phrase::new(key!("toolpath-surface-loop")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SurfaceRefusal::NoTriangles
            | SurfaceRefusal::NoCutter
            | SurfaceRefusal::NoTolerance
            | SurfaceRefusal::NoBox
            | SurfaceRefusal::TooFine { .. } => Tone::Refusal,
            SurfaceRefusal::NotFinite { .. } | SurfaceRefusal::LoopOpen | SurfaceRefusal::LoopNotLaid { .. } => {
                Tone::Error
            }
        }
    }
}
