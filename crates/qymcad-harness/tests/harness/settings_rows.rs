//! THE ROWS OF THE SETTINGS that are tick boxes, pressed by hand: where a tick box stands, its state, and a row set
//! to a state with the settings closed after.

use qymcad_harness::Driver;
use qymcad_phrase::Key;
use qymcad_settings::Switched;

/// Where a tick box stands: in the settings window, or in the window behind it (a chip of the path bar, a toggle of a
/// panel) saying the same words.
#[derive(Clone, Copy)]
pub(crate) enum Side {
    /// In the settings window.
    Settings,
    /// Outside it.
    Window,
}

/// The tick box showing `words` on `side`.
fn tick_box(driver: &Driver, words: &str, side: Side) -> Option<qymcad::harness::SeenNode> {
    let window = driver.settings_window().ok();
    driver.widgets(words).into_iter().filter(|node| node.ticked.is_some()).find(|node| {
        let within = window.zip(node.bounds).is_some_and(|(window, bounds)| window.contains(bounds.center()));
        match side {
            Side::Settings => within,
            Side::Window => !within,
        }
    })
}

/// The state of the tick box showing `words` on `side`.
pub(crate) fn ticked_at(driver: &Driver, words: &str, side: Side) -> Option<Switched> {
    tick_box(driver, words, side).and_then(|node| node.ticked)
}

/// A row of the settings: the page it stands on and its words.
pub(crate) struct SettingRow {
    pub(crate) page: Key,
    pub(crate) row: Key,
}

/// The row `at` set to `want`, the settings closed.
pub(crate) fn set_row(driver: &mut Driver, at: &SettingRow, want: Switched) {
    driver.settings_page(at.page).expect("the page of the settings");
    let words = driver.say(at.row);
    if ticked_at(driver, &words, Side::Settings) != Some(want) {
        press_at(driver, &words, Side::Settings).expect("the row pressed");
    }
    driver.close_settings_if_open().expect("the settings closed");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// The tick box showing `words` on `side`, pressed.
pub(crate) fn press_at(driver: &mut Driver, words: &str, side: Side) -> Option<()> {
    let at = tick_box(driver, words, side)?.bounds?;
    driver.click(at.center()).ok()?;
    driver.settle().ok()
}
