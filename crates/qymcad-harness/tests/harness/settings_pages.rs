//! The pages of the settings that are pages of their own, driven by hand in real frames: the colour schemes copied,
//! edited, written, renamed and deleted on their page; the icon themes turned on, ordered, turned off and inspected on
//! theirs; "Expand" gives such a page the whole window and Esc gives the list of the pages back.

use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_phrase::{Key, key};
use qymcad_settings::Switched;

pub(crate) use crate::settings_rows::{Side, press_at, ticked_at};

mod rows;

/// The scheme the settings name.
fn scheme_named(driver: &Driver) -> String {
    driver.harness().settings().map(|settings| settings.appearance.scheme.as_str().to_owned()).unwrap_or_default()
}

/// The files of the person's folder of schemes.
fn scheme_files(driver: &Driver) -> Vec<String> {
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::Scheme));
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .map(Iterator::collect)
        .unwrap_or_default();
    names.sort();
    names
}

/// A COPY OF A BUILT-IN SCHEME IS MADE, EDITED AND DELETED ON ITS PAGE, as the released page did it: "Make my own copy"
/// under the dark scheme writes "Dark (copy)" to the person's folder, chooses it and opens its editor (the name, light
/// or dark, the colours by group) and named after its title; renamed, its one file moves along with the title, as the
/// released page did; "Delete scheme" removes the file and the
/// dark scheme is chosen again. Red before: the page listed the built-in schemes only, with no button under them.
#[test]
fn a_copy_of_a_built_in_scheme_is_made_renamed_and_deleted_on_its_page() {
    let mut driver = crate::start("settings-scheme-copy");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    assert_eq!(scheme_named(&driver), "dark", "GUARD: a fresh home runs the dark scheme");
    driver.press(key!("scheme-duplicate")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let copy = scheme_named(&driver);
    assert_ne!(copy, "dark", "the copy is chosen");
    assert_eq!(scheme_files(&driver), vec![format!("{copy}.ron")], "the copy is written under its title");
    let copy_name = driver.say(key!("scheme-dark"));
    let listed = format!("{} {copy_name} (copy)", egui_phosphor::regular::PENCIL_SIMPLE);
    assert!(!driver.widgets(&listed).is_empty(), "the copy is listed as {listed:?}");
    assert!(!driver.widgets(&driver.say(key!("scheme-name"))).is_empty(), "the editor of the copy is open");
    let field = driver.field_after(&driver.say(key!("scheme-name"))).and_then(|node| node.bounds).expect("the name");
    driver.click(field.center()).expect("the name is clicked");
    driver.replace_text("Workshop").expect("a name is typed");
    driver.press(key!("scheme-rename")).expect("Rename");
    driver.settle().expect("the program comes to rest");
    assert_eq!(scheme_named(&driver), "Workshop", "the renamed scheme is not chosen under the id of its name");
    let renamed = format!("{} Workshop", egui_phosphor::regular::PENCIL_SIMPLE);
    assert!(!driver.widgets(&renamed).is_empty(), "the copy is listed by its new name");
    assert_eq!(scheme_files(&driver), vec!["Workshop.ron".to_owned()], "the file did not move with the title");
    driver.press(key!("scheme-delete")).expect("Delete scheme");
    driver.settle().expect("the program comes to rest");
    assert_eq!(scheme_named(&driver), "dark", "the dark scheme is chosen again");
    assert!(scheme_files(&driver).is_empty(), "the file is removed: {:?}", scheme_files(&driver));
    driver.quit();
}

/// A COLOUR OF THE ICONS EDITED IN THE SCHEME SHOWN REPAINTS THE ICONS AT ONCE: a copy of the dark scheme made, its
/// group "Icons" opened and the colour of the icon outline dragged in its picker - the icons of the window are drawn
/// in the new colour in the next frame, before the scheme is written. Reported behaviour: the icons kept their colours
/// until the scheme was saved, another chosen and this one chosen again.
#[test]
fn a_colour_of_the_icons_edited_in_the_scheme_shown_repaints_the_icons_at_once() {
    let mut driver = crate::start("settings-scheme-icon-colour");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    driver.press(key!("scheme-duplicate")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let painted = |driver: &Driver| {
        qymcad_icons::IconId::ALL.iter().map(|id| driver.harness().icon_svg(*id)).collect::<Vec<Option<Vec<u8>>>>()
    };
    let before = painted(&driver);
    // the group of the colours of the icons, the last of the editor, wheeled into sight and opened
    let group = driver.say(key!("scheme-group-icons"));
    let header = page_button(&mut driver, &group);
    driver.click(header.center()).expect("the group opened");
    driver.settle().expect("the program comes to rest");
    // the row says the role and its token, as the authors of themes write it; wheeled into sight in its turn
    let outline = format!("{} (--icon-stroke)", driver.say(key!("scheme-color-icon-stroke")));
    let caption = (0..40)
        .find_map(|_| {
            let settings = settings_rect(&driver);
            let seen = driver
                .widgets(&outline)
                .into_iter()
                .filter_map(|node| node.bounds)
                .find(|rect| rect.min.y > settings.min.y + 40.0 && rect.max.y < settings.max.y - 8.0);
            if seen.is_none() {
                let over_page = egui::pos2(settings.center().x + PAGES_LIST / 2.0, settings.center().y);
                driver.wheel(over_page, -3.0).expect("the page is wheeled");
                driver.settle().expect("the program comes to rest");
            }
            seen
        })
        .expect("the colour of the icon outline is listed");
    // the colour button stands before its caption on the row
    let button = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter_map(|node| node.bounds)
        .filter(|rect| (rect.center().y - caption.center().y).abs() < 4.0 && rect.max.x <= caption.min.x)
        .max_by(|a, b| a.max.x.total_cmp(&b.max.x))
        .expect("the colour button of the icon outline");
    driver.click(button.center()).expect("the picker opened");
    driver.settle().expect("the program comes to rest");
    // the first number of the picker, its red, dragged to the right
    let red = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "SpinButton")
        .find_map(|node| node.bounds)
        .expect("the numbers of the picker");
    let path = DragPath {
        from: red.center(),
        to: red.center() + egui::vec2(60.0, 0.0),
        button: Button::Primary,
        steps: Some(6),
    };
    driver.drag(&path).expect("the red dragged");
    driver.settle().expect("the program comes to rest");
    let after = painted(&driver);
    let stroke = driver.harness().palette().map(|palette| palette.colour(qymcad_scheme::Role::IconStroke));
    driver.quit();
    let repainted = (0..after.len()).filter(|&at| before.get(at) != after.get(at)).count();
    assert!(repainted > 0, "the outline of the icons is {stroke:?} now, and no icon of {} is drawn anew", after.len());
}

/// THE FOLDERS OF THE SCHEMES AND OF THE ICON THEMES ARE SHOWN FROM THEIR PAGES: on the page of the appearance
/// "Open the folder of schemes" and "Open the folder of icon themes" each make the person's folder of that kind, absent
/// in a fresh home, and ask the system to show it. Reported behaviour: the settings had no such button, and the person
/// had to be told where to put a scheme or a theme of their own.
#[test]
fn the_folders_of_the_schemes_and_of_the_icon_themes_are_shown_from_their_pages() {
    let mut driver = crate::start("settings-resource-folders");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    let home = Home::under(driver.home().path().to_path_buf());
    let mut faults = Vec::new();
    for asked in [
        Shown { button: key!("settings-open-schemes"), kind: ResourceKind::Scheme },
        Shown { button: key!("settings-open-icon-themes"), kind: ResourceKind::IconTheme },
    ] {
        let folder = home.folder(Folder::Resource(asked.kind));
        let absent = !folder.exists();
        let pressed = driver.press(asked.button);
        driver.settle().expect("the program comes to rest");
        let shown = driver.harness().os().opened().contains(&qymcad_home::OsTarget::Folder { path: folder.clone() });
        if !absent || pressed.is_err() || !shown || !folder.is_dir() {
            faults.push(format!(
                "{:?}: absent before {absent}, pressed {pressed:?}, shown {shown}, made {}",
                asked.kind,
                folder.is_dir()
            ));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A button that shows a folder of resources, and their kind.
struct Shown {
    button: Key,
    kind: ResourceKind,
}

/// "EXPAND" GIVES A PAGE OF ITS OWN THE WHOLE WINDOW AND ESC GIVES THE LIST BACK: on the page of the theme the list of
/// the pages stands beside it; "Expand" folds the list away (no page of the list in the window), and Esc brings it
/// back. A page of plain rows (General) has no "Expand". Red before: no page had the button.
#[test]
fn expand_gives_the_page_the_whole_window_and_esc_gives_the_list_back() {
    let mut driver = crate::start("settings-expand");
    driver.settings_page(key!("settings-sec-general")).expect("the general page");
    let expand = driver.say(key!("settings-expand"));
    let button = |driver: &Driver| {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == "Button" && node.label.as_deref().is_some_and(|label| label.contains(&expand)))
            .find_map(|node| node.bounds)
    };
    assert!(button(&driver).is_none(), "the general page has no Expand");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the theme");
    let listed = |driver: &Driver| !driver.widgets(&driver.say(key!("settings-sec-files"))).is_empty();
    assert!(listed(&driver), "GUARD: the list of the pages stands beside the page");
    let at = button(&driver).expect("the page of the theme has Expand");
    driver.click(at.center()).expect("Expand is pressed");
    driver.settle().expect("the program comes to rest");
    assert!(!listed(&driver), "the list of the pages is folded away");
    driver.key(egui::Key::Escape).expect("Esc");
    driver.settle().expect("the program comes to rest");
    assert!(listed(&driver), "Esc gives the list back");
    driver.quit();
}

/// The ids of the icon themes the settings turn on, the first asked first.
fn themes_on(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .settings()
        .map(|settings| settings.appearance.icons.active.iter().map(|id| id.as_str().to_owned()).collect())
        .unwrap_or_default()
}

/// The button whose words hold `words`, inside the settings window's page.
fn button_holding(driver: &Driver, words: &str) -> Option<egui::Rect> {
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button" && node.label.as_deref().is_some_and(|label| label.contains(words)))
        .find_map(|node| node.bounds)
}

/// THE ICON THEMES ARE TURNED ON, INSPECTED AND TURNED OFF ON THEIR PAGE, as the released manager did it: the built-in
/// Flat stands among the installed themes with "Activate"; activated, it is the theme the settings ask first and its
/// gallery draws its icons; "Deactivate" puts it back among the installed themes, turned off. Red before: the page
/// only wrote the cascade, with no button.
#[test]
fn an_icon_theme_is_turned_on_inspected_and_turned_off_on_its_page() {
    let mut driver = crate::start("settings-icon-themes");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the icons");
    assert!(themes_on(&driver).iter().all(|id| id != "flat"), "GUARD: a fresh home has Flat off");
    let activate = driver.say(key!("icontheme-mgr-activate-btn"));
    let at = button_holding(&driver, &activate).expect("Flat offers Activate");
    driver.click(at.center()).expect("Activate is pressed");
    driver.settle().expect("the program comes to rest");
    assert_eq!(themes_on(&driver), vec!["flat".to_owned()], "Flat is asked first");
    // the icon manager stands under the theme on the page of the appearance: its gallery tab is scrolled into sight
    let gallery = driver.say(key!("icontheme-mgr-tab-gallery"));
    let tab = page_button(&mut driver, &gallery);
    driver.click(tab.center()).expect("the gallery");
    driver.settle().expect("the program comes to rest");
    let pictures = driver.harness().seen().nodes.iter().filter(|node| node.role == "Image").count();
    assert!(pictures > 20, "the gallery draws the icons of Flat: {pictures} pictures");
    // Deactivate of Flat in the cascade, above the gallery: scrolled into sight as well
    let minus = page_button(&mut driver, egui_phosphor::regular::MINUS);
    driver.click(minus.center()).expect("Deactivate is pressed");
    driver.settle().expect("the program comes to rest");
    assert!(themes_on(&driver).is_empty(), "Flat is off again: {:?}", themes_on(&driver));
    assert!(button_holding(&driver, &activate).is_some(), "Flat offers Activate again");
    driver.quit();
}

/// The rectangle of the settings window.
fn settings_rect(driver: &Driver) -> egui::Rect {
    let title = driver.say(key!("win-settings"));
    driver.window(&title).expect("the settings window is open")
}

/// The labels showing `words` outside the settings window: the panels of the window behind it.
fn outside_settings(driver: &Driver, words: &str) -> Vec<egui::Rect> {
    let settings = settings_rect(driver);
    driver
        .widgets(words)
        .into_iter()
        .filter_map(|node| node.bounds)
        .filter(|rect| !settings.contains(rect.center()))
        .collect()
}

/// The tile of the diagram naming `words`: its label inside the settings window.
fn tile(driver: &Driver, words: &str) -> egui::Rect {
    let settings = settings_rect(driver);
    driver
        .widgets(words)
        .into_iter()
        .filter(|node| node.role == "Label")
        .filter_map(|node| node.bounds)
        .find(|rect| settings.contains(rect.center()))
        .unwrap_or_else(|| panic!("the diagram has the tile {words:?}"))
}

/// THE DIAGRAM OF THE WINDOW MOVES AND HIDES THE PANELS OF THE WINDOW, as the released page did it: the eye of the
/// tile of the properties hides the panel of the properties in the window; the tile of the tree dropped on the lower
/// half of the tile of the properties takes the tree to the right edge, under it. Red before: the page of the panels
/// had no diagram.
#[test]
fn the_diagram_of_the_window_hides_and_moves_a_panel_of_the_window() {
    let mut driver = crate::start("settings-layout-diagram");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let props = driver.say(key!("panel-props"));
    // the panel of the properties shows the card of the part worked in, its name field's caption among it
    let heading = driver.say(key!("pp-name"));
    assert!(!outside_settings(&driver, &heading).is_empty(), "GUARD: the panel of the properties is in the window");
    let props_tile = tile(&driver, &props);
    let eye = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button" && node.label.as_deref() == Some(egui_phosphor::regular::EYE))
        .filter_map(|node| node.bounds)
        .min_by(|a, b| a.center().distance(props_tile.center()).total_cmp(&b.center().distance(props_tile.center())))
        .expect("the tile of the properties has its eye");
    driver.click(eye.center()).expect("the eye is pressed");
    driver.settle().expect("the program comes to rest");
    assert!(outside_settings(&driver, &heading).is_empty(), "the eye hides the panel of the properties");
    let eye_back = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button" && node.label.as_deref() == Some(egui_phosphor::regular::EYE_SLASH))
        .find_map(|node| node.bounds)
        .expect("the hidden tile shows a crossed eye");
    driver.click(eye_back.center()).expect("the crossed eye is pressed");
    driver.settle().expect("the program comes to rest");
    assert!(!outside_settings(&driver, &heading).is_empty(), "the eye shows the panel again");
    let tree_heading = driver.say(key!("tree-title"));
    let before = outside_settings(&driver, &tree_heading).first().copied().expect("GUARD: the tree is in the window");
    let from = tile(&driver, &driver.say(key!("panel-tree"))).center();
    let onto = tile(&driver, &props);
    let to = egui::pos2(onto.center().x, onto.center().y + 40.0);
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the tile is carried");
    driver.settle().expect("the program comes to rest");
    let after = outside_settings(&driver, &tree_heading).first().copied().expect("the tree is still shown");
    assert!(
        after.center().x > 640.0 && before.center().x < 640.0,
        "the tree went from {before:?} to the right: {after:?}"
    );
    driver.quit();
}

/// "RESTORE THE DEFAULT LAYOUT" PUTS BACK THE PLACES AND THE LOOK OF THE BAR, as the released button did it (the
/// places of the panels and the record of the bar's look both back to their factory values): one line of buttons
/// chosen and the properties hidden on the diagram, the button gives two lines and the properties back. Red before: the
/// button put back the places alone and the bar kept one line.
#[test]
fn restoring_the_default_layout_puts_back_the_look_of_the_bar_too() {
    let mut driver = crate::start("settings-layout-restore");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let lines = |driver: &Driver| driver.harness().settings().map(|settings| settings.layout.bar.lines);
    let factory = lines(&driver);
    let one_line = driver.say(key!("settings-bar-lines-one"));
    let one = page_button(&mut driver, &one_line);
    driver.click(one.center()).expect("One line is chosen");
    driver.settle().expect("the program comes to rest");
    assert_ne!(lines(&driver), factory, "GUARD: one line of buttons is kept");
    let props_tile = tile(&driver, &driver.say(key!("panel-props")));
    let eye = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Button" && node.label.as_deref() == Some(egui_phosphor::regular::EYE))
        .filter_map(|node| node.bounds)
        .min_by(|a, b| a.center().distance(props_tile.center()).total_cmp(&b.center().distance(props_tile.center())))
        .expect("the tile of the properties has its eye");
    driver.click(eye.center()).expect("the eye is pressed");
    driver.settle().expect("the program comes to rest");
    let places = |driver: &Driver| driver.harness().settings().map(|settings| settings.layout.places.len());
    assert_eq!(places(&driver), Some(1), "GUARD: the hidden properties are kept");
    let restore_words = driver.say(key!("settings-layout-reset"));
    let restore = page_button(&mut driver, &restore_words);
    driver.click(restore.center()).expect("Restore the default layout");
    driver.settle().expect("the program comes to rest");
    assert_eq!(places(&driver), Some(0), "the places are back");
    assert_eq!(lines(&driver), factory, "the look of the bar is back");
    driver.quit();
}

/// The places of the panels the settings keep, as the shell reads them.
fn kept_places(driver: &Driver) -> std::collections::BTreeMap<qymcad_settings::PanelKey, qymcad_shell::PanelPlace> {
    let records = driver.harness().settings().map(|settings| settings.layout.places.clone()).unwrap_or_default();
    qymcad_shell::SavedLayout::from_settings(&records).places().clone()
}

/// The place the settings keep for the panel `key`.
fn kept(driver: &Driver, key: &str) -> Option<qymcad_shell::PanelPlace> {
    kept_places(driver).get(&qymcad_settings::PanelKey(key.to_owned())).cloned()
}

/// The tab of the dock naming `words`, outside the settings window when it stands open.
fn dock_tab(driver: &Driver, words: &str) -> egui::Rect {
    driver
        .widgets(words)
        .into_iter()
        .filter(|node| node.role == "Button")
        .find_map(|node| node.bounds)
        .unwrap_or_else(|| panic!("the dock shows the tab {words:?}"))
}

/// A PANEL CARRIED BY ITS TAB in the layout edited by hand, in real frames at the pace of a hand: the dock holds a
/// place it is over for a moment before it takes another, so a hand that flies past a container is not read as aiming
/// at it.
fn carry_tab(driver: &mut Driver, words: &str, to: egui::Pos2) {
    let from = dock_tab(driver, words).center();
    let path = DragPath { from, to, button: Button::Primary, steps: Some(40) };
    driver.drag_seen(&path, egui::Modifiers::NONE, |_| {}).expect("the tab is carried");
    driver.settle().expect("the program comes to rest");
}

/// THE LAYOUT IS EDITED BY HAND IN THE WINDOW AND THE DIAGRAM SHOWS THE SAME: "Edit the layout" ticked in the menu of
/// the panels gives every movable panel a tab; the tree carried onto the middle of the properties stands as their
/// tab, and the diagram of the settings draws the two as one tile; carried onto the left edge of the view it takes a
/// strip of its own at the left; let go between the middle and the edge of the view it floats in a window, where the
/// layout fixed again draws it; the diagram names it with the window's mark; "Restore the default layout" puts it back
/// and keeps no place. Red before: the menu had no such tick and the shell no dock.
#[test]
fn the_layout_is_edited_in_the_window_and_the_diagram_shows_the_same() {
    let mut driver = crate::start("layout-edit-window");
    driver.menu(&[key!("menu-view"), key!("menu-panels"), key!("layout-edit")]).expect("Edit the layout is ticked");
    driver.settle().expect("the program comes to rest");
    let tree = driver.say(key!("panel-tree"));
    let props = driver.say(key!("panel-props"));
    let _tabbed = dock_tab(&driver, &props);
    let onto = driver.harness().panel_laid("props").expect("the properties are drawn");
    carry_tab(&mut driver, &tree, onto.center());
    let place = kept(&driver, "tree").expect("the tree is kept where it went");
    assert_eq!(place.tab, Some(qymcad_settings::PanelKey("props".to_owned())), "a tab of the properties: {place:?}");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let _one_tile = tile(&driver, &format!("{props}, {tree}"));
    driver.close_settings_if_open().expect("the settings close");
    driver.settle().expect("the program comes to rest");
    let view = driver.harness().panel_laid("viewport").expect("the view is drawn");
    carry_tab(&mut driver, &tree, egui::pos2(view.min.x + 12.0, view.center().y));
    // the left edge of the view, after the bar of the tools, is where the tree was registered: no record is kept
    let place = kept(&driver, "tree");
    let at_left = |place: &qymcad_shell::PanelPlace| {
        place.edge == qymcad_shell::Edge::Left && place.tab.is_none() && place.float.is_none()
    };
    assert!(place.as_ref().is_none_or(at_left), "the tree stands alone at the left: {place:?}");
    let laid = driver.harness().panel_laid("tree").expect("the tree is drawn");
    assert!(laid.center().x < view.center().x, "the tree stands left of the view: {laid:?} {view:?}");
    let view = driver.harness().panel_laid("viewport").expect("the view is drawn");
    carry_tab(&mut driver, &tree, egui::pos2(view.center().x + view.width() * 0.19, view.center().y));
    let place = kept(&driver, "tree").expect("the tree is kept where it went");
    assert!(place.float.is_some() && place.tab.is_none(), "the tree floats in a window: {place:?}");
    let window = place.float.unwrap_or(egui::Rect::NOTHING);
    driver.menu(&[key!("menu-view"), key!("menu-panels"), key!("layout-edit")]).expect("Edit the layout is unticked");
    driver.settle().expect("the program comes to rest");
    assert!(driver.widgets(&tree).iter().all(|node| node.role != "Button"), "the fixed layout shows no tabs");
    let laid = driver.harness().panel_laid("tree").expect("the tree is drawn in its window");
    assert!(window.contains_rect(laid), "the fixed layout draws the tree in its window {window:?}: {laid:?}");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let floating = format!("{}  {tree}", egui_phosphor::regular::APP_WINDOW);
    let _tile = tile(&driver, &floating);
    let restore_words = driver.say(key!("settings-layout-reset"));
    let restore = page_button(&mut driver, &restore_words);
    driver.click(restore.center()).expect("Restore the default layout");
    driver.settle().expect("the program comes to rest");
    assert!(kept_places(&driver).is_empty(), "no place is kept: {:?}", kept_places(&driver));
    let _docked = tile(&driver, &tree);
    driver.quit();
}

/// The button of the settings window whose words are exactly `words`, top to bottom.
pub(crate) fn settings_buttons(driver: &Driver, words: &str) -> Vec<egui::Rect> {
    let settings = settings_rect(driver);
    let mut found: Vec<egui::Rect> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role != "Label" && node.label.as_deref() == Some(words))
        .filter_map(|node| node.bounds)
        .filter(|rect| settings.contains(rect.center()))
        .collect();
    found.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    found
}

/// The width of the list of pages at the left of the settings window, points: a press on the page lands right of it.
const PAGES_LIST: f32 = 180.0;

/// THE BUTTON OF THE PAGE (not of the list of pages) whose words are exactly `words`, the page wheeled down from where
/// it stands, then from its top, until it is in sight: the first, top to bottom.
pub(crate) fn page_button(driver: &mut Driver, words: &str) -> egui::Rect {
    for turn in 0..80 {
        if turn == 40 {
            let settings = settings_rect(driver);
            let over_page = egui::pos2(settings.center().x + PAGES_LIST / 2.0, settings.center().y);
            driver.wheel(over_page, 400.0).expect("the page is wheeled to its top");
            driver.settle().expect("the program comes to rest");
        }
        let settings = settings_rect(driver);
        let seen = |rect: &egui::Rect| {
            rect.min.x > settings.min.x + PAGES_LIST
                && rect.min.y > settings.min.y + 40.0
                && rect.max.y < settings.max.y - 8.0
        };
        if let Some(rect) = settings_buttons(driver, words).into_iter().find(seen) {
            return rect;
        }
        let over_page = egui::pos2(settings.center().x + PAGES_LIST / 2.0, settings.center().y);
        driver.wheel(over_page, -3.0).expect("the page is wheeled");
        driver.settle().expect("the program comes to rest");
    }
    panic!("the page shows no button {words:?}")
}

/// The buttons of the Sketch's bar as the person set them.
fn sketch_set(driver: &Driver) -> Option<qymcad_settings::BarSet> {
    let code = qymcad_settings::WorkbenchCode::new("sketch").expect("a code");
    driver.harness().settings().and_then(|settings| settings.layout.bar_sets.get(&code).cloned())
}

/// THE BUTTONS OF A WORKBENCH'S BAR ARE PUT INTO "MORE", MOVED AND PUT BACK ON THE PAGE OF THE PANELS, as the released
/// fold of a workbench's bar did it: under the Sketch's fold "In More" on the first row puts it into "More"; the second
/// row dragged onto the upper half of the first stands before it; "Restore the standard set" leaves no record of the
/// Sketch's bar. Red before: the page drew no list of the buttons.
#[test]
fn the_buttons_of_a_bar_are_put_into_more_moved_and_put_back_on_the_page_of_the_panels() {
    let mut driver = crate::start("settings-bar-buttons");
    // the buttons of the bars on the page of the panels, their one row named once, with no heading of a group over it
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    let sketch = driver.say(key!("wb-sketch"));
    let fold = page_button(&mut driver, &sketch);
    driver.click(fold.center()).expect("the fold opens");
    driver.settle().expect("the program comes to rest");
    assert!(sketch_set(&driver).is_none(), "GUARD: a fresh home keeps no set of the Sketch's bar");
    let more = driver.say(key!("settings-bar-in-more"));
    let first = page_button(&mut driver, &more);
    driver.click(first.center()).expect("In More is pressed");
    driver.settle().expect("the program comes to rest");
    let set = sketch_set(&driver).expect("the Sketch's bar is set");
    assert_eq!(set.in_more.len(), 1, "one button is in More: {set:?}");
    let moved = set.in_more.first().cloned().unwrap_or_default();
    let rows: Vec<egui::Rect> =
        settings_buttons(&driver, &more).into_iter().filter(|rect| (rect.min.y - first.min.y).abs() > 1.0).collect();
    let lower = *rows.iter().find(|rect| rect.min.y > first.min.y).expect("a row under the first");
    let upper = first;
    // the name of a row, right of its grip: the fold's rows stand indented under its header
    let grip = |row: egui::Rect| egui::pos2(fold.min.x + 40.0, row.center().y);
    let from = grip(lower);
    let to = egui::pos2(grip(upper).x, upper.min.y + 2.0);
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the row is carried");
    driver.settle().expect("the program comes to rest");
    let set = sketch_set(&driver).expect("the Sketch's bar is set");
    assert_ne!(set.order.first(), Some(&moved), "the second row stands first now: {set:?}");
    assert_eq!(set.order.get(1), Some(&moved), "the first row stands second: {set:?}");
    let reset = driver.say(key!("settings-bar-reset"));
    let back =
        page_button(&mut driver, &qymcad_ui::glyph_words(egui_phosphor::regular::ARROW_COUNTER_CLOCKWISE, &reset));
    driver.click(back.center()).expect("the standard set is asked back");
    driver.settle().expect("the program comes to rest");
    assert!(sketch_set(&driver).is_none(), "the standard set leaves no record: {:?}", sketch_set(&driver));
    driver.quit();
}

/// Whether an icon of a theme of the check carries what an editor leaves in a file.
#[derive(Clone, Copy)]
pub(crate) enum Leftover {
    /// A clean file.
    None,
    /// An editor's metadata, which the checker refuses and the cleaner removes.
    EditorMetadata,
}

/// An icon of a theme of the check, filled with `fill`.
pub(crate) fn mine_icon(fill: &str, leftover: Leftover) -> String {
    let extra = match leftover {
        Leftover::None => "",
        Leftover::EditorMetadata => r#" inkscape:version="1""#,
    };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"{extra}><path fill="{fill}"/></svg>"#)
}

/// A home of the check and the folder of the theme `mine` in it.
struct ThemeHome {
    home: qymcad_harness::CheckHome,
    folder: std::path::PathBuf,
}

/// Write `text` as the icon `id` of the theme in `folder`.
pub(crate) fn write_icon(folder: &std::path::Path, id: qymcad_icons::IconId, text: &str) {
    let file = folder.join(id.file());
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder of the icon");
    std::fs::write(file, text).expect("the icon is written");
}

/// The first two icons of the program: the one written dirty, the one written good.
pub(crate) fn two_icons() -> [qymcad_icons::IconId; 2] {
    let [dirty, good, ..] = qymcad_icons::IconId::ALL else { panic!("the program has two icons") };
    [*dirty, *good]
}

/// A home of the check holding the folder theme `mine`: its first icon carrying an editor's metadata the checker
/// refuses and the cleaner removes, its second a good one.
fn home_with_folder_theme(name: &str) -> ThemeHome {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), name)
        .expect("a home of the check");
    let folder = Home::under(home.path().to_path_buf()).folder(Folder::Resource(ResourceKind::IconTheme)).join("mine");
    let [dirty, good] = two_icons();
    write_icon(&folder, dirty, &mine_icon("#123456", Leftover::EditorMetadata));
    write_icon(&folder, good, &mine_icon("#123456", Leftover::None));
    std::fs::write(folder.join("manifest.ron"), r#"(id: "mine", name: "Mine", version: "1.0")"#).expect("the manifest");
    ThemeHome { home, folder }
}

/// THE AUTHOR'S TOOLS OF A FOLDER THEME ON ITS PAGE, as the released manager and packager did it: the page says the
/// theme holds one icon with an SVG error above "Clean all icon SVGs", which rewrites the icon an editor left metadata
/// in so the checker takes it, and then says every icon passes; turned on, "Package Theme..." opens the form
/// of the manifest and "Build" writes `mine.qicons` beside the folder, a package that unpacks; "Watch this pack" ticked,
/// an icon edited on the disk is drawn as it is now without a hand on the program. What the cleaning came to stands
/// under the theme's tools, what the packing came to inside the form above "Build", neither on the line of messages.
/// Red before: the page had neither button, and nothing watched the folder; then the words went to the line of
/// messages.
#[test]
fn a_folder_theme_is_cleaned_packed_and_watched_on_its_page() {
    let ThemeHome { home, folder } = home_with_folder_theme("settings-icon-folder");
    let mut driver = Driver::start(qymcad_harness::Machine::of(home)).expect("the program starts");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the icons");
    let mine = page_button(&mut driver, "Mine");
    driver.click(mine.center()).expect("Mine is inspected");
    driver.settle().expect("the program comes to rest");
    let [dirty, good] = two_icons();
    let dirty_file = folder.join(dirty.file());
    let check = |file: &std::path::Path| {
        qymcad_icons::check_svg(&std::fs::read(file).expect("the icon"), qymcad_icons::SvgUse::Icon).is_ok()
    };
    assert!(!check(&dirty_file), "GUARD: the dirty icon is refused");
    let clean = qymcad_ui::glyph_words(egui_phosphor::regular::BROOM, &driver.say(key!("icontheme-mgr-clean-all")));
    let at = page_button(&mut driver, &clean);
    // the page says the theme holds an icon refused before the button that cleans it
    let refused = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("icontheme-mgr-hygiene-warning"))
            .with("count", qymcad_phrase::Arg::Text("1".to_owned())),
    );
    let warned = said_on_the_page_alone(&driver, &refused);
    assert!(warned.max.y <= at.min.y + 1.0, "the warning of the theme stands above Clean: {warned:?} {at:?}");
    driver.click(at.center()).expect("Clean is pressed");
    driver.settle().expect("the program comes to rest");
    assert!(check(&dirty_file), "the icon is cleaned on the disk");
    said_on_the_page_alone(&driver, &driver.say(key!("icontheme-mgr-hygiene-clean")));
    let cleaned = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("icontheme-mgr-clean-summary"))
            .with("count", qymcad_phrase::Arg::Count(1))
            .with("failed", qymcad_phrase::Arg::Count(0)),
    );
    said_on_the_page_alone(&driver, &cleaned);
    let activate =
        qymcad_ui::glyph_words(egui_phosphor::regular::PLUS, &driver.say(key!("icontheme-mgr-activate-btn")));
    let row = page_button(&mut driver, "Mine");
    let at = settings_buttons(&driver, &activate)
        .into_iter()
        .find(|rect| (rect.center().y - row.center().y).abs() < 4.0)
        .expect("Mine offers Activate");
    driver.click(at.center()).expect("Mine is turned on");
    driver.settle().expect("the program comes to rest");
    assert_eq!(themes_on(&driver), vec!["mine".to_owned()], "Mine is turned on");
    let mine = page_button(&mut driver, "Mine");
    driver.click(mine.center()).expect("Mine is inspected");
    driver.settle().expect("the program comes to rest");
    let package =
        qymcad_ui::glyph_words(egui_phosphor::regular::PACKAGE, &driver.say(key!("settings-icon-package-btn")));
    let at = page_button(&mut driver, &package);
    driver.click(at.center()).expect("Package is pressed");
    driver.settle().expect("the program comes to rest");
    let build = driver.say(key!("icontheme-packager-build-btn"));
    let at = page_button(&mut driver, &build);
    driver.click(at.center()).expect("Build is pressed");
    driver.settle().expect("the program comes to rest");
    let bytes = std::fs::read(folder.with_extension("qicons")).expect("the package is written");
    assert!(qymcad_icons::unpack(&bytes).is_ok(), "the package unpacks");
    let packed = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("icontheme-packager-success"))
            // the two icons of the theme, both passing once cleaned
            .with("count", qymcad_phrase::Arg::Count(2))
            .with("path", qymcad_phrase::Arg::Text(folder.with_extension("qicons").display().to_string())),
    );
    // the button found first: finding it scrolls the page to it, and the words are measured on the page as it stands
    let build_now = page_button(&mut driver, &build);
    let words = said_on_the_page_alone(&driver, &packed);
    assert!(
        words.max.y <= build_now.min.y + 1.0,
        "the words of the packing stand above Build: {words:?} {build_now:?}"
    );
    let watch = driver.say(key!("icontheme-mgr-watch-this-pack"));
    let at = page_button(&mut driver, &watch);
    driver.click(at.center()).expect("Watch is ticked");
    driver.settle().expect("the program comes to rest");
    let before = driver.harness().icon_svg(good).expect("the icon is drawn");
    write_icon(&folder, good, &mine_icon("#654321", Leftover::None));
    let mut after = before.clone();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        driver.settle().expect("the program comes to rest");
        after = driver.harness().icon_svg(good).expect("the icon is drawn");
        if after != before {
            break;
        }
    }
    assert_ne!(after, before, "the edited icon is drawn as it is now");
    driver.quit();
}

