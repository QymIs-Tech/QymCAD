//! WHERE THE TOOL OF AN OPERATION IS TOUCHED OFF for its Z zero, chosen at its tool among its heights: as its setup
//! says, at the zero as set, on the faced floor, or on a face clicked in the view. The one job owned here: that choice
//! and the slot of the face put on a tool, read into the record, put back when an operation is reopened, taken again on
//! a part brought in anew, and what the operator is told to do for it.

use qymcad_cam::{
    CamOperation, CamRefusal, CamSection, OpZero, SetupId, TouchDoubt, TouchFace, TouchFault, TouchOff, ZeroIn,
};
use qymcad_doc::Refusal;
use qymcad_ops::FaceDrawn;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_pick::WantKind;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, Condition, ModeCase, ModeIs, ModeOutcome, OptionWords, Outcome, SectionRequest, Shown, SlotFill, SlotKey,
    SlotPut, SlotSpec, SlotValue, ToolSpec, ToolState,
};

use crate::card_fields::{Choosable, Offered};
use crate::chain::{ChainRead, PickedCopy, picked_copy};
use crate::kept::OwnSection;
use crate::laid::up_in_copy;
use crate::named::picks_in;
use crate::op_choice::OpChoice;
use crate::rim::plane_up;
use crate::section::told;
use crate::setup_stock::one_slot;
use crate::tool_parts::{slot_asks, slot_puts};

/// Where the tool of an operation is touched off, as it is chosen: the face itself stands in its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZeroChoice {
    /// As its setup says.
    AsSetup,
    /// At the zero as set.
    AsSet,
    /// On the faced floor.
    OnFaced,
    /// On a face clicked.
    OnFace,
}

/// THE Z ZERO OF AN OPERATION, its setup's until chosen.
pub(crate) const ZERO: OpChoice<ZeroChoice> = OpChoice {
    group: "op-zero",
    caption: key!("cam-op-zero"),
    all: &[
        Offered::new(ZeroChoice::AsSetup, Choosable { code: "as-setup", word: key!("cam-op-zero-as-setup") }),
        Offered::new(ZeroChoice::AsSet, Choosable { code: "as-set", word: key!("cam-zero-height-as-set") }),
        Offered::new(ZeroChoice::OnFaced, Choosable { code: "on-faced", word: key!("cam-zero-height-on-faced") }),
        Offered::new(ZeroChoice::OnFace, Choosable { code: "on-face", word: key!("cam-op-zero-on-face") }),
    ],
    usual: ZeroChoice::AsSetup,
};

/// The slot of the face a tool is touched off on.
const TOUCH_FACE: &str = "touch-face";

/// The slot of the face of a tool, shown while the face is asked for.
pub(crate) struct FaceAsked {
    slot: SlotSpec,
}

impl FaceAsked {
    /// What the slot asks for while it is asked and holds none.
    pub(crate) fn words(&self, state: &ToolState) -> Option<OptionWords> {
        slot_asks(&self.slot, state)
    }

    /// The face `state` holds, as the request carries it: none while another zero is chosen.
    pub(crate) fn picks(&self, state: &ToolState) -> Vec<SlotPut> {
        if self.slot.shown.holds(state) { slot_puts(state, &self.slot.key) } else { Vec::new() }
    }
}

/// No face is clicked yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NoFace;

impl Said for NoFace {
    fn phrase(&self) -> Phrase {
        Phrase::new(key!("cam-op-zero-ask"))
    }

    fn tone(&self) -> Tone {
        Tone::Info
    }
}

/// THE CHOICE AND THE SLOT OF THE FACE PUT ON `spec`, a tool that has its slots already: once its first slot holds
/// something and a face is chosen, a click names it, and until it is named the other slots take none.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_on(spec: &mut ToolSpec) -> Result<FaceAsked, KitFault> {
    spec.modes.push(ZERO.spec()?);
    let taken = spec.slots.first().map(|slot| Condition::Filled(slot.key.clone()));
    let asked = Condition::All(taken.into_iter().chain(std::iter::once(ZERO.is(ZeroChoice::OnFace)?)).collect());
    let slot = one_slot(TOUCH_FACE, key!("cam-op-zero-ask"), vec![WantKind::Face, WantKind::Laid], asked)?;
    if let Shown::When(waits) = &slot.picks {
        for other in &mut spec.slots {
            let quiet = Condition::Not(Box::new(waits.clone()));
            other.picks = match other.picks.clone() {
                Shown::Always => Shown::When(quiet),
                Shown::When(own) => Shown::When(Condition::All(vec![own, quiet])),
                Shown::ByCommand => Shown::ByCommand,
            };
        }
    }
    spec.slots.push(slot.clone());
    Ok(FaceAsked { slot })
}

/// The row of the choice in the box of the tool of `spec`.
pub(crate) fn row(spec: &ToolSpec) -> Option<BoxRow> {
    ZERO.row(spec)
}

/// `state` OF A FRESH TAKE of a tool, the zero the setup's: one of the last operation is never taken over unseen.
pub(crate) fn afresh(state: ToolState) -> ToolState {
    ZERO.put(state, ZeroChoice::AsSetup)
}

/// The choice as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> Option<ModeIs> {
    ZERO.chosen(state)
}

/// WHERE `request` ASKS THE TOOL OF AN OPERATION IN `setup` TOUCHED OFF.
///
/// # Errors
///
/// A face is chosen and none is clicked, or the one clicked cannot be touched by a tool set down along the Z of the
/// setup.
pub(crate) fn asked(request: &SectionRequest, read: ChainRead<'_>, setup: SetupId) -> Result<OpZero, Refusal> {
    match ZERO.asked(request) {
        ZeroChoice::AsSetup => Ok(OpZero::AsSetup),
        ZeroChoice::AsSet => Ok(OpZero::AsSet),
        ZeroChoice::OnFaced => Ok(OpZero::OnFaced),
        ZeroChoice::OnFace => {
            let picks = picks_in(request, TOUCH_FACE);
            if picks.is_empty() {
                return Err(told(&NoFace));
            }
            touch_face(&picks, read, setup).map(OpZero::OnFace)
        }
    }
}

