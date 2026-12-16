//! THE SETUP A ROW OF THE PLAN STANDS IN, chosen on the bar of its tool: the group "Setup" of every operation and of
//! the manual step, listed live, and the setup a request names read back. The one job owned here: the choices of the
//! setup and the setup a choice is - for the preview of a tool and the operation of the section alike.

use qymcad_cam::{CamSection, PartCopyId, SetupFor, SetupId};
use qymcad_doc::Refusal;
use qymcad_phrase::{Arg, DisplayName, Notice, Phrase, Said, Tone, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    ChoiceKey, Derived, LiveChoice, LiveChoices, ModeGroup, ModeIs, ModeKey, SectionRequest, ToolRead, ToolState,
};

use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::named::{SectionRecord, SetupSort, name_of_setup, operation_named, setup_name};
use crate::section::told;
use crate::tool_parts::FirstChoice;

/// The mode group of the setup: its choices are the setups of the section, after the active one.
const GROUP: &str = "setup";
/// The choice of the active setup: the one the spec holds, a fresh take opens on.
const ACTIVE: FirstChoice = FirstChoice { code: "active", word: key!("cam-op-setup-active") };

/// Why a request names no setup its row can stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupChoiceSaid {
    /// The part is in no setup yet.
    NoSetup,
    /// The parts are of no one setup.
    PartsOfNoSetup,
    /// The active setup does not hold the parts, and several others do.
    Several,
    /// The setup chosen was removed since: the row is put in no other without a word.
    Gone,
    /// The setup chosen does not hold the part.
    NotOfPart,
}

impl Said for SetupChoiceSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SetupChoiceSaid::NoSetup => Phrase::new(key!("cam-cut-no-setup")),
            SetupChoiceSaid::PartsOfNoSetup => Phrase::new(key!("cam-cut-parts-of-no-setup")),
            SetupChoiceSaid::Several => Phrase::new(key!("cam-op-setup-several")),
            SetupChoiceSaid::Gone => Phrase::new(key!("cam-op-setup-gone")),
            SetupChoiceSaid::NotOfPart => Phrase::new(key!("cam-op-setup-not-of-part")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SetupChoiceSaid::NoSetup
            | SetupChoiceSaid::PartsOfNoSetup
            | SetupChoiceSaid::Several
            | SetupChoiceSaid::Gone
            | SetupChoiceSaid::NotOfPart => Tone::Refusal,
        }
    }
}

/// The key of the choice of the setup `id`.
fn setup_key(id: SetupId) -> Option<ChoiceKey> {
    ChoiceKey::new(&format!("{}{}", SetupId::row(SetupSort::Setup), id.raw())).ok()
}

/// What a request asks of the setup of its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupAsked {
    /// It says nothing: a row changed stays where it is.
    Unsaid,
    /// The active one.
    Active,
    /// This one.
    Of(SetupId),
}

impl SetupAsked {
    /// The setup it names: the one chosen, else `was` with nothing said; `None` for the active one, which the caller
    /// finds among those it may take.
    fn named(self, was: Option<SetupId>) -> Option<SetupId> {
        match self {
            SetupAsked::Of(setup) => Some(setup),
            SetupAsked::Unsaid => was,
            SetupAsked::Active => None,
        }
    }

    /// THE SETUP IT COMES TO where no part says which: the one it names, else the active one; `None` with no setup
    /// made.
    pub(crate) fn of_plan(self, held: &CamSection, was: Option<SetupId>) -> Option<SetupId> {
        self.named(was).or_else(|| held.active_setup().map(|entry| entry.id))
    }
}

/// THE SETUP `request` ASKS by the key of its choice.
///
/// # Errors
///
/// The setup chosen is gone.
pub(crate) fn asked(request: &SectionRequest, held: &CamSection) -> Result<SetupAsked, Refusal> {
    chosen(request.choices.iter().find(|chosen| chosen.group.as_str() == GROUP), held)
}

/// The setup the choice `is` of the group names among those of `held`.
fn chosen(is: Option<&ModeIs>, held: &CamSection) -> Result<SetupAsked, Refusal> {
    let Some(is) = is else { return Ok(SetupAsked::Unsaid) };
    if is.choice.as_str() == ACTIVE.code {
        return Ok(SetupAsked::Active);
    }
    let mut setups = held.setups().map(|entry| entry.id);
    let found = setups.find(|id| setup_key(*id).as_ref() == Some(&is.choice));
    found.map(SetupAsked::Of).ok_or_else(|| told(&SetupChoiceSaid::Gone))
}

/// THE SETUP AN OPERATION ON `parts` GOES INTO as `request` asks it: the one chosen on the bar; with nothing said, the
/// one the operation changed stands in; else the active one of every part, or the only one ([`CamSection::setup_for`]).
///
/// # Errors
///
/// The setup chosen gone or without one of the parts; a part of no setup; parts of no one setup; several setups of
/// them, none active.
pub(crate) fn of_parts(request: &SectionRequest, held: &CamSection, parts: &[PartCopyId]) -> Result<SetupId, Refusal> {
    let holds = |id: &SetupId| held.setup(*id).is_some_and(|setup| parts.iter().all(|part| setup.parts.contains(part)));
    let one = asked(request, held)?.named(operation_named(request, held).map(|op| op.setup));
    if let Some(one) = one {
        return if holds(&one) { Ok(one) } else { Err(told(&SetupChoiceSaid::NotOfPart)) };
    }
    let said = match held.setup_for(parts) {
        SetupFor::One(setup) => return Ok(setup),
        SetupFor::NoSetup => SetupChoiceSaid::NoSetup,
        SetupFor::NotTogether => SetupChoiceSaid::PartsOfNoSetup,
        SetupFor::Several => SetupChoiceSaid::Several,
    };
    Err(told(&said))
}

