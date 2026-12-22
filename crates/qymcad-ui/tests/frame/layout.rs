//! The box laid out by the tool's layout, driven through real frames: a titled section folds by its caret and keeps its
//! fields out of the box while folded; a section opened by a switch is switched by its title; an option a row places
//! stands in the box and not on the bar; the values of a row of several stand on one line after their tags; a value
//! made a reference shows its value in brackets in the place of its field; the foot stands under the rows.

use qymcad_tool::{BoxCell, BoxField, BoxOption, BoxRow, BoxSection, Fold, FoldIs, Opens, SectionTitle, Tag};

use super::*;

/// A field of the checks placed in a row, with no tag and no reference.
fn placed(key: FieldKey) -> BoxCell {
    BoxCell::Field(BoxField { key, tag: None, reference: None })
}

/// A window whose tool lays its depth in a section under a title, opened as `opens` says.
fn sectioned(opens: Opens) -> Bench {
    let mut bench = Bench::new();
    bench.held.spec.layout = BoxLayout {
        sections: vec![BoxSection {
            title: Some(SectionTitle { word: builtin(key!("box-recess")), number: None, part: None }),
            opens,
            rows: vec![BoxRow { caption: None, cells: vec![placed(depth())] }],
        }],
        foot: Vec::new(),
    };
    bench
}

/// Whether the words are on the screen, a box opened anew laid unseen in its first frame.
fn on_screen(bench: &mut Bench, words: &str) -> bool {
    let _open = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    bench.texts.iter().any(|painted| painted.text.contains(words))
}

/// Where the first text holding `words` stands.
fn place_of(bench: &Bench, words: &str) -> Rect {
    bench
        .texts
        .iter()
        .find(|painted| painted.text.contains(words))
        .map_or_else(|| panic!("`{words}` is not on the screen"), |painted| painted.rect)
}

#[test]
fn a_titled_section_folds_by_its_caret_and_keeps_its_fields_out_of_the_box_while_folded() {
    let mut bench = sectioned(Opens::Folded);
    assert!(on_screen(&mut bench, "Recess"), "the title of the section stands");
    assert!(on_screen(&mut bench, "Length"), "the field no row names stands in a row of its own");
    assert!(!on_screen(&mut bench, "Width"), "the field of a folded section is drawn");
    let opened = bench.click_on("Recess");
    assert!(
        opened.contains(&ToolEvent::Folded(FoldIs { section: 0, fold: Fold::Open })),
        "the caret of a folded section does not open it: {opened:?}"
    );
    assert!(on_screen(&mut bench, "Width"), "the field of the section opened is not drawn");
    let folded = bench.click_on("Recess");
    assert!(
        folded.contains(&ToolEvent::Folded(FoldIs { section: 0, fold: Fold::Folded })),
        "the caret of an open section does not fold it: {folded:?}"
    );
}

#[test]
fn a_section_opened_by_a_switch_is_switched_by_its_title_and_the_switch_leaves_the_bar() {
    let mut bench = sectioned(Opens::BySwitch(flip()));
    bench.held.spec.layout.sections[0]
        .rows
        .push(BoxRow { caption: None, cells: vec![BoxCell::Option(BoxOption::Mode(combine()))] });
    assert!(!on_screen(&mut bench, "Width"), "the field of a section switched off is drawn");
    assert!(!on_screen(&mut bench, "Join"), "an option the box places stands on the bar");
    assert!(!on_screen(&mut bench, "Flip"), "the switch a section stands for stands on the bar");
    let switched = bench.click_on("Recess");
    assert!(
        switched.contains(&ToolEvent::Switched(SwitchIs { key: flip(), is: Lit::On })),
        "the title of a section opened by a switch does not switch it: {switched:?}"
    );
    assert!(on_screen(&mut bench, "Width"), "the field of the section switched on is not drawn");
    assert!(on_screen(&mut bench, "Join"), "the option of the section switched on is not drawn in the box");
    assert!(!on_screen(&mut bench, "Intersect"), "the choices of a mode group stand in the box as a row of buttons");
    let joined = bench.choose("Intersect");
    assert!(
        joined.contains(&ToolEvent::Chose(ModeIs { group: combine(), choice: intersect() })),
        "an option in the box does not answer its event: {joined:?}"
    );
}

