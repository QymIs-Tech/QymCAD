//! The numbers of the box as the host holds them: a length in millimetres, shown and typed in millimetres, as the
//! released program read every length.

use qymcad_value::Formula;

use super::*;

/// A field of the box focused keeps the number the host holds: 20 mm reads 20, and the host is told nothing until the
/// person types. Reported behaviour: the first field of a tool took the keyboard when the tool opened and sent its
/// number back to the host, changed.
#[test]
fn a_field_focused_keeps_its_number() {
    let mut bench = Bench::new();
    bench.held.keyboard = Keyboard::InField(width());
    let mut opened = bench.frame(Vec::new());
    opened.extend(bench.frame(Vec::new()));
    assert!(bench.focused(&width()), "the field takes the keyboard");
    assert!(!opened.iter().any(|event| matches!(event, ToolEvent::Typed(_))), "nothing typed is told: {opened:?}");
    let held = bench.held.state.entry(&width()).map(|entry| entry.text.clone());
    let number = held.as_deref().and_then(|text| Formula::parse(text).ok()).and_then(|f| f.as_literal());
    assert_eq!(number, Some(20.0), "the host holds 20 mm: {held:?}");
    let _settle = bench.frame(Vec::new());
    assert!(bench.texts.iter().any(|painted| painted.text == "20"), "20 mm reads 20");

    let typing = bench.frame(vec![Event::Text("3".to_owned())]);
    assert!(typing.contains(&typed(width(), "3")), "a number typed is in millimetres: {typing:?}");
}
