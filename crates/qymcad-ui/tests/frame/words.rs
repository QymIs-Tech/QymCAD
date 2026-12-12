//! The fields of words of the box: the list a field of words is chosen among, and the words a tool offers.

use qymcad_tool::{Apart, Offer, WordsList};

use super::*;

/// The field of words of the checks: the face of a font.
fn font() -> FieldKey {
    FieldKey::new("font").expect("a key")
}

/// The families the field of words is chosen among.
const FAMILIES: [&str; 3] = ["DejaVu Sans", "Liberation Serif", "Noto Sans Mono"];

/// A window whose tool has a field of words holding `typed`, its list the families.
fn worded(typed: &str) -> Bench {
    let mut bench = Bench::new();
    bench.held.spec.fields.push(FieldSpec {
        key: font(),
        caption: builtin(key!("cmd-box")),
        value: FieldValue::Words,
        default: FieldDefault::Derived,
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::Always,
    });
    let _was = bench.held.state.fields.insert(font(), FieldEntry::words(typed, FieldOrigin::Typed));
    let items = FAMILIES.iter().map(|family| qymcad_phrase::DisplayName::Given((*family).to_owned())).collect();
    bench.held.derived.lists = vec![WordsList { field: font(), items }];
    bench
}

#[test]
fn a_field_of_words_lists_the_rows_holding_what_is_typed_and_a_row_clicked_is_typed_into_it() {
    struct Row {
        typed: &'static str,
        listed: &'static [&'static str],
    }
    let table = [
        Row { typed: "", listed: &FAMILIES },
        Row { typed: "sans", listed: &["DejaVu Sans", "Noto Sans Mono"] },
        Row { typed: " SERIF ", listed: &["Liberation Serif"] },
        Row { typed: "zz", listed: &[] },
        Row { typed: "Noto Sans Mono", listed: &[] },
    ];
    for row in table {
        let mut bench = worded(row.typed);
        let _first = bench.frame(Vec::new());
        let _second = bench.frame(Vec::new());
        for family in FAMILIES {
            let shown = bench.texts.iter().any(|painted| painted.text == family && family != row.typed);
            assert_eq!(shown, row.listed.contains(&family), "typed {:?}: {family} listed", row.typed);
        }
        if let Some(first) = row.listed.first() {
            let clicked = bench.click_on(first);
            assert!(
                clicked
                    .contains(&ToolEvent::Typed(qymcad_tool::FieldTyped { field: font(), text: (*first).to_owned() })),
                "typed {:?}: the row clicked is typed: {clicked:?}",
                row.typed
            );
        }
    }
}

#[test]
fn the_words_a_tool_offers_are_said_every_frame_and_handed_back_to_their_field() {
    let mut bench = worded("");
    bench.held.derived.offers =
        vec![Offer { field: font(), words: Phrase::new(key!("cmd-box")), apart: Apart::FromComponents }];
    for _ in 0..2 {
        let said = bench.frame(Vec::new());
        let offered = ToolEvent::OfferSaid(qymcad_tool::FieldTyped { field: font(), text: "Box".to_owned() });
        assert_eq!(said.iter().filter(|event| **event == offered).count(), 1, "said once a frame: {said:?}");
    }
}

/// What an option of the bar is hovered for: its words on the bar and the words its spec says under the pointer.
struct Hovered {
    on: &'static str,
    says: &'static str,
}

/// A WAY OF DRAWING AND A SWITCH SAY WHAT THEY DO UNDER THE POINTER, as the released bar said it ("Rotated: 2 points
/// give a side, the third gives the height" over the third way of a rectangle, the words of "no ties" over its tick):
/// the words the spec names for a choice and for a switch are drawn when the pointer rests on it.
#[test]
fn a_choice_and_a_switch_of_the_bar_say_their_hint_under_the_pointer() {
    let rows = [
        Hovered { on: "Intersect", says: "A name a formula reads the value by" },
        Hovered { on: "Flip", says: "A reference only shows the value" },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new();
        bench.ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        if let Some(choice) = bench.held.spec.modes.iter_mut().flat_map(|g| g.choices.iter_mut()).nth(1) {
            choice.hint = Some(builtin(key!("sk-driver-name-hint")));
        }
        if let Some(switch) = bench.held.spec.switches.first_mut() {
            switch.hint = Some(builtin(key!("sk-driven-hint")));
        }
        let _laid = bench.frame(Vec::new());
        // a choice not chosen stands in the list of its group: the list is opened by a press of the one it shows
        if row.on == "Intersect" {
            bench.open_list();
        }
        let at = bench.texts.iter().rev().find(|painted| painted.text == row.on).map(|painted| painted.rect.center());
        let Some(at) = at else {
            faults.push(format!("`{}` is not on the bar", row.on));
            continue;
        };
        let _moved = bench.frame(vec![Event::PointerMoved(at)]);
        // a hint in an open list is drawn once the pointer has rested on its row a few frames (six; three are not)
        for _ in 0..6 {
            let _rest = bench.frame(Vec::new());
        }
        if !bench.texts.iter().any(|painted| painted.text.contains(row.says)) {
            let all: Vec<&str> = bench.texts.iter().map(|painted| painted.text.as_str()).collect();
            faults.push(format!("`{}` under the pointer does not say {:?}: {all:?}", row.on, row.says));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_names_under_a_field_are_those_holding_what_is_typed_whatever_the_case_a_made_one_by_its_words() {
    struct Row {
        typed: &'static str,
        found: &'static [usize],
    }
    let words = words();
    let names = [
        qymcad_phrase::DisplayName::Given("DejaVu Sans".to_owned()),
        qymcad_phrase::DisplayName::Made(Phrase::new(key!("cmd-box"))),
        qymcad_phrase::DisplayName::Given("Boxer".to_owned()),
    ];
    let table = [
        Row { typed: "", found: &[0, 1, 2] },
        Row { typed: "   ", found: &[0, 1, 2] },
        Row { typed: " BOX ", found: &[1, 2] },
        Row { typed: "sans", found: &[0] },
        Row { typed: "zz", found: &[] },
    ];
    for row in table {
        let found = qymcad_ui::names_matching(&names, row.typed, &words);
        assert_eq!(found, row.found, "typed {:?}", row.typed);
    }
}
