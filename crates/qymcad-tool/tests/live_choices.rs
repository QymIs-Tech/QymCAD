//! THE CHOICES OF A MODE GROUP OF A TAKE: a group the tool gives live choices for lists them, each worded by its name,
//! in place of the spec's - an empty live list keeping the spec's; a group it gives none for lists the spec's, worded by their own words; words the tool gave
//! a choice stand over both.

use qymcad_phrase::{Arg, DisplayName, MessageKey, Phrase, key};
use qymcad_tool::{
    ChoiceKey, Derived, LiveChoice, LiveChoices, ModeChoice, ModeGroup, ModeIs, ModeKey, OptionOf, OptionWords, code,
};

/// The group "controller" of the spec: the one built-in choice `grbl`.
fn group() -> ModeGroup {
    let first = ChoiceKey::of(code!("grbl"));
    let choice = ModeChoice {
        key: first.clone(),
        word: MessageKey::Builtin(key!("cam-setup-controller-first")),
        icon: None,
        hint: None,
    };
    ModeGroup::plain(ModeKey::of(code!("controller")), vec![choice], first)
}

/// A controller of the shelf: its id and its name.
#[derive(Clone, Copy)]
struct Named {
    id: &'static str,
    name: &'static str,
}

/// The live choices `names` of the group, each keyed by its id.
fn live(names: &[Named]) -> Derived {
    let choices = names
        .iter()
        .map(|named| LiveChoice {
            key: ChoiceKey::of(qymcad_value::Code::new(named.id).expect("a code")),
            name: DisplayName::Given(named.name.to_owned()),
        })
        .collect();
    Derived { choices: vec![LiveChoices { group: group().key, choices }], ..Derived::default() }
}

#[test]
fn a_group_lists_its_live_choices_by_their_names_else_the_specs_by_their_words() {
    let group = group();
    let none = Derived::default();
    let spec: Vec<ChoiceKey> = none.choices_of(&group).into_iter().map(|choice| choice.key).collect();
    assert_eq!(spec, vec![ChoiceKey::of(code!("grbl"))], "with no live choices, the spec's");
    let first = &none.choices_of(&group)[0];
    assert_eq!(none.choice_words(&group.key, first).word, Phrase::new(key!("cam-setup-controller-first")));
    let grbl = Named { id: "grbl", name: "GRBL 1.1" };
    let own = Named { id: "my-router", name: "My router" };
    for names in [vec![], vec![grbl], vec![grbl, own]] {
        let derived = live(&names);
        let listed = derived.choices_of(&group);
        let keys: Vec<&str> = listed.iter().map(|choice| choice.key.as_str()).collect();
        let mut wanted: Vec<&str> = names.iter().map(|named| named.id).collect();
        // none live: the spec's choice stays
        if wanted.is_empty() {
            wanted.push("grbl");
        }
        assert_eq!(keys, wanted, "the live choices listed");
        for (choice, named) in listed.iter().zip(&names) {
            let word = derived.choice_words(&group.key, choice).word;
            let by_name =
                Phrase::new(key!("choice-named")).with("name", Arg::from(DisplayName::Given(named.name.to_owned())));
            assert_eq!(word, by_name, "the choice {} is not worded by its name", named.id);
        }
    }
    // words the tool gave a choice stand over its name
    let mut derived = live(&[grbl]);
    let of = OptionOf::Choice(ModeIs { group: group.key.clone(), choice: ChoiceKey::of(code!("grbl")) });
    let given = Phrase::new(key!("cam-setup-controller"));
    derived.words.push(OptionWords { of, word: given.clone(), hint: None });
    let listed = derived.choices_of(&group);
    assert_eq!(derived.choice_words(&group.key, &listed[0]).word, given, "the tool's words do not stand");
}
