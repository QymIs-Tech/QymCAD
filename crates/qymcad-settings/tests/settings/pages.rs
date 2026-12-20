//! THE PAGES COVER EVERY SETTING WHOLE: every own field changed, then every page reset in turn, and the record is the
//! factory one but for the buttons of the bars, which each workbench puts back by a button of its own. A page is named;
//! its rows run from the setting changed daily to the one changed once; a label that sets nothing is not a row; the
//! field of view names the projection it needs.
//!
//! `resetting_a_section_touches_only_that_section` is held by
//! `tests/settings.rs::a_reset_of_a_page_puts_back_its_rows_and_touches_no_other`. The released reset left the keys
//! alone; here the keys are a row of the page of the keyboard and go back with it.

use std::collections::BTreeMap;

use qymcad_home::Home;
use qymcad_phrase::key;
use qymcad_settings::{FieldId, LastAsked, PageId, Settings, SettingsChange, SettingsStore, own_row, own_rows, pages};

#[test]
fn every_page_reset_in_turn_gives_the_factory_record() {
    let mut store = SettingsStore::open(Home::under(crate::scratch("ported-pages-cover"))).store;
    for change in crate::changes() {
        store.apply(SettingsChange { field: change.field, value: change.value }).unwrap();
    }
    assert_ne!(store.settings(), &Settings::default(), "the changes changed nothing: the check would compare nothing");
    for page in pages(store.rows()) {
        let _applied = store.reset_page(&page);
    }
    let mut got = store.settings().clone();
    got.layout.bar_sets = BTreeMap::new();
    let factory = Settings::default();
    assert_eq!(got, factory, "no page resets the fields that differ");
    assert_eq!(store.machine().update_last_asked, LastAsked::Never);
}

#[test]
fn every_own_page_is_named() {
    let unnamed: Vec<PageId> = pages(&own_rows()).into_iter().filter(|page| page.label().is_none()).collect();
    assert!(unnamed.is_empty(), "pages of the program's own with no name: {unnamed:?}");
}

/// THE VIEW PAGE RUNS FROM THE DAILY TO THE RARE: the projection is switched daily and the shading once in a lifetime.
/// The released window listed the field of view after the ghosts; here it stands under the projection it depends on.
#[test]
fn the_rows_of_the_view_go_from_the_daily_to_the_rare() {
    let rows = own_rows();
    let on_view: Vec<&FieldId> =
        rows.iter().filter(|row| row.place.page == PageId::View).map(|row| &row.field).collect();
    let at = |field: FieldId| on_view.iter().position(|held| **held == field);
    let order = [FieldId::Projection, FieldId::Shading, FieldId::Viewcube, FieldId::Ghost];
    let places: Vec<Option<usize>> = order.iter().map(|field| at(field.clone())).collect();
    assert!(places.iter().all(Option::is_some), "a row is gone from the view page: {order:?} at {places:?}");
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "the view page is out of order: {order:?} at {places:?}");
}

/// A LABEL THAT SETS NOTHING IS NOT A ROW: the line about millimetres looked like a setting and switched nothing.
#[test]
fn no_row_is_a_label_that_sets_nothing() {
    let decoys: Vec<FieldId> =
        own_rows().into_iter().filter(|row| row.label.as_str() == "settings-units-mm").map(|row| row.field).collect();
    assert!(decoys.is_empty(), "the label about millimetres is a row again: {decoys:?}");
}

#[test]
fn the_field_of_view_names_the_projection_it_needs() {
    let hint = own_row(&FieldId::FieldOfView).and_then(|row| row.hint);
    assert_eq!(hint, Some(key!("settings-fov-needs-persp")), "the field of view does not say it needs perspective");
}

/// THE KEYS HAVE A PAGE OF THEIR OWN, RIGHT AFTER GENERAL: the table of the keys and the choice of what the key of the
/// tool in hand does pressed again, the choice first, as it is one line and the table is long. Red before: the table
/// was a group of the page of the mouse, after the appearance and the view, and the choice did not exist.
#[test]
fn the_keys_have_a_page_of_their_own_after_general() {
    let rows = own_rows();
    let listed = pages(&rows);
    assert_eq!(listed.get(..2), Some(&[PageId::General, PageId::Keyboard][..]), "the pages begin {listed:?}");
    let on_keyboard: Vec<FieldId> =
        rows.iter().filter(|row| row.place.page == PageId::Keyboard).map(|row| row.field.clone()).collect();
    assert_eq!(on_keyboard, vec![FieldId::KeyAgain, FieldId::Hotkeys], "the rows of the keyboard page");
    assert_eq!(PageId::Keyboard.label(), Some(key!("settings-sec-keyboard")), "the page is named");
}