/// The face `picks` name, touched in `setup`.
fn touch_face(picks: &[SlotValue], read: ChainRead<'_>, setup: SetupId) -> Result<TouchFace, Refusal> {
    let not_level = || told(&CamRefusal::TouchFace { fault: TouchFault::NotUp });
    let PickedCopy { picked, imported, drawn, .. } = picked_copy(picks, read)?;
    let face = *picked.faces.first().ok_or_else(not_level)?;
    let up = up_in_copy(imported.placed, read.section.side_of(setup));
    let shape = FaceDrawn { built: &drawn.built, lines: &drawn.lines, face };
    let plane = plane_up(shape, up).ok_or_else(not_level)?;
    Ok(TouchFace { part: picked.part, imports: imported.imports, face, plane })
}

/// `state` WITH THE ZERO OF `op` CHOSEN, its face back in the slot.
pub(crate) fn reopened(state: ToolState, op: &CamOperation, own: &OwnSection) -> ToolState {
    let choice = match op.zero {
        OpZero::AsSetup => ZeroChoice::AsSetup,
        OpZero::AsSet => ZeroChoice::AsSet,
        OpZero::OnFaced => ZeroChoice::OnFaced,
        OpZero::OnFace(_) => ZeroChoice::OnFace,
    };
    let mut state = ZERO.put(state, choice);
    if let (Some(face), Ok(slot)) = (op.zero.face(), SlotKey::new(TOUCH_FACE)) {
        state.slots.insert(slot, SlotFill::of(vec![crate::taken::face_pick(own, face.part, face.face)]));
    }
    state
}

/// THE ZERO `zero` OF AN OPERATION OF `setup` TAKEN AGAIN on the copy its part holds now, its face found there by its
/// name and where it stood; any other zero as it is.
///
/// # Errors
///
/// The copy not drawn, the face found nowhere on it, or no longer looking at the spindle.
pub(crate) fn again(zero: OpZero, setup: SetupId, read: ChainRead<'_>) -> Result<OpZero, Refusal> {
    let Some(face) = zero.face() else { return Ok(zero) };
    let now = crate::carry::face_now(read, face)?;
    touch_face(&[crate::taken::face_pick(read.own, face.part, now)], read, setup).map(OpZero::OnFace)
}

/// WHAT IS SAID OF THE FACE the tool of `at` is touched off on where it may not be there to touch.
pub(crate) fn doubted(section: &CamSection, at: ZeroIn) -> Option<Phrase> {
    section.touch_doubted(at).map(doubt_words)
}

/// The words of `doubt`.
pub(crate) fn doubt_words(doubt: TouchDoubt) -> Phrase {
    match doubt {
        TouchDoubt::Covered => Phrase::new(key!("cam-touch-face-covered")),
        TouchDoubt::CutAway => Phrase::new(key!("cam-touch-face-cut-away")),
    }
}

/// WHAT THE PROGRAM TELLS THE OPERATOR to do for the Z zero before the change of the tool; `None` for nothing but the
/// zero as set.
pub(crate) fn told_before(touch: TouchOff) -> Option<Phrase> {
    match touch {
        TouchOff::AsSet => None,
        TouchOff::SetBack { faced: None } => Some(Phrase::new(key!("cam-touch-set-back"))),
        TouchOff::SetBack { faced: Some(level) } => Some(at_level(key!("cam-touch-set-back-faced"), level)),
        TouchOff::OnFaced => Some(Phrase::new(key!("cam-touch-on-faced"))),
        TouchOff::OnFace { level } => Some(at_level(key!("cam-touch-on-face"), level)),
    }
}

/// THE SAME ON THE SETUP SHEET, said of the operation of the number `number`.
pub(crate) fn told_on_sheet(touch: TouchOff, number: u32) -> Option<Phrase> {
    let of = |key| Phrase::new(key).with("number", Arg::count(number));
    match touch {
        TouchOff::AsSet => None,
        TouchOff::SetBack { faced: None } => Some(of(key!("cam-sheet-touch-set-back"))),
        TouchOff::SetBack { faced: Some(level) } => {
            Some(of(key!("cam-sheet-touch-set-back-faced")).with("level", Arg::length(level)))
        }
        TouchOff::OnFaced => Some(of(key!("cam-sheet-touch-on-faced"))),
        TouchOff::OnFace { level } => Some(of(key!("cam-sheet-touch-on-face")).with("level", Arg::length(level))),
    }
}

/// The words of `key` with the level they name.
fn at_level(key: qymcad_phrase::Key, level: f64) -> Phrase {
    Phrase::new(key).with("level", Arg::length(level))
}

/// The choice of a face, as the contract of a tool makes it.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn on_face_mode() -> Result<ModeIs, KitFault> {
    Ok(ModeIs { group: qymcad_tool::ModeKey::new(ZERO.group)?, choice: ZERO.key_of(ZeroChoice::OnFace)? })
}

/// What the contract of a tool chooses here, each but a face - which waits for its click - making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    let face = ZERO.key_of(ZeroChoice::OnFace)?;
    let mut cases = ZERO.cases(made)?;
    for case in cases.iter_mut().filter(|case| case.mode.choice == face) {
        let waits = qymcad_tool::RefusalKind::Said(qymcad_tool::kit::builtin(key!("cam-op-zero-ask")));
        case.outcome = ModeOutcome::Refuses(waits);
    }
    Ok(cases)
}