/// WHERE `words` STAND IN THE SETTINGS WINDOW, and that the line of messages does not say them: the released manager
/// and packager said what their tools came to inside their windows.
fn said_on_the_page_alone(driver: &Driver, words: &str) -> egui::Rect {
    let settings = settings_rect(driver);
    let at = driver
        .widgets(words)
        .iter()
        .filter_map(|node| node.bounds)
        .find(|rect| settings.contains(rect.center()))
        .unwrap_or_else(|| panic!("the page says {words:?}"));
    assert!(
        driver.harness().told().iter().all(|told| told.words != words),
        "the line of messages does not say {words:?}: {:?}",
        driver.harness().told()
    );
    at
}

/// The entry of the page of the add-on named `name` in the list of pages on the left, if it is listed.
fn add_on_page_entry(driver: &Driver, name: &str) -> Option<egui::Rect> {
    let settings = settings_rect(driver);
    let entry = qymcad_ui::glyph_words(egui_phosphor::regular::PUZZLE_PIECE, name);
    settings_buttons(driver, &entry).into_iter().find(|rect| rect.center().x < settings.min.x + PAGES_LIST)
}

/// Whether the list of pages on the left holds the page of the add-on named `name`.
fn add_on_page_listed(driver: &Driver, name: &str) -> bool {
    add_on_page_entry(driver, name).is_some()
}

