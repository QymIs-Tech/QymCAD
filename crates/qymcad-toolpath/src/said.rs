//! How the refusals of the toolpath are told to the person: a catalogue key per variant, its arguments and its tone,
//! every match exhaustive, so a new variant without words does not build.
//!
//! A refusal of what the person asked (a height, a size, a side) is a refusal; a move the strategy laid against the
//! language is an error, since the person did not cause it.

mod input;
mod over_surface;

use qymcad_math::Length;
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Said, Tone, key};

use crate::{
    BlockRefusal, CutterClass, CuttingRefusal, CuttingRemark, EntryRefusal, MaterialProblem, MotionShape, MoveKind,
    MoveRefusal, ProfileRefusal, ProgramRefusal, SurfaceRefusal,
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
            MoveRefusal::ZStillTwice => Phrase::new(key!("toolpath-move-z-still-twice")),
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
            | MoveRefusal::ZStillTwice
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
            ProfileRefusal::TooManyAside { most } => {
                Phrase::new(key!("toolpath-profile-too-many-aside")).with("most", Arg::count(most))
            }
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
            | ProfileRefusal::TooManyAside { .. }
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
            PocketRefusal::CompensationNeedsLead => Phrase::new(key!("toolpath-pocket-compensation-needs-lead")),
            PocketRefusal::CompensationWithRelief => Phrase::new(key!("toolpath-pocket-compensation-with-relief")),
            PocketRefusal::CompensationGouges { diameter } => {
                of(key!("toolpath-pocket-compensation-gouges"), "diameter", diameter)
            }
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
            | PocketRefusal::CompensationNeedsLead
            | PocketRefusal::CompensationWithRelief
            | PocketRefusal::CompensationGouges { .. }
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
            BoreRefusal::TooManyTurns { most } => {
                Phrase::new(key!("toolpath-bore-too-many-turns")).with("most", Arg::count(most))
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
            | BoreRefusal::TooManyRings { .. }
            | BoreRefusal::TooManyTurns { .. } => Tone::Refusal,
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
            ThreadRefusal::RodTooThin { minor, rod } => {
                of(key!("toolpath-thread-rod-too-thin"), "minor", minor).with("rod", Arg::length(rod.mm))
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
            | ThreadRefusal::RodTooThin { .. }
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
            SurfaceRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            SurfaceRefusal::LoopOpen | SurfaceRefusal::LoopNotLaid { .. } => Phrase::new(key!("toolpath-surface-loop")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SurfaceRefusal::NoTriangles
            | SurfaceRefusal::Stopped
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
