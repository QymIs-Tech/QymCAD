//! WHAT SHOWS A FIELD HIDDEN ON A FRESH TAKE: the modes and the switches its condition names, set as it names them
//! (`Condition::reveal`), while a slot to fill, a fact or a reopen are no setting a person makes; and whether a field is
//! shown by the ordinary clicks and such settings at all (`Condition::revealable`), as a contract types into it.

use qymcad_tool::{
    ChoiceKey, Condition, EditingKind, FactKey, Lit, ModeIs, ModeKey, Reveal, SlotKey, SwitchIs, SwitchKey, ToolState,
};

fn mode() -> ModeIs {
    ModeIs {
        group: ModeKey::new("profile").expect("a mode key"),
        choice: ChoiceKey::new("custom").expect("a choice key"),
    }
}

fn switch() -> SwitchIs {
    SwitchIs { key: SwitchKey::new("lock").expect("a switch key"), is: Lit::On }
}

fn slot() -> SlotKey {
    SlotKey::new("first").expect("a slot key")
}

#[test]
fn a_hidden_field_is_shown_by_the_modes_and_switches_its_condition_names() {
    let fresh = ToolState::empty();
    let both = Condition::All(vec![Condition::Mode(mode()), Condition::Switch(switch())]);
    assert_eq!(
        both.reveal(&fresh),
        Some(Reveal { modes: vec![mode()], switches: vec![switch()] }),
        "a mode and a switch"
    );
    let either =
        Condition::Any(vec![Condition::Fact(FactKey::new("nested").expect("a fact key")), Condition::Mode(mode())]);
    assert_eq!(
        either.reveal(&fresh),
        Some(Reveal { modes: vec![mode()], switches: Vec::new() }),
        "the one that can be set"
    );
    let filled = Condition::All(vec![Condition::Mode(mode()), Condition::Filled(slot())]);
    assert_eq!(filled.reveal(&fresh), None, "a slot to fill is no setting");
    let mut set = ToolState::empty();
    set.modes.insert(mode().group, mode().choice);
    assert_eq!(Condition::Mode(mode()).reveal(&set), Some(Reveal::default()), "a mode set already needs nothing");
}

#[test]
fn a_field_shown_by_clicks_modes_and_switches_is_revealable_and_one_of_a_reopen_is_not() {
    let fresh = ToolState::empty();
    let picked = Condition::All(vec![Condition::Mode(mode()), Condition::Filled(slot())]);
    assert!(picked.revealable(&fresh), "shown by a mode and the ordinary clicks");
    assert!(!Condition::Editing(EditingKind::Existing).revealable(&fresh), "shown only on a reopen");
    assert!(!Condition::Fact(FactKey::new("nested").expect("a fact key")).revealable(&fresh), "shown by a fact");
}
