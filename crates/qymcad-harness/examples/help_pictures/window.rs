//! THE SCENES OF THE WINDOW for the pictures of the help: the windows of the program, the settings and their
//! diagram of the panels, the bar of tools carried and its buttons.

use super::{
    Button, Cut, DragPath, Driver, Fixture, Path, ScreenPoint, ScreenRect, fitted, pointer_off, said, write_cut,
};

/// The block drilled through, the view fitted: the window as a person sees it with a part open.
pub(super) fn part_in_the_window(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithHole.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block with a boss and a bore down it: a sketch, an extrusion and the operations on it in the tree.
pub(super) fn part_of_three_steps(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithBossAndBore.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The part of [`part_in_the_window`] with a window opened by the menus `way` - the title of the bar, then each item -
/// named by their catalogue keys.
pub(super) fn part_with(driver: &mut Driver, way: &[qymcad_phrase::Key]) -> Result<(), String> {
    part_in_the_window(driver)?;
    driver.menu(way).map_err(said)?;
    driver.settle().map_err(said)
}

/// The part of [`part_in_the_window`] with the window of the parameters opened from the path bar.
pub(super) fn parameters_open(driver: &mut Driver) -> Result<(), String> {
    part_in_the_window(driver)?;
    let words = driver.say(qymcad_phrase::key!("wb-params"));
    driver.press_words(&words).map_err(said)?;
    driver.settle().map_err(said)
}

/// How far right of its name in the list of pages the page of the panels is scrolled over, points.
pub(super) const PAGE_RIGHT: f32 = 300.0;

/// The most rounds of calm frames waited for the page of the settings to stand still after the wheel.
pub(super) const MOST_SCROLL_ROUNDS: u32 = 30;

/// The lines of the wheel that bring the list of a workbench opened up to the top of the page, the spline in it.
pub(super) const LIST_LINES: f32 = 8.0;

/// The lines of the wheel that bring the buttons of the bar into the page of the panels.
pub(super) const PAGE_LINES: f32 = 20.0;

/// The settings at the page of the panels, the buttons of the bar of the workbench named by `bench` unfolded: its fold
/// is the one of that name in the page, right of the list of the pages, which names a page of the workbench too.
pub(super) fn buttons_of(driver: &mut Driver, bench: qymcad_phrase::Key) -> Result<(), String> {
    panels_page(driver)?;
    // the buttons of the bar stand below the fold of the page: it is scrolled down to them by the wheel over the page
    page_wheeled(driver, PAGE_LINES)?;
    fold_opened(driver, bench)?;
    // the list unfolded runs on below the page: scrolled on to show it
    page_wheeled(driver, PAGE_LINES)
}

/// The fold of the buttons of the workbench named by `bench` opened on the page of the panels: the fold of that name
/// rightmost, right of the list of the pages, which names a page of the workbench too.
pub(super) fn fold_opened(driver: &mut Driver, bench: qymcad_phrase::Key) -> Result<(), String> {
    let name = driver.say(bench);
    let fold = driver
        .widgets(&name)
        .into_iter()
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
        .ok_or("the fold of the workbench is not on the page")?;
    driver.click(fold.center()).map_err(said)
}

/// The part of [`part_in_the_window`] in the scheme named `scheme`, chosen on the page of the appearance and the
/// settings closed: a scheme that paints the whole program.
pub(super) fn painted(driver: &mut Driver, scheme: qymcad_phrase::Key) -> Result<(), String> {
    part_with(driver, &[qymcad_phrase::key!("menu-windows"), qymcad_phrase::key!("win-settings")])?;
    let page = driver.say(qymcad_phrase::key!("settings-sec-appearance"));
    driver.press_words(&page).map_err(said)?;
    let name = driver.say(scheme);
    driver.press_words(&name).map_err(said)?;
    driver.escape().map_err(said)?;
    driver.settle().map_err(said)
}

/// The settings opened over the part of [`part_in_the_window`] at the page of the keyboard.
pub(super) fn keyboard_page(driver: &mut Driver) -> Result<(), String> {
    part_in_the_window(driver)?;
    driver.settings_page(qymcad_phrase::key!("settings-sec-keyboard")).map_err(said)?;
    driver.settle().map_err(said)
}

/// The settings opened over the part of [`part_in_the_window`] at the page of the panels.
pub(super) fn panels_page(driver: &mut Driver) -> Result<(), String> {
    part_in_the_window(driver)?;
    driver.settings_page(qymcad_phrase::key!("settings-sec-panels")).map_err(said)?;
    driver.settle().map_err(said)
}

/// Where the settings window stands, as a part of the window to cut a picture by.
pub(super) fn settings_place(driver: &Driver) -> Result<ScreenRect, String> {
    let at = driver.settings_window().map_err(said)?;
    Ok(ScreenRect { min: qymcad_ui::screen_of(at.min), max: qymcad_ui::screen_of(at.max) })
}

/// The middle of the box of the diagram of the panels that writes `words`: the box within the settings window.
pub(super) fn diagram_box(driver: &Driver, words: &str) -> Result<egui::Pos2, String> {
    let place = settings_place(driver)?;
    driver
        .widgets(words)
        .into_iter()
        .filter_map(|node| node.bounds)
        .map(|at| at.center())
        .find(|at| {
            let seen = qymcad_ui::screen_of(*at);
            (place.min.x..place.max.x).contains(&seen.x) && (place.min.y..place.max.y).contains(&seen.y)
        })
        .ok_or_else(|| format!("the diagram shows no {words:?}"))
}

/// How far above the middle of the box of the properties on the diagram the tree is let go, points: on its upper
/// half, the box being 188 points tall.
pub(super) const UPPER_HALF: f32 = 60.0;

/// The frames of the carry of a panel on the diagram, the last of them with the button still held over the drop.
pub(super) const CARRY_STEPS: u32 = 8;

/// The tree carried on the diagram of the panels onto the upper half of the properties and let go there; `held` sees
/// the last frame of the way, the button still held.
pub(super) fn tree_carried(driver: &mut Driver, mut held: impl FnMut(&mut Driver)) -> Result<(), String> {
    let tree = diagram_box(driver, &driver.say(qymcad_phrase::key!("panel-tree")))?;
    let properties = diagram_box(driver, &driver.say(qymcad_phrase::key!("panel-props")))?;
    let onto = egui::pos2(properties.x, properties.y - UPPER_HALF);
    let path = DragPath { from: tree, to: onto, button: Button::Primary, steps: Some(CARRY_STEPS) };
    let mut step = 0;
    driver
        .drag_seen(&path, egui::Modifiers::NONE, |driver| {
            step += 1;
            if step == CARRY_STEPS {
                held(driver);
            }
        })
        .map_err(said)
}

/// The carry of a panel over three frames, cut by the settings window: the diagram of the panels; the tree carried
/// onto the upper half of the properties, the button still held; let go, the two in one strip at the right.
pub(super) fn tree_carried_on_the_diagram(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    panels_page(driver)?;
    let clear = settings_place(driver)?;
    write_cut(driver, &Cut { folder: frames, name: "00", clear })?;
    let mut written = Ok(());
    tree_carried(driver, |driver| written = write_cut(driver, &Cut { folder: frames, name: "01", clear }))?;
    written?;
    write_cut(driver, &Cut { folder: frames, name: "02", clear })?;
    Ok(3)
}

/// The window after the carry of [`tree_carried_on_the_diagram`], the settings closed: the tree over the properties
/// at the right, the bar of tools alone at the left.
pub(super) fn tree_over_the_properties(driver: &mut Driver) -> Result<(), String> {
    panels_page(driver)?;
    tree_carried(driver, |_| {})?;
    driver.close_settings_if_open().map_err(said)?;
    pointer_off(driver)
}

/// The page of the settings opened wheeled down `lines` over it, and waited for until it stands still: the wheel
/// scrolls smoothly, over more frames than the program asks for, and a row read before it stops is not where a click
/// lands. Rested over the page, the pointer lets the frames of the scroll run.
pub(super) fn page_wheeled(driver: &mut Driver, lines: f32) -> Result<(), String> {
    let page = driver.place_of(&driver.say(qymcad_phrase::key!("settings-sec-panels"))).map_err(said)?;
    let over = egui::pos2(page.x + PAGE_RIGHT, page.y);
    driver.wheel(over, -lines).map_err(said)?;
    let laid = |driver: &Driver| -> Vec<egui::Rect> {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == "Label")
            .filter_map(|node| node.bounds)
            .collect()
    };
    let mut before = laid(driver);
    for _round in 0..MOST_SCROLL_ROUNDS {
        driver.rest_over(over);
        driver.settle().map_err(said)?;
        let now = laid(driver);
        if now == before {
            return Ok(());
        }
        before = now;
    }
    Err("the page of the settings does not stand still".to_owned())
}

/// The buttons of the sketch over three frames, cut by the settings window: the list folded under its heading,
/// opened, and the spline put into "More".
pub(super) fn sketch_buttons_folded_opened_moved(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    panels_page(driver)?;
    page_wheeled(driver, PAGE_LINES)?;
    let clear = settings_place(driver)?;
    write_cut(driver, &Cut { folder: frames, name: "00", clear })?;
    fold_opened(driver, qymcad_phrase::key!("wb-sketch"))?;
    page_wheeled(driver, LIST_LINES)?;
    write_cut(driver, &Cut { folder: frames, name: "01", clear })?;
    // the row of the spline: its label, not the row's handle of the drag that the words also name
    let row = driver
        .widgets(&driver.say(qymcad_phrase::key!("sk-spline")))
        .into_iter()
        .filter(|node| node.role == "Label")
        .find_map(|node| node.bounds)
        .ok_or("the list shows no spline")?
        .center();
    let press = driver
        .widgets(&driver.say(qymcad_phrase::key!("settings-bar-in-more")))
        .into_iter()
        .filter_map(|node| node.bounds)
        .find(|at| at.y_range().contains(row.y))
        .ok_or("the row of the spline has no press into More")?;
    driver.click(press.center()).map_err(said)?;
    write_cut(driver, &Cut { folder: frames, name: "02", clear })?;
    Ok(3)
}

/// The box of the toolbar on the diagram of the panels: the widget of its words that holds the middle of its box.
pub(super) fn toolbar_box(driver: &Driver) -> Result<egui::Rect, String> {
    let words = driver.say(qymcad_phrase::key!("panel-toolbar"));
    let middle = diagram_box(driver, &words)?;
    driver
        .widgets(&words)
        .into_iter()
        .filter_map(|node| node.bounds)
        .filter(|at| at.contains(middle))
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .ok_or_else(|| "the diagram shows no toolbar".to_owned())
}

/// How far right of the end of the handle of a box on the diagram its mark of layers stands, points: past its eye, the
/// last of its marks (the handle ends at 694, the eye stands at 702 and the layers at 718).
pub(super) const LAYERS_MARK: f32 = 24.0;

/// The lines of the wheel that bring the rows of the bar of tools into the page of the panels.
pub(super) const BAR_ROWS_LINES: f32 = 8.0;

/// The part of the window the frames of the bar of tools are cut by: the bars at the top and the left, the middle of
/// the top strip within it, points.
pub(super) const BAR_CUT: ScreenRect =
    ScreenRect { min: ScreenPoint { x: 0.0, y: 0.0 }, max: ScreenPoint { x: 1000.0, y: 480.0 } };

/// How far right of the left end of the box of the toolbar on the diagram the bar of tools is let go, points: onto
/// the toolbar, beside it in its strip.
pub(super) const TOOLBAR_LEFT: f32 = 60.0;

/// Where the slider of the opacity of the bar is let go, as a share of its width from its left end: about 55 % of a
/// range from 30 to 100.
pub(super) const SEEN_THROUGH: f32 = 0.35;

/// The bar of tools over three frames, cut by [`BAR_CUT`]: at the left in two columns; carried on the diagram onto the
/// toolbar at the top, its buttons stood in the middle, in two rows with the names of its groups; laid over the view
/// and seen through at about half its opacity, the view under it.
pub(super) fn bar_carried_and_seen_through(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    part_in_the_window(driver)?;
    pointer_off(driver)?;
    write_cut(driver, &Cut { folder: frames, name: "00", clear: BAR_CUT })?;
    driver.settings_page(qymcad_phrase::key!("settings-sec-panels")).map_err(said)?;
    let tools = diagram_box(driver, &driver.say(qymcad_phrase::key!("panel-wbtools")))?;
    let toolbar = toolbar_box(driver)?;
    let onto = egui::pos2(toolbar.min.x + TOOLBAR_LEFT, toolbar.center().y);
    driver
        .drag(&DragPath { from: tools, to: onto, button: Button::Primary, steps: Some(CARRY_STEPS) })
        .map_err(said)?;
    page_wheeled(driver, BAR_ROWS_LINES)?;
    driver.press_words(&driver.say(qymcad_phrase::key!("settings-bar-align-centre"))).map_err(said)?;
    driver.press_words(&driver.say(qymcad_phrase::key!("settings-bar-group-names"))).map_err(said)?;
    driver.close_settings_if_open().map_err(said)?;
    pointer_off(driver)?;
    write_cut(driver, &Cut { folder: frames, name: "01", clear: BAR_CUT })?;
    driver.settings_page(qymcad_phrase::key!("settings-sec-panels")).map_err(said)?;
    // the page back up to the diagram, and the bar laid over the view by the mark of layers right of the handle of its
    // box on the diagram, a mark with no words of its own: the model shows under the bar once it is seen through
    page_wheeled(driver, -BAR_ROWS_LINES)?;
    let tools = diagram_box(driver, &driver.say(qymcad_phrase::key!("panel-wbtools")))?;
    let frame = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Unknown")
        .filter_map(|node| node.bounds)
        .filter(|at| at.contains(tools))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .ok_or("the diagram has no box of the bar of tools")?;
    driver.click(egui::pos2(frame.max.x + LAYERS_MARK, frame.center().y)).map_err(said)?;
    page_wheeled(driver, BAR_ROWS_LINES)?;
    // the names of the groups off again: over the view they stand above the bar, over the path bar
    driver.press_words(&driver.say(qymcad_phrase::key!("settings-bar-group-names"))).map_err(said)?;
    let row = driver.say(qymcad_phrase::key!("settings-bar-opacity"));
    let label = driver.widgets(&row).into_iter().find_map(|node| node.bounds).ok_or("the page shows no opacity")?;
    let slider = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Slider")
        .filter_map(|node| node.bounds)
        .min_by(|a, b| (a.center().y - label.center().y).abs().total_cmp(&(b.center().y - label.center().y).abs()))
        .ok_or("the page shows no slider")?;
    let to = egui::pos2(slider.min.x + slider.width() * SEEN_THROUGH, slider.center().y);
    let path = DragPath {
        from: egui::pos2(slider.max.x - 2.0, slider.center().y),
        to,
        button: Button::Primary,
        steps: Some(CARRY_STEPS),
    };
    driver.drag(&path).map_err(said)?;
    driver.close_settings_if_open().map_err(said)?;
    pointer_off(driver)?;
    write_cut(driver, &Cut { folder: frames, name: "02", clear: BAR_CUT })?;
    Ok(3)
}
