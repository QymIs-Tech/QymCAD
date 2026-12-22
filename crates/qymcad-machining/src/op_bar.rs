//! THE GROUPS OF THE BAR EVERY OPERATION HAS: its tool ([`crate::tools`]), its setup ([`crate::op_setup`]), its
//! coolant ([`crate::op_coolant`]), the turn of its spindle ([`crate::op_spindle`]) and where its tool is touched off
//! for the Z zero ([`crate::op_zero`]). The one job owned here: those put on the bar of a tool of an operation, listed
//! live, read into its request and set when an operation is reopened - written once for the cuts, the drilling and the
//! engraving.

use qymcad_cam::{AskedAt, Before, CamOperation, CamSection, OperationDraft, OperationId};
use qymcad_notice::Notice;
use qymcad_phrase::Tone;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    Aim, Derived, FieldKey, ModeCase, ModeIs, ModeKey, Outcome, SequenceCase, SequenceOutcome, SlotPut, ToolRead,
    ToolSpec, ToolState,
};
use qymcad_toolpath::{CutterUse, SpindleTurn};

use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::named::reopened;
use crate::op_choice::OpChoice;
use crate::op_coolant::COOLANT;
use crate::op_setup::SetupChoice;
use crate::op_spindle::SPINDLE_TURN;
use crate::op_zero::FaceAsked;
use crate::tools::{ToolsOffered, live, table_key, with_tool_group};

/// An operation in hand and the machine of the setup it goes into.
#[derive(Clone, Copy)]
pub(crate) struct Going<'a> {
    /// The operation.
    pub(crate) op: &'a OperationDraft,
    /// Its setup and the machine of it.
    pub(crate) kit: KitAt<'a>,
}

/// What the contract of a tool of an operation clicks to have its tool touched off on a face.
pub(crate) struct TwoClicks {
    /// The document, where it is not the contract's own.
    pub(crate) fixture: Option<&'static str>,
    /// The geometry of the operation.
    pub(crate) first: Aim,
    /// The level face touched.
    pub(crate) touched: Aim,
}

/// The groups of the bar of a tool of an operation.
pub(crate) struct OpBar {
    tool: ModeKey,
    setup: SetupChoice,
    job: CutterUse,
    /// The face the tool is touched off on, while it is asked for.
    touched: FaceAsked,
}

impl OpBar {
    /// The setup, the tool, the coolant, the turn and the Z zero put on the bar of `spec` of an operation asking the job `job` of its tool,
    /// the field `diameter` shown only while the fresh tool of the diameter typed is chosen.
    ///
    /// # Errors
    ///
    /// A code of a group is no code.
    pub(crate) fn put_on(spec: &mut ToolSpec, diameter: &FieldKey, job: CutterUse) -> Result<OpBar, KitFault> {
        let setup = SetupChoice::new()?;
        spec.modes.push(setup.spec()?);
        let tool = with_tool_group(spec, diameter)?;
        spec.modes.push(COOLANT.spec()?);
        if turn_offered(job).is_some() {
            spec.modes.push(crate::op_spindle::spec()?);
        }
        let touched = crate::op_zero::put_on(spec)?;
        Ok(OpBar { tool, setup, job, touched })
    }

    /// `derived` with the live lists of the tool and the setup, read off the section `own`; none while it does not
    /// read.
    pub(crate) fn listed(&self, derived: Derived, state: &ToolState, read: &ToolRead<'_>, own: &OwnSection) -> Derived {
        let Ok(section) = own.held_in(read.doc) else { return derived };
        let offered = ToolsOffered { section: &section, shelves: read.shelves, job: self.job };
        let tools = live(&self.tool, offered, state.choice(&self.tool));
        let mut derived = Derived { choices: vec![tools, self.setup.live(&section, state)], ..derived };
        derived.words.extend(self.touched.words(state));
        self.setup.stood(derived, state, read, own)
    }

    /// `state` OF A FRESH TAKE of the tool: what is never taken over from the last operation unseen set as usual.
    pub(crate) fn afresh(state: ToolState) -> ToolState {
        crate::op_zero::afresh(state)
    }