/// THE GROUP "SETUP" OF A TOOL: put on its bar, listed live, set on a take and on a reopened record, read into its
/// request.
pub(crate) struct SetupChoice {
    group: ModeKey,
}

impl SetupChoice {
    /// The group of a tool.
    ///
    /// # Errors
    ///
    /// The code of the group is no code.
    pub(crate) fn new() -> Result<SetupChoice, KitFault> {
        Ok(SetupChoice { group: ModeKey::new(GROUP)? })
    }

    /// The group as the spec of the tool holds it: the active setup alone, the take lists the others after it.
    ///
    /// # Errors
    ///
    /// The code of the first choice is no code.
    pub(crate) fn spec(&self) -> Result<ModeGroup, KitFault> {
        ACTIVE.group(&self.group, key!("cam-op-setup"))
    }

    /// The key of the group: a tool that puts it in its box names it there.
    pub(crate) fn group(&self) -> &ModeKey {
        &self.group
    }

    /// `state` with the setup `id` chosen.
    pub(crate) fn put(&self, mut state: ToolState, id: SetupId) -> ToolState {
        if let Some(choice) = setup_key(id) {
            state.modes.insert(self.group.clone(), choice);
        }
        state
    }

    /// The setups of `section` as the choices of the bar, the active one first by its name, each other as its row of
    /// the plan names it.
    pub(crate) fn live(&self, section: &CamSection, state: &ToolState) -> LiveChoices {
        let setups = section.setups().enumerate().filter_map(|(place, entry)| {
            Some(LiveChoice { key: setup_key(entry.id)?, name: DisplayName::Made(setup_name(place, entry.setup)) })
        });
        // the setup chosen removed while the tool is in hand: the bar says so, and the section refuses it
        let chosen = state.choice(&self.group).map(|key| LiveChoice {
            key: key.clone(),
            name: DisplayName::Made(Phrase::new(key!("cam-op-setup-removed"))),
        });
        let active = section.active_setup().and_then(|entry| name_of_setup(section, entry.id)).and_then(|name| {
            let name = Phrase::new(key!("cam-op-setup-active-is")).with("setup", Arg::Phrase(Box::new(name)));
            Some(LiveChoice { name: DisplayName::Made(name), ..ACTIVE.live()? })
        });
        LiveChoices::keeping(
            self.group.clone(),
            active.or_else(|| ACTIVE.live()).into_iter().chain(setups).collect(),
            chosen,
        )
    }

    /// The setups of the section `own` of the document listed ([`SetupChoice::live`]); none while it does not read.
    pub(crate) fn offered(&self, state: &ToolState, read: &ToolRead<'_>, own: &OwnSection) -> Option<LiveChoices> {
        own.held_in(read.doc).ok().map(|section| self.live(&section, state))
    }

    /// WHAT A PREVIEW SHOWS OF THE SETUP `goes` it goes into: the word of it when it is not the active one, and its
    /// parts on its table ([`crate::laid::stand_in`]).
    pub(crate) fn shown_in(&self, state: &ToolState, section: &CamSection, goes: KitAt<'_>) -> Derived {
        let says = self.elsewhere(state, section, goes.setup).into_iter().collect();
        Derived { says, stand: crate::laid::stand_in(section, goes), ..Derived::default() }
    }

    /// `derived` STANDING ON THE TABLE OF THE SETUP CHOSEN while it says no stand of its own: a tool that waits for a pick
    /// or is refused shows the parts as the setup it works in lays them, as it shows them once it has a draft.
    pub(crate) fn stood(&self, derived: Derived, state: &ToolState, read: &ToolRead<'_>, own: &OwnSection) -> Derived {
        let chosen = || {
            let section = own.held_in(read.doc).ok()?;
            let setup = self.standing(state, &section).ok()?;
            crate::laid::stand_in(&section, KitAt::of_read(read, own, setup))
        };
        let stand = derived.stand.or_else(chosen);
        Derived { stand, ..derived }
    }

    /// WORD OF THE SETUP `goes` an operation goes into when the active one is asked and does not hold its part: the
    /// only one that does. `None` where it goes into the one the bar names.
    fn elsewhere(&self, state: &ToolState, section: &CamSection, goes: SetupId) -> Option<Notice> {
        let asks_active = state.choice(&self.group).is_none_or(|choice| choice.as_str() == ACTIVE.code);
        let active = section.active_setup().is_some_and(|entry| entry.id == goes);
        if !asks_active || active {
            return None;
        }
        let phrase = Phrase::new(key!("cam-op-setup-elsewhere"))
            .with("setup", Arg::Phrase(Box::new(name_of_setup(section, goes)?)));
        Some(Notice { tone: Tone::Info, phrase })
    }

    /// THE SETUP CHOSEN IN `state`, the active one when none is.
    ///
    /// # Errors
    ///
    /// The setup chosen is gone, or none is made.
    pub(crate) fn standing(&self, state: &ToolState, section: &CamSection) -> Result<SetupId, Refusal> {
        let asked = chosen(self.asked(state).as_ref(), section)?;
        asked.of_plan(section, None).ok_or_else(|| told(&SetupChoiceSaid::NoSetup))
    }

    /// The setup chosen in `state`, as a request carries it.
    pub(crate) fn asked(&self, state: &ToolState) -> Option<ModeIs> {
        state.chosen(&self.group)
    }
}
