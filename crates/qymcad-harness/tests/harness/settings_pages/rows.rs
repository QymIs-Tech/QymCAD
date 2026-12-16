//! The rows of the pages of the settings driven by hand: the words of a scheme made, every switch of a row, the
//! variants of the check for updates, the density of the meshes, a group of one row, and the marks of the pages with
//! the list folded.

use super::*;

/// THE WORDS OF AN EDIT OF THE SCHEMES STAND UNDER ITS BUTTONS AND THE VIEW MENU LISTS THE PERSON'S SCHEME, as the
/// released window did it: "Make my own copy" says "Your scheme ... is created: <file>" on the page of the schemes, not
/// on the line of messages; the menu View lists the copy with a pencil beside the built-in schemes. Red before: the
/// words went to the line of messages, and the menu listed the four built-in schemes only.
#[test]
fn the_words_of_a_scheme_made_stand_on_its_page_and_the_view_menu_lists_it() {
    let mut driver = crate::start("settings-scheme-note");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    driver.press(key!("scheme-duplicate")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let file = crate::resource_files(&driver, ResourceKind::Scheme).first().cloned().expect("the copy is written");
    let path =
        Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::Scheme)).join(file);
    let name = format!("{} (copy)", driver.say(key!("scheme-dark")));
    let created = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("scheme-created"))
            .with("name", qymcad_phrase::Arg::Text(name.clone()))
            .with("path", qymcad_phrase::Arg::Text(path.display().to_string())),
    );
    let settings = settings_rect(&driver);
    let on_page =
        driver.widgets(&created).iter().filter_map(|node| node.bounds).any(|rect| settings.contains(rect.center()));
    assert!(on_page, "the page says {created:?}");
    assert!(
        driver.harness().told().iter().all(|told| told.words != created),
        "the line of messages does not say it: {:?}",
        driver.harness().told()
    );
    driver.menu(&[key!("menu-view")]).expect("the menu View opens");
    let listed = qymcad_ui::glyph_words(egui_phosphor::regular::PENCIL_SIMPLE, &name);
    assert!(!driver.widgets(&listed).is_empty(), "the menu View lists {listed:?}");
    driver.quit();
}

/// A switch of the window that a row of the settings holds.
struct HeldSwitch {
    /// What it is checked for.
    name: &'static str,
    /// The document it is set in.
    fixture: Fixture,
    /// The words of the chip of the path bar or the toggle of the panel.
    switch: Key,
    /// The page of the settings its row stands on.
    page: Key,
    /// The words of its row.
    row: Key,
}

