//! Helpers of the ported checks of the view that no other file of checks has: a drag made of named buttons and
//! modifiers, a turn of the view run to its end, the share of the viewport a set of points takes on screen, and
//! whether a point lies in front of the eye.

use std::time::Duration;

use qymcad_math::Point3;
use qymcad_view::{
    Began, Button, ButtonSet, Camera, Drag, ModSet, Modifier, PointerInput, Repaint, ScreenPoint, ScreenVec, ViewState,
};

/// One frame of a turn of the view: 22 ms, ten of them a turn to a standard view of 220 ms.
const TICK: Duration = Duration::from_millis(22);
/// A turn that has not ended after this many frames never ends.
const MOST_TICKS: usize = 1000;
/// In perspective a point nearer than the eye by this share of the eye's distance to the centre counts as behind it.
const BEHIND_EYE: f64 = -0.999;

/// What is held for a drag: the buttons (none for a movement with the modifiers alone, as the touchpad moves the
/// view), the modifiers, and where the drag began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    /// The buttons held.
    pub(crate) buttons: &'static [Button],
    /// The modifiers held.
    pub(crate) mods: &'static [Modifier],
    /// Where the drag began.
    pub(crate) began: Began,
}

/// The pointer of a frame of the drag `hold`: the pointer moved 4 points right and 3 up over the canvas.
#[must_use]
pub(crate) fn drag(hold: Hold) -> PointerInput {
    let buttons = ButtonSet::of(hold.buttons);
    let drag = if buttons.is_empty() { Drag::None } else { Drag::OnCanvas };
    PointerInput {
        held: buttons,
        drag,
        mods: ModSet::of(hold.mods),
        moved: ScreenVec { x: 4.0, y: -3.0 },
        began: hold.began,
        ..crate::nav::rest()
    }
}

/// Tick the turn in progress frame by frame until it ends; answers what its last frame asked of the window, `Idle`
/// when no turn was in progress.
pub(crate) fn finish_turn(state: &mut ViewState) -> Repaint {
    let mut asked = Repaint::Idle;
    for _ in 0..MOST_TICKS {
        if state.turning.is_none() {
            break;
        }
        asked = state.tick(TICK);
    }
    asked
}

/// The share of the viewport `points` take on screen: the larger of their span across over the viewport's width and
/// their span down over its height.
#[must_use]
pub(crate) fn screen_share(camera: &Camera, points: &[Point3]) -> f64 {
    let seen: Vec<_> = points.iter().map(|p| camera.project(*p).screen).collect();
    let span = |coordinate: fn(&ScreenPoint) -> f64| {
        let least = seen.iter().map(coordinate).fold(f64::INFINITY, f64::min);
        let most = seen.iter().map(coordinate).fold(f64::NEG_INFINITY, f64::max);
        most - least
    };
    let across = span(|s| s.x) / camera.viewport.width().max(1.0);
    let down = span(|s| s.y) / camera.viewport.height().max(1.0);
    across.max(down)
}

/// Whether `p` lies in front of the eye: always in a parallel view.
#[must_use]
pub(crate) fn in_front(camera: &Camera, p: Point3) -> bool {
    let inv = camera.inv_d_eye();
    inv <= 0.0 || camera.project(p).depth.mm * inv > BEHIND_EYE
}
