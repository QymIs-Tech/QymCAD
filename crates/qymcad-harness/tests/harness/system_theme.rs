//! THE SCHEME HOLDS WHATEVER THE SYSTEM'S THEME: the program in its dark scheme stays dark when the desktop turns
//! light, and back dark when it turns dark again. Reported behaviour: the toolkit kept the scheme's look for the
//! theme the system stood in at the start only, and a desktop turned light gave the window the toolkit's own light
//! look.

use crate::menu_items::{MIDDLE, brightness};

#[test]
fn the_dark_scheme_stays_dark_when_the_system_turns_light() {
    let mut driver = crate::start("scheme-against-the-system");
    let at_start = brightness(&driver);
    driver.system_turns_to(egui::Theme::Light).expect("the system turns light");
    let light = brightness(&driver);
    driver.system_turns_to(egui::Theme::Dark).expect("the system turns dark");
    let dark = brightness(&driver);
    driver.quit();
    assert!(at_start < MIDDLE, "GUARD: the program starts in its dark scheme, brightness {at_start:.0}");
    assert!(light < MIDDLE, "the system turned light, the window came out at brightness {light:.0}");
    assert!(
        (light - at_start).abs() < 1.0,
        "the system turned light moved the window from {at_start:.0} to {light:.0}"
    );
    assert!((dark - at_start).abs() < 1.0, "the system turned dark again left the window at {dark:.0}");
}