/// A MODE GROUP LEADING A ROW IS A DROP-DOWN LIST in the place of the caption: a press of the choice it shows opens the
/// list and chooses nothing, and a choice pressed in the list is taken, whichever it is.
#[test]
fn a_mode_group_leading_a_row_is_a_drop_down_list_of_its_choices() {
    let mut bench = Bench::new();
    let row =
        BoxRow { caption: None, cells: vec![BoxCell::Field(BoxField { key: width(), tag: None, reference: None })] };
    bench.held.spec.layout = BoxLayout {
        sections: vec![BoxSection { title: None, opens: Opens::Open, rows: vec![row.led(&combine())] }],
        foot: Vec::new(),
    };
    let _open = bench.frame(Vec::new());
    assert!(!on_screen(&mut bench, "Intersect"), "the choices of the lead stand in the box");
    let opened = bench.click_on("Join");
    assert!(opened.is_empty(), "a press of the lead takes a choice by itself: {opened:?}");
    let _settle = bench.frame(Vec::new());
    let taken = bench.click_on("Intersect");
    assert_eq!(
        taken,
        [ToolEvent::Chose(ModeIs { group: combine(), choice: intersect() })],
        "the choice pressed in the list of the lead is not taken"
    );
}

#[test]
fn the_values_of_a_row_of_several_stand_on_one_line_after_their_tags() {
    let mut bench = Bench::new();
    let tagged = |key, tag| BoxCell::Field(BoxField { key, tag: Some(Tag::Word(builtin(tag))), reference: None });
    bench.held.spec.layout = BoxLayout {
        sections: vec![BoxSection {
            title: None,
            opens: Opens::Open,
            rows: vec![BoxRow {
                caption: Some(builtin(key!("box-recess"))),
                cells: vec![tagged(width(), key!("dir-x")), tagged(depth(), key!("dir-y"))],
            }],
        }],
        foot: Vec::new(),
    };
    let _open = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    let x = place_of(&bench, "X");
    let y = place_of(&bench, "Y");
    let caption = place_of(&bench, "Recess");
    assert!((x.center().y - y.center().y).abs() < 1.0, "the tags stand on two lines: X {x:?}, Y {y:?}");
    assert!((caption.center().y - x.center().y).abs() < 1.0, "the caption is not on the line of its values");
    assert!(x.left() < y.left(), "the tags are not in the order of the row");
    assert!(!on_screen(&mut bench, "Length"), "a field the row names stands under its own caption too");
}

#[test]
fn a_value_made_a_reference_shows_its_value_in_brackets_in_the_place_of_its_field() {
    let mut bench = Bench::new();
    let reference = BoxCell::Field(BoxField { key: width(), tag: None, reference: Some(flip()) });
    bench.held.spec.layout = BoxLayout {
        sections: vec![BoxSection {
            title: None,
            opens: Opens::Open,
            rows: vec![BoxRow { caption: None, cells: vec![reference] }],
        }],
        foot: Vec::new(),
    };
    assert!(on_screen(&mut bench, "ref."), "the switch of a reference is not drawn beside its value");
    assert!(!on_screen(&mut bench, "(20)"), "a value not made a reference shows in brackets");
    let made = bench.click_on("ref.");
    assert!(
        made.contains(&ToolEvent::Switched(SwitchIs { key: flip(), is: Lit::On })),
        "the switch of a reference does not answer its event: {made:?}"
    );
    assert!(on_screen(&mut bench, "(20)"), "a reference does not show its value in brackets");
}

#[test]
fn the_options_of_the_foot_stand_under_the_rows_and_not_on_the_bar() {
    let mut bench = Bench::new();
    bench.held.spec.layout = BoxLayout { sections: Vec::new(), foot: vec![BoxOption::Mode(combine())] };
    let _open = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    let joins = bench.texts.iter().filter(|painted| painted.text.contains("Join")).count();
    assert_eq!(joins, 1, "the option of the foot stands {joins} times on screen, not once in the box");
    let join = place_of(&bench, "Join");
    let width = place_of(&bench, "Width");
    // the Apply of the box, under the bar's own
    let apply = bench
        .texts
        .iter()
        .filter(|painted| painted.text.contains("Apply (Enter)"))
        .map(|painted| painted.rect)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("Apply is on the screen");
    assert!(join.top() > width.bottom(), "the foot does not stand under the rows: {join:?} over {width:?}");
    assert!(apply.top() > join.bottom(), "the foot does not stand over the ends: {join:?} under {apply:?}");
}
