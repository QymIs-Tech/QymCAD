//! THE WIDTHS A FRAME MEASURES FOR THE NEXT: the columns of a box, the line under its rows, the reach of the ends of a
//! bar. Each is laid this frame by what the last one measured and kept under an id of the toolkit's memory.

use egui::{Id, Ui};

/// Half a point: widths apart by less are one width. The toolkit lays a row a hair apart frame to frame, and a width
/// taken anew each time asked for frame after frame and the box never came to rest.
const HALF_POINT: f32 = 0.5;

/// When a width measured replaces the one kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keep {
    /// Only when it is wider: what is laid by it never comes back narrower and shakes.
    Widest,
    /// Whenever it moved by half a point.
    Moved,
}

/// The width kept under `id` by the last frame.
pub(super) fn kept(ui: &Ui, id: Id) -> Option<f32> {
    ui.ctx().data(|data| data.get_temp::<f32>(id))
}

/// Keep the width `now` measured under `id` by the rule `keep`; a change asks for the next frame at once, so what is
/// laid by it stands right at the frame after.
pub(super) fn keep(ui: &Ui, id: Id, now: f32, keep: Keep) {
    let changed = kept(ui, id).is_none_or(|was| match keep {
        Keep::Widest => now > was + HALF_POINT,
        Keep::Moved => (now - was).abs() > HALF_POINT,
    });
    if changed {
        ui.ctx().data_mut(|data| data.insert_temp(id, now));
        ui.ctx().request_repaint();
    }
}