/// EVERY SWITCH A ROW OF THE SETTINGS HOLDS IS THAT ROW: the snap (in a sketch and on a part), the ties laid while
/// drawing, the badges of the constraints (a toggle of the sketch's panel) and the check of the interferences of an
/// assembly. The switch pressed, its row on the settings page shows the new state; the row pressed, the switch shows
/// the first state again. Red before: the path bar kept its own state for the while the program ran, so the row
/// still showed the factory value after the chip was pressed, and a carried setting never reached the chip.
#[test]
fn every_switch_a_settings_row_holds_shows_on_the_row_and_comes_back_from_it() {
    let cases = [
        HeldSwitch {
            name: "the snap in a sketch",
            fixture: Fixture::LineInSketch,
            switch: key!("wb-snap"),
            page: key!("wb-sketch"),
            row: key!("settings-snap-on"),
        },
        HeldSwitch {
            name: "the snap on a part",
            fixture: Fixture::Block,
            switch: key!("wb-snap"),
            page: key!("wb-sketch"),
            row: key!("settings-snap-on"),
        },
        HeldSwitch {
            name: "the ties laid while drawing",
            fixture: Fixture::LineInSketch,
            switch: key!("wb-auto-constraints"),
            page: key!("wb-sketch"),
            row: key!("settings-auto-constrain"),
        },
        HeldSwitch {
            name: "the badges of the constraints",
            fixture: Fixture::LineInSketch,
            switch: key!("sk-show-constraints"),
            page: key!("wb-sketch"),
            row: key!("sk-show-constraints"),
        },
        HeldSwitch {
            name: "the check of the interferences",
            fixture: Fixture::TwoBlocksInAssembly,
            switch: key!("tree-interference"),
            page: key!("wb-assembly"),
            row: key!("settings-show-interference"),
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = crate::start("settings-held-switch");
        case.fixture.build(&mut driver).expect("the document is built");
        let switch = driver.say(case.switch);
        let row = driver.say(case.row);
        let first = ticked_at(&driver, &switch, Side::Window);
        let Some(first) = first else {
            faults.push(format!("{}: no switch {switch:?} stands in the window", case.name));
            driver.quit();
            continue;
        };
        let other = if first == Switched::On { Switched::Off } else { Switched::On };
        press_at(&mut driver, &switch, Side::Window).expect("the switch is pressed");
        driver.settings_page(case.page).expect("the page of the settings");
        let shown = ticked_at(&driver, &row, Side::Settings);
        if shown != Some(other) {
            faults.push(format!("{}: the switch went {other:?}, its row {row:?} shows {shown:?}", case.name));
        }
        press_at(&mut driver, &row, Side::Settings).expect("the row is pressed");
        let back = ticked_at(&driver, &switch, Side::Window);
        if back != Some(first) {
            faults.push(format!("{}: the row went back to {first:?}, the switch shows {back:?}", case.name));
        }
        driver.close_settings_if_open().expect("the settings closed");
        driver.quit();
    }
    assert!(faults.is_empty(), "the switches the settings hold: {faults:#?}");
}

/// THE CHECK FOR UPDATES OFFERS ITS FIVE VARIANTS IN A DROPPING LIST, which fits the page whatever its width: on the
/// page of the system, the list of the row shows the choice the settings hold ("Never") and drops the five - at start,
/// daily, weekly, monthly, never; a variant chosen in it is what the settings hold. Reported behaviour: the five laid
/// side by side ran past the right edge of the page, the last cut off.
#[test]
fn the_check_for_updates_offers_its_five_variants_in_a_dropping_list() {
    let mut driver = crate::updates::started_as("settings-updates-list", crate::updates::CopyKind::Release);
    driver.settings_page(key!("settings-sec-system")).expect("the page of the system");
    let never = driver.say(key!("settings-updates-never"));
    let daily = driver.say(key!("settings-updates-daily"));
    let mut faults = Vec::new();
    match driver.list_showing(&never) {
        Some(list) => {
            let popup = driver.popup_opened(list.center()).expect("the list opens");
            let offered: Vec<String> = popup.into_iter().filter_map(|node| node.label).collect();
            for variant in [
                key!("settings-updates-at-start"),
                key!("settings-updates-daily"),
                key!("settings-updates-weekly"),
                key!("settings-updates-monthly"),
                key!("settings-updates-never"),
            ] {
                let words = driver.say(variant);
                if !offered.contains(&words) {
                    faults.push(format!("the list offers no {words:?}: {offered:?}"));
                }
            }
            driver.click(list.center()).expect("the list closed");
        }
        None => faults.push(format!("no list of the page shows {never:?}")),
    }
    driver.choose_in_list(qymcad_harness::ListChoice { showing: &never, choice: &daily }).expect("daily chosen");
    driver.settle().expect("settled");
    let every = driver.harness().settings().map(|settings| settings.update.every);
    if every != Some(qymcad_settings::UpdateEvery::Daily) {
        faults.push(format!("chosen daily, the settings hold {every:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The triangles the standing bodies of the document are drawn in.
fn drawn_triangles(driver: &Driver) -> usize {
    driver
        .harness()
        .read(|read| {
            read.derived()
                .bodies()
                .values()
                .filter(|body| body.consumed_by.is_none())
                .map(|body| body.built.mesh().triangles().len())
                .sum()
        })
        .unwrap_or(0)
}

/// THE DENSITY OF THE MESHES IS CHOSEN IN THE SETTINGS AND THE BODIES ARE DRAWN AGAIN AT IT: on the page of the system
/// the row "Body mesh density" lays its three choices on its line; "Fine" pressed, the cylinder of the document is
/// drawn in more triangles than at the normal density it opened at, and "Draft" in fewer. Reported behaviour: the
/// precision kept in the document made bodies angular whatever was chosen.
#[test]
fn the_density_of_the_meshes_is_chosen_in_the_settings_and_the_bodies_are_drawn_again_at_it() {
    let mut driver = crate::start("settings-mesh-density");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    driver.settle().expect("the program comes to rest");
    let normal = drawn_triangles(&driver);
    let mut counts = Vec::new();
    for choice in [key!("quality-fine"), key!("quality-draft")] {
        driver.settings_page(key!("settings-sec-system")).expect("the page of the system");
        let words = driver.say(choice);
        let button = settings_buttons(&driver, &words).into_iter().next().expect("the choice of the density");
        driver.click(button.center()).expect("the choice pressed");
        driver.close_settings_if_open().expect("the settings closed");
        driver.settle().expect("the bodies drawn again");
        counts.push(drawn_triangles(&driver));
    }
    driver.quit();
    assert!(normal > 0, "GUARD: the cylinder is drawn");
    assert!(
        counts.first().is_some_and(|fine| *fine > normal) && counts.last().is_some_and(|draft| *draft < normal),
        "the cylinder drawn in {normal} triangles at the normal density, then fine and draft: {counts:?}"
    );
}

/// Whether the settings window shows a widget reading `words`.
fn shown_in_settings(driver: &Driver, words: &str) -> bool {
    let Ok(window) = driver.settings_window() else { return false };
    driver.widgets(words).into_iter().filter_map(|node| node.bounds).any(|rect| window.contains(rect.center()))
}

/// A GROUP OF ONE ROW IS NAMED BY ITS ROW ALONE AND THE LIST HOLDS PAGES ALONE: on the page of the panels the one row
/// of the buttons of the bars stands with no heading of its group over it, and the list of pages lists no group of any
/// page - not the theme under the appearance, not the picking of faces under the Part. Reported behaviour: "Bar buttons" stood twice,
/// a heading over a row of the same name; the list of pages held their groups as sub-items.
#[test]
fn a_group_of_one_row_is_named_by_its_row_alone() {
    let mut driver = crate::start("settings-one-row-groups");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let group = driver.say(key!("settings-group-bar-buttons"));
    let group_shown = shown_in_settings(&driver, &group);
    let face_pick = driver.say(key!("settings-group-face-pick"));
    let face_pick_shown = shown_in_settings(&driver, &face_pick);
    let panels = driver.say(key!("settings-sec-panels"));
    let page_shown = shown_in_settings(&driver, &panels);
    let theme = driver.say(key!("settings-group-theme"));
    let theme_listed = shown_in_settings(&driver, &theme);
    driver.quit();
    assert!(
        page_shown && !group_shown && !face_pick_shown && !theme_listed,
        "the page shown {page_shown}, the group {group:?} shown {group_shown}, {face_pick:?} listed {face_pick_shown}, \
         {theme:?} listed {theme_listed}"
    );
}

/// THE PAGES ARE MARKED AND STAY AT HAND WITH THE LIST FOLDED: the page of the theme spread over the whole window, the
/// folded strip shows the mark of every page; a click on the mark of the system opens the page of the system, as the
/// folded lists of the settings of other programs keep their pages.
#[test]
fn the_pages_are_marked_and_stay_at_hand_with_the_list_folded() {
    let mut driver = crate::start("settings-marks");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    let expand = driver.say(key!("settings-expand"));
    driver.press_words(&expand).expect("the page spread over the window");
    driver.settle().expect("the program comes to rest");
    let mark = egui_phosphor::regular::CPU;
    let at = driver.settings_window().ok().and_then(|window| {
        driver.widgets(mark).into_iter().filter_map(|node| node.bounds).find(|rect| window.contains(rect.center()))
    });
    if let Some(rect) = at {
        driver.click(rect.center()).expect("the mark of the system clicked");
        driver.settle().expect("the program comes to rest");
    }
    let system = driver.say(key!("settings-sec-system"));
    let opened = shown_in_settings(&driver, &system);
    driver.quit();
    assert!(at.is_some() && opened, "the mark of the system at {at:?}, its page opened {opened}");
}
