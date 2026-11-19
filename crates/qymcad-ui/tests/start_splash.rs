//! THE SPLASH OF THE START stands from the first frame of a window for two seconds, and a check passes over it: a new
//! window holds it on its first frame and on a frame right after; a window whose splash was passed over never does.

use qymcad_ui::{START_SPLASH, start_splash_passed_over, start_splash_up};

#[test]
fn a_new_window_stands_under_its_splash_and_a_check_passes_it_over() {
    let fresh = egui::Context::default();
    let first = start_splash_up(&fresh);
    let next = start_splash_up(&fresh);
    let passed = egui::Context::default();
    start_splash_passed_over(&passed);
    let after = start_splash_up(&passed);
    assert_eq!(START_SPLASH.as_secs(), 2, "the splash of the start stands two seconds");
    assert!(first && next, "a new window does not stand under its splash: {first}, {next}");
    assert!(!after, "a window whose splash was passed over still stands under it");
}