/// THE TICK OF AN ADD-ON BRINGS ITS PAGE AND TAKES IT AWAY AGAIN, in the running program: on the page of the add-ons
/// the Machining stands unticked and has no page; ticked, the switch is kept and its page hangs under the add-ons with
/// its row; unticked, the page leaves and the switch is kept off.
#[test]
fn the_tick_of_an_add_on_brings_its_page_and_takes_it_away_again_with_no_restart() {
    let mut driver = crate::start("settings-add-on-switch");
    driver.settings_page(key!("settings-sec-addons")).expect("the page of the add-ons");
    let name = driver.say(key!("wb-machining"));
    let code = qymcad_settings::WorkbenchCode::new("machining").expect("a code");
    let switch = |driver: &Driver| driver.harness().settings().and_then(|settings| settings.add_ons.of(&code));
    assert!(!add_on_page_listed(&driver, &name), "GUARD: off by default, the Machining has no page");
    let tick = page_button(&mut driver, &name);
    driver.click(tick.center()).expect("the Machining is ticked");
    driver.settle().expect("the program comes to rest");
    assert_eq!(switch(&driver), Some(Switched::On), "the switch is kept on");
    assert!(add_on_page_listed(&driver, &name), "its page hangs under the add-ons");
    // on its page the tick of its panel: unticked, the panel is hidden and its place kept as the add-on's alone
    let entry = add_on_page_entry(&driver, &name).expect("its page is listed");
    driver.click(entry.center()).expect("its page is opened");
    driver.settle().expect("the program comes to rest");
    let plan = driver.say(key!("cam-plan-title"));
    let panel = page_button(&mut driver, &plan);
    driver.click(panel.center()).expect("the panel of the plan is unticked");
    driver.settle().expect("the program comes to rest");
    let layout = driver.harness().settings().map(|settings| settings.layout.clone()).expect("the settings");
    let key = qymcad_settings::PanelKey("machining.plan".to_owned());
    assert!(
        layout.add_on_places.get(&code).is_some_and(|places| places.contains_key(&key)),
        "the place of its panel is kept as the add-on's: {:?}",
        layout.add_on_places
    );
    assert!(!layout.places.contains_key(&key), "and not among the program's places");
    driver.settings_page(key!("settings-sec-addons")).expect("the page of the add-ons again");
    let tick = page_button(&mut driver, &name);
    driver.click(tick.center()).expect("the Machining is unticked");
    driver.settle().expect("the program comes to rest");
    assert_eq!(switch(&driver), Some(Switched::Off), "the switch is kept off");
    assert!(!add_on_page_listed(&driver, &name), "its page left with it");
    driver.quit();
}
