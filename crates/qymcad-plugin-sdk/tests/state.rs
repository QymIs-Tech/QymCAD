//! The state forms the SDK writes and reads, against the program's own `ToolState`: a fresh state for every origin a
//! tool is taken from reads back as the program's fresh state, and the text of every field of a generated state is
//! what the SDK reads of it.

use std::collections::BTreeMap;

use proptest::prelude::*;
use qymcad_phrase::PluginId;
use qymcad_plugin_sdk::state::{field_text, taken};
use qymcad_plugin_sdk::wit::qymcad::plugin::ui_types::{GrabBy as WitGrab, Origin as WitOrigin, ToolState as WitState};
use qymcad_tool::{FieldEntry, FieldKey, FieldOrigin, GrabBy, NameEntry, Origin, ToolState};

/// An origin of the package and the program's origin it stands for.
struct Pair {
    wit: WitOrigin,
    program: Origin,
}

/// Every origin of the package, beside the program's origin it stands for. A plugin's id is given.
fn origins(plugin: &str) -> Vec<Pair> {
    vec![
        Pair { wit: WitOrigin::Button, program: Origin::Button },
        Pair { wit: WitOrigin::More, program: Origin::More },
        Pair { wit: WitOrigin::Key, program: Origin::Key },
        Pair { wit: WitOrigin::Search, program: Origin::Search },
        Pair { wit: WitOrigin::Menu, program: Origin::Menu },
        Pair { wit: WitOrigin::CanvasMenu, program: Origin::CanvasMenu },
        Pair { wit: WitOrigin::TreeMenu, program: Origin::TreeMenu },
        Pair { wit: WitOrigin::Properties, program: Origin::Properties },
        Pair { wit: WitOrigin::DoubleClick, program: Origin::DoubleClick },
        Pair { wit: WitOrigin::Grab(WitGrab::Click), program: Origin::Grab(GrabBy::Click) },
        Pair { wit: WitOrigin::Grab(WitGrab::Drag), program: Origin::Grab(GrabBy::Drag) },
        Pair { wit: WitOrigin::Plugin(plugin.to_owned()), program: Origin::Plugin(PluginId(plugin.to_owned())) },
    ]
}

/// The failures of the fresh states of every origin with the plugin id `plugin`.
fn fresh_failures(plugin: &str) -> Vec<String> {
    let mut failures = Vec::new();
    for pair in origins(plugin) {
        let form = taken(&pair.wit).expect("a fresh state writes");
        match ron::from_str::<ToolState>(&form.form) {
            Ok(read) if read == ToolState::taken_at(pair.program.clone()) => {}
            other => failures.push(format!("{:?}: {other:?} from {}", pair.wit, form.form)),
        }
    }
    failures
}

#[test]
fn a_fresh_state_reads_as_the_programs_fresh_state_for_every_origin() {
    let failures = fresh_failures("acme.caller");
    assert!(failures.is_empty(), "origins written otherwise: {failures:#?}");
}

proptest! {
    #[test]
    fn a_fresh_state_carries_any_plugin_id_as_the_program_reads_it(plugin in "\\PC{0,40}") {
        let failures = fresh_failures(&plugin);
        prop_assert!(failures.is_empty(), "origins written otherwise: {failures:#?}");
    }
}

/// Every place a field's text comes from.
const ORIGINS: [FieldOrigin; 5] =
    [FieldOrigin::Default, FieldOrigin::Typed, FieldOrigin::Dragged, FieldOrigin::Reopened, FieldOrigin::Kept];

/// How the program reads a field's text: as a value ([`FieldEntry::typed`]: a number, a formula, an unreadable text
/// or a field that waits) or as words ([`FieldEntry::words`]).
#[derive(Clone, Copy, Debug)]
enum Reading {
    Value,
    Words,
}

/// One generated field: its code, its text, how the program reads it, a name typed with it, and where its text came
/// from.
#[derive(Clone, Debug)]
struct GenField {
    key: String,
    text: String,
    reading: Reading,
    name: Option<String>,
    origin: FieldOrigin,
}

/// A field's text: a number as a person types it, a formula over a name, or any text at all (most of which does not
/// read), so every input the program reads a text as is written into the state.
fn gen_text() -> impl Strategy<Value = String> {
    prop_oneof![
        (-1.0e6..1.0e6_f64).prop_map(|number| format!("{number}")),
        "[a-z]{1,4}( [*+/-] [0-9]{1,3})?",
        "\\PC{0,24}",
    ]
}

fn gen_field() -> impl Strategy<Value = GenField> {
    (
        "[a-z][a-z0-9-]{0,12}",
        gen_text(),
        prop_oneof![Just(Reading::Value), Just(Reading::Words)],
        proptest::option::of("\\PC{0,8}"),
        proptest::sample::select(ORIGINS.to_vec()),
    )
        .prop_map(|(key, text, reading, name, origin)| GenField { key, text, reading, name, origin })
}

/// The program's state holding `fields`, each written by the program's own constructor of a field.
fn state_of(fields: &[GenField]) -> ToolState {
    let mut state = ToolState::taken_at(Origin::Search);
    for field in fields {
        let entry = match field.reading {
            Reading::Value => FieldEntry::typed(&field.text, field.origin, None),
            Reading::Words => FieldEntry::words(&field.text, field.origin),
        };
        let name = field.name.clone().map_or(NameEntry::None, |text| NameEntry::Typed { text });
        state.fields.insert(FieldKey::new(&field.key).expect("a generated code"), entry.named(name));
    }
    state
}

proptest! {
    #[test]
    fn the_text_of_every_field_of_a_state_is_read_back(fields in proptest::collection::vec(gen_field(), 0..6)) {
        let state = state_of(&fields);
        let form = WitState { form: ron::to_string(&state).expect("the program's state writes") };
        let expected: BTreeMap<String, String> =
            state.fields.iter().map(|(key, entry)| (key.as_str().to_owned(), entry.text.clone())).collect();
        for (key, text) in &expected {
            let read = field_text(&form, key).expect("the program's state reads");
            let typed = if text.trim().is_empty() { None } else { Some(text.clone()) };
            prop_assert_eq!(read, typed, "field {}", key);
        }
        prop_assert_eq!(field_text(&form, "no-such-field"), Ok(None));
    }
}
