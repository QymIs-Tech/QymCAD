//! A field of the box: a refusal standing at it is said under it with the text kept, its name row answers the name
//! typed and Enter there applies, and it says under the pointer that Enter applies and a formula is taken.

use super::*;

#[test]
fn a_refusal_standing_at_a_field_is_said_under_it_and_the_text_is_kept() {
    let mut bench = Bench::new();
    let _was = bench.held.state.fields.insert(width(), FieldEntry::typed("900", FieldOrigin::Typed, None));
    bench.held.stage = Stage::Refused { refusal: too_wide(), at: InputRef::Field(width()) };
    let _open = bench.frame(Vec::new());
    let _sized = bench.frame(Vec::new());
    let said = text_rect(&bench, "wider than the part");
    let field = text_rect(&bench, "900");
    assert!(said.top() >= field.bottom() - 1.0, "the refusal is said under the field: {said:?} under {field:?}");

    bench.held.stage = Stage::Ready { preview: None };
    let _mended = bench.frame(Vec::new());
    assert!(
        !bench.texts.iter().any(|painted| painted.text.contains("wider than the part")),
        "the words go once the refusal no longer stands, so the check is not blind"
    );
}

#[test]
fn the_name_row_of_a_field_answers_the_name_typed_and_enter_there_applies() {
    let mut bench = Bench::new();
    bench.held.spec.fields[0].naming = Naming::Nameable(NameReach::Number);
    let _open = bench.frame(Vec::new());
    let _sized = bench.frame(Vec::new());
    let row = bench
        .texts
        .iter()
        .find(|painted| painted.text == "name")
        .map(|painted| painted.rect.center())
        .expect("the empty name row shows what it takes");
    let _focus = bench.click(row);
    let typed = bench.frame(vec![Event::Text("w".to_owned())]);
    let named = ToolEvent::Named(FieldNamed { field: width(), text: "w".to_owned() });
    assert!(typed.contains(&named), "the name typed is told to the host: {typed:?}");
    let more = bench.frame(vec![Event::Text("1".to_owned())]);
    let whole = ToolEvent::Named(FieldNamed { field: width(), text: "w1".to_owned() });
    assert!(more.contains(&whole), "the whole name so far is told: {more:?}");
    let entered = bench.key(Key::Enter, Modifiers::NONE);
    assert!(entered.contains(&ToolEvent::Enter), "Enter in the name applies as Enter in the value does: {entered:?}");
}

#[test]
fn a_field_of_the_box_says_under_the_pointer_that_enter_applies_and_a_formula_is_taken() {
    let mut bench = Bench::new();
    bench.ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
    let _open = bench.frame(Vec::new());
    let _sized = bench.frame(Vec::new());
    let field = bench.frame.field(&width()).map(qymcad_ui::FieldState::id).expect("the width field is drawn");
    let rect = bench.ctx.read_response(field).map(|response| response.rect).expect("the width field has a place");
    let _moved = bench.frame(vec![Event::PointerMoved(rect.center())]);
    let _rest = bench.frame(Vec::new());
    let _shown = bench.frame(Vec::new());
    assert!(
        bench.texts.iter().any(|painted| painted.text.contains("Enter applies it")),
        "the field under the pointer does not say how a value is typed"
    );
}
