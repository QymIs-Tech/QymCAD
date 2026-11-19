//! THE SPLASH OF THE START: the window opens under the card of the program for [`START_SPLASH`] from its first frame,
//! as the released window did (it held 5 s; held 2 s here). The first frame is kept in the memory of the window, since
//! the program has nothing to keep it in; a check of the window passes over the splash as the released `Hand` did.

use std::time::{Duration, Instant};

/// How long the splash of the start stands from the first frame.
pub const START_SPLASH: Duration = Duration::from_secs(2);

/// Where the memory of the window keeps the first frame.
fn first_frame_id() -> egui::Id {
    egui::Id::new("start_splash")
}

/// Whether the splash of the start stands at this frame: [`START_SPLASH`] has not passed since the first frame. While it
/// stands, the window is asked to draw again when it ends.
#[must_use]
pub fn start_splash_up(ctx: &egui::Context) -> bool {
    let now = Instant::now();
    let first = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(first_frame_id(), || now));
    let left = START_SPLASH.saturating_sub(now.saturating_duration_since(first));
    if !left.is_zero() {
        ctx.request_repaint_after(left);
    }
    !left.is_zero()
}

/// The splash of the start passed over: a check of the window starts at the program, not at its card.
pub fn start_splash_passed_over(ctx: &egui::Context) {
    let long_ago = Instant::now().checked_sub(START_SPLASH).unwrap_or_else(Instant::now);
    ctx.data_mut(|data| data.insert_temp(first_frame_id(), long_ago));
}
