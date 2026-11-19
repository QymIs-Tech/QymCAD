//! The movements of the view a frame's pointer makes. The one job owned here: a navigation of the layout's table, the
//! wheel and the middle click turned into [`CameraChange`]s, with the point each holds taken once per gesture.
//!
//! The movements themselves are the view's ([`qymcad_view::ViewState::apply`]): here only what they hold is chosen.
//! A turn turns about a point of the model, taken when it begins and held while it lasts (the middle of the view is a
//! point of the model too: after a view framed at 4 m was wheeled down to a part, a turn about the bare centre swung
//! the part out of the frame at the first pixel). A pan grabs the point under where the button went down and keeps it
//! under the pointer. A zoom holds the point under its anchor.

use qymcad_math::{Angle, Point3, tol};
use qymcad_settings::{OrbitAbout, ViewportSettings};
use qymcad_view::{
    CameraChange, GestureState, GestureZoom, NavAction, NavTable, OrbitCentre, PointerInput, ScreenPoint, View,
    ZoomHold, ZoomPlaces, zoom_anchor, zoom_steps,
};

use crate::under::Picker;

/// A turn by a pointer movement tilts the picture this much per point moved across: the rate of the turn itself.
const TILT_PER_POINT: f64 = 0.01;

/// What a navigation frame reads.
pub(crate) struct Steer<'a> {
    /// The layout's table.
    pub(crate) table: &'a NavTable,
    /// The pointer of the frame.
    pub(crate) input: &'a PointerInput,
    /// The view shown, its rectangle the area's.
    pub(crate) view: &'a View,
    /// The settings of the view.
    pub(crate) settings: &'a ViewportSettings,
    /// What the pick reads.
    pub(crate) picker: Picker<'a>,
    /// Where the press in progress went down.
    pub(crate) pressed_at: Option<ScreenPoint>,
    /// The middle of the part being edited, on the screen.
    pub(crate) part_centre: Option<ScreenPoint>,
}

/// The point a zoom gesture holds, taken when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ZoomHeld {
    hold: ZoomHold,
}

impl Steer<'_> {
    /// The point under `at` in the 3D view.
    fn under(&self, at: ScreenPoint) -> Option<Point3> {
        match self.picker {
            Picker::Space(scene) => Some(crate::point_under(scene.scene, scene.camera, at)),
            Picker::Sheet { .. } => None,
        }
    }

    /// Where the gesture began: the press, or the pointer where a gesture without a button began to move.
    fn origin(&self) -> ScreenPoint {
        self.pressed_at.unwrap_or(self.input.at)
    }

    /// The centre a turn is about, taken once per turn.
    fn pivot(&self, gesture: &mut GestureState) -> OrbitCentre {
        let at = match self.settings.orbit_about {
            OrbitAbout::ViewCentre => view_centre(self.view),
            OrbitAbout::Pointer => self.origin(),
        };
        match self.under(at) {
            Some(point) => OrbitCentre::Point(gesture.pivot_or(|| point)),
            None => OrbitCentre::ViewCentre,
        }
    }
}

/// The middle of the viewport of `view`.
fn view_centre(view: &View) -> ScreenPoint {
    match view {
        View::Space(camera) => camera.viewport.centre(),
        View::Flat(sheet) => sheet.viewport.centre(),
    }
}

/// The change a navigation of the table makes this frame; `None` for a navigation that is not a movement of the view
/// (a box, a part taken) or a movement of nothing.
pub(crate) fn moved(
    steer: &Steer<'_>,
    action: NavAction,
    gesture: &mut GestureState,
    zoom: &mut Option<ZoomHeld>,
) -> Option<CameraChange> {
    let by = steer.input.moved;
    let still = by.length() <= 0.0;
    match action {
        NavAction::Orbit if !still => match steer.view {
            View::Space(_) => Some(CameraChange::Orbit { by, about: steer.pivot(gesture) }),
            View::Flat(_) => None,
        },
        NavAction::Tilt if !still => match steer.view {
            View::Space(_) => {
                Some(CameraChange::Tilt { by: Angle::radians(by.x * TILT_PER_POINT), about: steer.pivot(gesture) })
            }
            View::Flat(_) => None,
        },
        NavAction::Pan if !still => match steer.view {
            View::Space(_) => {
                let grabbed = steer.under(steer.origin())?;
                Some(CameraChange::Pan { grabbed: gesture.grip_or(|| grabbed), to: steer.input.at })
            }
            View::Flat(_) => Some(CameraChange::PanSheet { by }),
        },
        NavAction::Zoom => {
            let steps = zoom_steps(steer.table, steer.input, GestureZoom::Yes);
            if steps.wheel.abs() <= tol::VALUE {
                return None;
            }
            let held = *zoom.get_or_insert_with(|| ZoomHeld { hold: hold_at(steer, steer.origin()) });
            Some(CameraChange::Zoom { steps, holding: held.hold })
        }
        NavAction::Orbit | NavAction::Tilt | NavAction::Pan | NavAction::TakePart | NavAction::Frame => None,
    }
}

/// The zoom of the wheel this frame, held still where the settings say; `None` when the wheel did not turn or the
/// layout does not zoom by it.
pub(crate) fn wheeled(steer: &Steer<'_>) -> Option<CameraChange> {
    let steps = zoom_steps(steer.table, steer.input, GestureZoom::No);
    if steps.wheel.abs() <= tol::VALUE {
        return None;
    }
    let viewport = match steer.view {
        View::Space(camera) => camera.viewport,
        View::Flat(sheet) => sheet.viewport,
    };
    let places = ZoomPlaces { cursor: Some(steer.input.at), part_centre: steer.part_centre };
    let anchor = zoom_anchor(steer.settings, viewport, places);
    Some(CameraChange::Zoom { steps, holding: hold_at(steer, anchor) })
}

/// What a zoom anchored at `anchor` holds: the model point seen there in the 3D view, the sheet point on a sheet.
fn hold_at(steer: &Steer<'_>, anchor: ScreenPoint) -> ZoomHold {
    match steer.under(anchor) {
        Some(point) => ZoomHold::Point { anchor, point },
        None => ZoomHold::Anchor(anchor),
    }
}

/// The look at the point under `at` a middle click makes, under the layouts whose programs have it.
pub(crate) fn look_at(steer: &Steer<'_>, at: ScreenPoint) -> Option<CameraChange> {
    let point = steer.under(at)?;
    Some(CameraChange::LookAt { point, over: qymcad_view::TURN_TIME })
}