    /// What is picked for the bar beside the geometry of the operation, as a request carries it.
    pub(crate) fn picks(&self, state: &ToolState) -> Vec<SlotPut> {
        self.touched.picks(state)
    }

    /// What every preview of the operation `op` starts from: the setup it goes into ([`SetupChoice::shown_in`]), and
    /// the word of the operation before it that lets go of what it cuts ([`crate::let_go::said`]).
    pub(crate) fn shown_in(&self, state: &ToolState, section: &CamSection, goes: Going<'_>) -> Derived {
        let Going { op, kit } = goes;
        let mut derived = self.setup.shown_in(state, section, kit);
        let at = AskedAt { asked: op, id: reopened::<OperationId>(state.editing).map(|named| named.id) };
        let doubted = crate::op_zero::doubted(section, op.zero_in(at.id.map_or(Before::End, Before::Op)));
        derived.says.extend(doubted.map(|phrase| Notice { tone: Tone::Warning, phrase }));
        let by = section.lets_go_before(at);
        derived.says.extend(by.and_then(|by| crate::let_go::said(section, by)));
        derived
    }

    /// WHAT THE CONTRACT OF A TOOL OF AN OPERATION ASKING `job` CHOOSES on its bar: every coolant, every turn of
    /// the spindle where the bar offers it ([`turn_offered`]) and every Z zero, each making what `made` says but the
    /// zero on a face, which waits for its click ([`OpBar::sequences`]).
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    pub(crate) fn cases(made: &Outcome, job: CutterUse) -> Result<Vec<ModeCase>, KitFault> {
        let turns = turn_offered(job).map(|turn| turn.cases(made)).transpose()?.unwrap_or_default();
        Ok([COOLANT.cases(made)?, turns, crate::op_zero::cases(made)?].concat())
    }

    /// THE SECOND CLICKS OF THE CONTRACT OF A TOOL: its geometry clicked by `clicks.first`, then the level face
    /// `clicks.touched` its tool is touched off on, making what `made` says.
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    pub(crate) fn sequences(made: &Outcome, clicks: TwoClicks) -> Result<Vec<SequenceCase>, KitFault> {
        let TwoClicks { fixture, first, touched } = clicks;
        Ok(vec![SequenceCase {
            fixture: fixture.map(qymcad_tool::kit::fixture).transpose()?,
            mode: Some(crate::op_zero::on_face_mode()?),
            switch: None,
            clicks: vec![first, touched],
            outcome: SequenceOutcome::Builds(made.clone()),
        }])
    }

    /// What is chosen on the bar, as a request carries it.
    pub(crate) fn asked(&self, state: &ToolState) -> impl Iterator<Item = ModeIs> {
        state
            .chosen(&self.tool)
            .into_iter()
            .chain(self.setup.asked(state))
            .chain(COOLANT.chosen(state))
            .chain(turn_offered(self.job).and_then(|turn| turn.chosen(state)))
            .chain(crate::op_zero::chosen(state))
    }

    /// `state` WITH THE TOOL, THE SETUP, THE COOLANT AND THE TURN OF `op` CHOSEN: what its reopening opens on.
    pub(crate) fn reopened(&self, mut state: ToolState, op: &CamOperation, own: &OwnSection) -> ToolState {
        if let Some(key) = table_key(op.tool) {
            state.modes.insert(self.tool.clone(), key);
        }
        let state = COOLANT.put(state, op.coolant);
        let state = match turn_offered(self.job) {
            Some(turn) => turn.put(state, op.turn),
            None => state,
        };
        self.setup.put(crate::op_zero::reopened(state, op, own), op.setup)
    }
}

/// THE TURN OF THE SPINDLE THE BAR OF A CUTTER DOING `job` OFFERS: none for a drill or a tap, which turn the one way
/// their flutes ask - a tap is turned back by its own cycle, by its hand.
fn turn_offered(job: CutterUse) -> Option<&'static OpChoice<SpindleTurn>> {
    match job {
        CutterUse::Hole => None,
        CutterUse::Wall
        | CutterUse::Floor
        | CutterUse::Top
        | CutterUse::Engrave
        | CutterUse::Flank
        | CutterUse::Thread => Some(&SPINDLE_TURN),
    }
}
