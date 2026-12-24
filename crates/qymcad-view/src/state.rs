//! The view of a document window and its one door for changes. The one job owned here: every change of the camera or
//! the sheet is a [`CameraChange`] value applied by [`ViewState::apply`]; an animation is a change spread over time by
//! [`ViewState::tick`]. Nobody copies the camera, edits the copy and writes it back.

use std::time::Duration;

use qymcad_math::{Angle, Box2, Box3, Point3, Relative, Unit3, tol};
use qymcad_settings::{ViewportSettings, ZoomAt, ZoomWhileEditing};

use crate::gesture::GestureState;
use crate::standard::orbit_towards;
use crate::{
    Camera, Orbit, Projection, Scale, ScreenPoint, ScreenRect, ScreenVec, Sheet, SheetTurn, StandardView, orbit_of,
};

/// The margin a fit of the 3D view leaves: the model's largest side spans this share of the viewport's smaller side.
pub const SPACE_MARGIN: Relative = Relative::of(0.55);
/// The margin a fit of a sketch's sheet leaves.
pub const SHEET_MARGIN: Relative = Relative::of(0.85);
/// The scale a sketch with nothing to frame opens at, points per millimetre: the released program's sheet opened an
/// empty sketch at 4, its origin in the middle, so a part of a few tens of millimetres is drawn whole at once. Taken from
/// the 3D view instead, it is whatever that view was last framed on - a lone origin framed as 1 mm opened the sketch at
/// 583 points per millimetre.
pub const SHEET_OPEN_SCALE: Scale = Scale::px_per_mm(4.0);
/// How long a turn to a standard view takes: an instant jump reads as something broken, and on a large assembly the
/// part has to be found again.
pub const TURN_TIME: Duration = Duration::from_millis(220);

/// One wheel unit scales the view by `exp(0.002)`: 120 units, one notch of most wheels, scale it 1.27 times.
const WHEEL_RATE: f64 = 0.002;
/// The zoom reaches this many times either way from where the view was framed.
const ZOOM_SPAN: f64 = 200.0;
/// The zoom may always reach out to this scale, points per mm, and in to [`MOST_SCALE`], however the view was framed.
/// Measured: held at 0.05 - 400 alone, a 38 m model (framed at 0.0087 px/mm) and a 0.1 mm one were out of reach.
const LEAST_SCALE: f64 = 0.05;
/// See [`LEAST_SCALE`].
const MOST_SCALE: f64 = 400.0;

/// What is shown: the 3D view or the flat sheet of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// The 3D view.
    Space(Camera),
    /// The sheet of a sketch.
    Flat(Sheet),
}

impl View {
    /// How many logical points a millimetre spans in the view: the scale of the 3D camera at its centre plane, or of
    /// the sheet.
    #[must_use]
    pub fn px_per_mm(&self) -> f64 {
        match self {
            View::Space(camera) => camera.scale.px_per_mm,
            View::Flat(sheet) => sheet.scale.px_per_mm,
        }
    }
}

/// Why a view was put aside for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeepReason {
    /// Stepping into a component: leaving it returns the view of the assembly.
    StepInto,
    /// A sketch opened on its sheet: closing it returns the 3D view.
    Sketch,
    /// A tool borrowed a flat view for a while.
    FlatTool,
    /// Another section of the program (an add-on, the Machining) worked in: leaving it for the CAD returns the view
    /// the CAD was left in.
    Section,
}

/// A view put aside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptView {
    /// Why.
    pub reason: KeepReason,
    /// The view to return to.
    pub view: View,
}

/// What a zoom holds still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoomHold {
    /// The point of the plane of the centre under this screen point.
    Anchor(ScreenPoint),
    /// The model point seen under `anchor`: the centre is slid to its depth first.
    Point {
        /// Where on screen.
        anchor: ScreenPoint,
        /// The model point seen there.
        point: Point3,
    },
}

/// How much to zoom, in wheel units: positive nearer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomSteps {
    /// Wheel units; a movement zoom counts one unit per point moved.
    pub wheel: f64,
}

/// What an orbit turns about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrbitCentre {
    /// The centre of the view.
    ViewCentre,
    /// A model point, taken once when the turn began and held while it lasts.
    Point(Point3),
}

/// The rectangle of a view on the screen and the part of it no panel covers, where a fit frames the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewArea {
    /// The rectangle.
    pub viewport: ScreenRect,
    /// The part of it no panel covers.
    pub clear: ScreenRect,
}

/// A change of the view: THE way the camera and the sheet move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CameraChange {
    /// Turn the eye by a pointer movement.
    Orbit {
        /// The movement.
        by: ScreenVec,
        /// About what.
        about: OrbitCentre,
    },
    /// Tilt the picture about the line of sight.
    Tilt {
        /// By how much.
        by: Angle,
        /// About what the centre is carried.
        about: OrbitCentre,
    },
    /// Move the view so the grabbed model point lands under the pointer.
    Pan {
        /// The point grabbed where the move began.
        grabbed: Point3,
        /// Where the pointer is now.
        to: ScreenPoint,
    },
    /// Turn the view of a sketch's sheet to `turn` about the sketch's zero: only the view.
    TurnSheet {
        /// The turn.
        turn: SheetTurn,
    },
    /// Move a sketch's sheet by a pointer movement.
    PanSheet {
        /// The movement.
        by: ScreenVec,
    },
    /// Zoom holding a point still.
    Zoom {
        /// How much.
        steps: ZoomSteps,
        /// What stays still.
        holding: ZoomHold,
    },
    /// Frame a box.
    Fit {
        /// The box, in world coordinates.
        bounds: Box3,
        /// The share of the viewport it spans: [`SPACE_MARGIN`] or [`SHEET_MARGIN`].
        margin: Relative,
        /// The largest scale a sheet is framed at: a sketch entered is shown whole and a small figure of it is not
        /// blown up to fill the screen; `None` frames at any scale, as a fit asked by the person. The 3D view frames
        /// its box at any size.
        most: Option<Scale>,
    },
    /// Turn to a standard view over a time; on arrival the owner fits the scene.
    TurnTo {
        /// The view.
        view: StandardView,
        /// How long the turn takes.
        over: Duration,
    },
    /// Turn to look square onto a plane of this normal, keeping the scale: entering a sketch on a face.
    Face {
        /// The plane's normal, towards the eye.
        normal: Unit3,
        /// How long the turn takes.
        over: Duration,
    },
    /// Move the centre to a point over a time, the angles and the scale kept.
    LookAt {
        /// The point.
        point: Point3,
        /// How long the move takes.
        over: Duration,
    },
    /// The viewport was resized.
    Resize(ViewArea),
    /// The projection setting changed.
    Lens {
        /// The new projection.
        projection: Projection,
    },
}

/// What a change did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Applied {
    /// The view changed.
    Changed,
    /// Nothing moved: at a zoom limit, a zero movement, an empty box.
    Unchanged,
    /// The change has no meaning in the view shown (a turn of a flat sheet).
    NotInThisView,
}

/// What a frame of animation asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Repaint {
    /// The view moved: draw again next frame.
    Needed,
    /// Nothing moves.
    Idle,
    /// A turn arrived at a standard view: the owner frames the scene ([`CameraChange::Fit`]) and draws.
    FitWanted,
}

/// What happens when a turn arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrival {
    /// Frame the scene: a standard view shows the whole model.
    Fit,
    /// Keep the scale and the centre.
    Keep,
}

/// A turn or a move of the view in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    from: Orbit,
    to: Orbit,
    from_target: Point3,
    to_target: Point3,
    elapsed: Duration,
    over: Duration,
    arrival: Arrival,
}

/// The range of scales a zoom may reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ZoomLimits {
    pub(crate) least: f64,
    pub(crate) most: f64,
}

impl ZoomLimits {
    /// Two hundred times either way from where the view was framed, and never tighter than 0.05 - 400 px/mm.
    pub(crate) fn of(framed: f64) -> ZoomLimits {
        ZoomLimits { least: (framed / ZOOM_SPAN).min(LEAST_SCALE), most: (framed * ZOOM_SPAN).max(MOST_SCALE) }
    }

    /// The limits widened to hold `scale`: sliding the centre in perspective changes the scale, and a limit it now
    /// stands past would make the next notch jump.
    fn holding(self, scale: f64) -> ZoomLimits {
        ZoomLimits { least: self.least.min(scale), most: self.most.max(scale) }
    }

    /// The scale `factor` makes of `before`, held inside these limits; `None` when that leaves it where it was, within
    /// [`tol::VALUE`] of it (a scale that compares with nothing is a change).
    pub(crate) fn zoomed(self, before: Scale, factor: f64) -> Option<Scale> {
        let was = before.px_per_mm;
        let after = (was * factor).clamp(self.least, self.most);
        if (after - was).abs() <= tol::VALUE * was { None } else { Some(Scale::px_per_mm(after)) }
    }
}

/// Where the pointer and the edited part are, for the choice of what a zoom holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomPlaces {
    /// The pointer, when it is over the view.
    pub cursor: Option<ScreenPoint>,
    /// The middle of the part being edited, while a command is open.
    pub part_centre: Option<ScreenPoint>,
}

/// THE rule of where a zoom holds still, for the 3D view and the sheet alike: the middle of the part being edited
/// while a command is open (its fields stand at the geometry, and zooming from the cursor would carry them away from
/// the typing hand), else the cursor or the middle of the viewport as the settings say.
#[must_use]
pub fn zoom_anchor(settings: &ViewportSettings, viewport: ScreenRect, places: ZoomPlaces) -> ScreenPoint {
    if settings.zoom_editing == ZoomWhileEditing::PartCentre
        && let Some(centre) = places.part_centre
    {
        return centre;
    }
    match settings.zoom_at {
        ZoomAt::Cursor => places.cursor.unwrap_or_else(|| viewport.centre()),
        ZoomAt::ViewCentre => viewport.centre(),
    }
}

/// The projection a camera takes from the settings.
#[must_use]
pub fn projection_of(settings: &ViewportSettings) -> Projection {
    match settings.projection {
        qymcad_settings::Projection::Ortho => Projection::Ortho,
        qymcad_settings::Projection::Perspective => {
            Projection::Perspective { fov: Angle::degrees(settings.field_of_view.0) }
        }
    }
}

/// The view of one document window: what is shown, the views put aside, the turn in progress, the navigation gesture.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    /// What is shown.
    pub view: View,
    /// The views put aside, the latest last.
    pub kept: Vec<KeptView>,
    /// The turn in progress.
    pub turning: Option<Turning>,
    /// The navigation gesture in progress: pivot, grip, latches.
    pub gesture: GestureState,
    /// Whether the 3D view of this document was framed on its model yet.
    pub framing: FirstFraming,
    /// The part of the viewport no panel covers, as the window said at its last resize: a fit frames the scene there,
    /// not under the panels standing over the view. `None` until the window says it.
    pub clear: Option<ScreenRect>,
}

/// WHETHER THE 3D VIEW OF A DOCUMENT FRAMES ITS MODEL BY ITSELF.
///
/// Reported behaviour: a finished project opened with the camera far away or on an empty view. The view of a document
/// frames the model the first frame it has one, and only until it is moved: from then on the view is the person's,
/// and a new body never moves it. Kept with the view of the document, so a new or an opened document is framed again,
/// and a part stepped into, empty while it is begun, moves nothing: the released program framed a document once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FirstFraming {
    /// No model was framed yet.
    #[default]
    Waiting,
    /// The person asked for the whole of what is shown ([`ViewState::ask_whole`]): the next frame that shows all of it
    /// frames it, in the 3D view and on a sheet alike, unless the view is moved before.
    Asked,
    /// The model was framed, or the 3D view was moved.
    Done,
}

impl ViewState {
    /// A state showing `view`, nothing kept, nothing moving.
    #[must_use]
    pub fn new(view: View) -> ViewState {
        ViewState {
            view,
            kept: Vec::new(),
            turning: None,
            gesture: GestureState::default(),
            framing: FirstFraming::Waiting,
            clear: None,
        }
    }

    /// The camera, when the 3D view is shown.
    #[must_use]
    pub fn camera(&self) -> Option<&Camera> {
        match &self.view {
            View::Space(camera) => Some(camera),
            View::Flat(_) => None,
        }
    }

    /// THE WHOLE OF WHAT IS SHOWN IS TO BE FRAMED: by the frame that shows it, which has its box, so nothing is laid a
    /// second time to measure it. A mesh of 105 800 triangles was laid whole for the measure on the thread of the window.
    /// A 3D view that waits for its first framing goes on waiting: it frames the first model shown, now or when it lands.
    pub fn ask_whole(&mut self) {
        if !(matches!(self.view, View::Space(_)) && self.framing == FirstFraming::Waiting) {
            self.framing = FirstFraming::Asked;
        }
    }

    /// THE door: apply one change. A change made by the person stops a turn in progress.
    pub fn apply(&mut self, change: CameraChange) -> Applied {
        // a move of the 3D view, a fit among them, ends its first framing; a resize, a lens and a sheet's moves do not
        let framed = matches!(self.view, View::Space(_)) || self.framing == FirstFraming::Asked;
        if framed && !matches!(change, CameraChange::Resize(_) | CameraChange::Lens { .. }) {
            self.framing = FirstFraming::Done;
        }
        match change {
            CameraChange::Resize(area) => self.resize(area),
            // the 3D views put aside (under a sketch, a component stepped into, a tool's loan) take the lens too, so the
            // view that comes back shows it
            CameraChange::Lens { projection } => {
                for kept in &mut self.kept {
                    if let View::Space(camera) = &mut kept.view {
                        camera.projection = projection;
                    }
                }
                match &mut self.view {
                    View::Space(camera) => {
                        camera.projection = projection;
                        Applied::Changed
                    }
                    View::Flat(_) => Applied::NotInThisView,
                }
            }
            CameraChange::TurnTo { view, over } => self.turn(orbit_of(view), over, Arrival::Fit),
            // the normal is the world's; the orbit is read in the axes of the level worked in
            CameraChange::Face { normal, over } => {
                let View::Space(camera) = &self.view else { return Applied::NotInThisView };
                let own = camera.frame.rotation.inverse().apply_unit(normal);
                self.turn(orbit_towards(own), over, Arrival::Keep)
            }
            CameraChange::LookAt { point, over } => self.look_at(point, over),
            CameraChange::Orbit { .. }
            | CameraChange::Tilt { .. }
            | CameraChange::Pan { .. }
            | CameraChange::PanSheet { .. }
            | CameraChange::TurnSheet { .. }
            | CameraChange::Zoom { .. }
            | CameraChange::Fit { .. } => {
                self.turning = None;
                let room = self.clear;
                match &mut self.view {
                    View::Space(camera) => move_camera(camera, change, room),
                    View::Flat(sheet) => move_sheet(sheet, change, room),
                }
            }
        }
    }

    /// Advance a turn by `dt`, eased in and out (a linear turn looks mechanical).
    pub fn tick(&mut self, dt: Duration) -> Repaint {
        let Some(mut turning) = self.turning else { return Repaint::Idle };
        let View::Space(camera) = &mut self.view else {
            self.turning = None;
            return Repaint::Idle;
        };
        turning.elapsed = turning.elapsed.saturating_add(dt);
        let share = if turning.over.is_zero() {
            1.0
        } else {
            (turning.elapsed.as_secs_f64() / turning.over.as_secs_f64()).clamp(0.0, 1.0)
        };
        let eased = share * share * (3.0 - 2.0 * share);
        camera.orbit = turning.orbit_at(eased);
        camera.target = turning.from_target.lerp(turning.to_target, eased);
        if share < 1.0 {
            self.turning = Some(turning);
            return Repaint::Needed;
        }
        self.turning = None;
        match turning.arrival {
            Arrival::Fit => Repaint::FitWanted,
            Arrival::Keep => Repaint::Needed,
        }
    }

    /// Put the view shown aside for `reason` and show `view`.
    pub fn enter(&mut self, reason: KeepReason, view: View) {
        // a sketch entered ends the first framing of the model: what is drawn on its sheet does not pull the 3D view in
        // on it while the person goes on drawing; the whole asked for of the view put aside is not that of this one
        if reason == KeepReason::Sketch || self.framing == FirstFraming::Asked {
            self.framing = FirstFraming::Done;
        }
        self.turning = None;
        self.gesture = GestureState::default();
        let old = std::mem::replace(&mut self.view, view);
        self.kept.push(KeptView { reason, view: old });
    }

    /// Return to the latest view put aside for `reason`; the views put aside after it are dropped with it. The view
    /// returned is the one the person left, kept as it stood: it is never framed again by itself, so what was drawn
    /// on the sheet of a first sketch does not pull the 3D view in on it when the sketch is closed.
    pub fn leave(&mut self, reason: KeepReason) -> Applied {
        let Some(index) = self.kept.iter().rposition(|kept| kept.reason == reason) else { return Applied::Unchanged };
        let kept = self.kept.split_off(index);
        let Some(first) = kept.into_iter().next() else { return Applied::Unchanged };
        self.turning = None;
        self.gesture = GestureState::default();
        self.view = first.view;
        self.framing = FirstFraming::Done;
        Applied::Changed
    }

    fn resize(&mut self, area: ViewArea) -> Applied {
        let ViewArea { viewport, clear } = area;
        let current = match &mut self.view {
            View::Space(camera) => &mut camera.viewport,
            View::Flat(sheet) => &mut sheet.viewport,
        };
        if *current == viewport && self.clear == Some(clear) {
            return Applied::Unchanged;
        }
        *current = viewport;
        let before = self.clear.replace(clear);
        // the middle of the part no panel covers moved (a panel shown, hidden or folded): a sheet moves with it, so a
        // sketch opened with the tree beside it stays in the middle once the tree gives way. The 3D view stays: its
        // centre carried off the model left a datum axis lying on an edge unpicked (a fit frames it in the clear part)
        if let (Some(old), View::Flat(sheet)) = (before.filter(|old| *old != clear), &mut self.view) {
            let (to, from) = (clear.centre(), old.centre());
            sheet.pan(ScreenVec { x: to.x - from.x, y: to.y - from.y });
        }
        Applied::Changed
    }

    /// Start a turn to `to`, the shortest way round in yaw (from -170 deg to +170 deg is 20 deg, not 340), the tilt
    /// undone.
    fn turn(&mut self, to: Orbit, over: Duration, arrival: Arrival) -> Applied {
        let View::Space(camera) = &self.view else { return Applied::NotInThisView };
        let mut from = camera.orbit;
        let half = Angle::HALF_TURN.to_radians();
        let mut from_yaw = from.yaw.to_radians();
        let to_yaw = to.yaw.to_radians();
        while to_yaw - from_yaw > half {
            from_yaw += Angle::TURN.to_radians();
        }
        while to_yaw - from_yaw < -half {
            from_yaw -= Angle::TURN.to_radians();
        }
        from.yaw = Angle::radians(from_yaw);
        let target = camera.target;
        self.turning =
            Some(Turning { from, to, from_target: target, to_target: target, elapsed: Duration::ZERO, over, arrival });
        Applied::Changed
    }

    /// Start a move of the centre to `point`, the angles and the scale kept.
    fn look_at(&mut self, point: Point3, over: Duration) -> Applied {
        let View::Space(camera) = &self.view else { return Applied::NotInThisView };
        let orbit = camera.orbit;
        self.turning = Some(Turning {
            from: orbit,
            to: orbit,
            from_target: camera.target,
            to_target: point,
            elapsed: Duration::ZERO,
            over,
            arrival: Arrival::Keep,
        });
        Applied::Changed
    }
}

impl Turning {
    /// The angles a share `t` of the way through the turn.
    fn orbit_at(&self, t: f64) -> Orbit {
        let step = |angle: fn(Orbit) -> Angle| {
            let from = angle(self.from).to_radians();
            Angle::radians(from + (angle(self.to).to_radians() - from) * t)
        };
        Orbit { yaw: step(|orbit| orbit.yaw), pitch: step(|orbit| orbit.pitch), roll: step(|orbit| orbit.roll) }
    }
}

/// A move of the 3D view.
fn move_camera(camera: &mut Camera, change: CameraChange, room: Option<ScreenRect>) -> Applied {
    match change {
        CameraChange::Orbit { by, about } => camera.orbit_by(by, point_of(about)),
        CameraChange::Tilt { by, about } => camera.tilt_by(by, point_of(about)),
        CameraChange::Pan { grabbed, to } => camera.pan_to(grabbed, to),
        CameraChange::Zoom { steps, holding } => {
            let factor = (steps.wheel * WHEEL_RATE).exp();
            match holding {
                ZoomHold::Anchor(anchor) => camera.zoom_at(anchor, factor, ZoomLimits::of(camera.framed_at.px_per_mm)),
                ZoomHold::Point { anchor, point } => {
                    camera.centre_at_depth_of(point);
                    let limits = ZoomLimits::of(camera.framed_at.px_per_mm).holding(camera.scale.px_per_mm);
                    camera.zoom_at(anchor, factor, limits)
                }
            }
        }
        CameraChange::Fit { bounds, margin, most: _ } => camera.fit(bounds, margin, room),
        CameraChange::PanSheet { .. } | CameraChange::TurnSheet { .. } => Applied::NotInThisView,
        CameraChange::TurnTo { .. }
        | CameraChange::Face { .. }
        | CameraChange::LookAt { .. }
        | CameraChange::Resize(_)
        | CameraChange::Lens { .. } => Applied::Unchanged,
    }
}

/// A move of a sketch's sheet.
fn move_sheet(sheet: &mut Sheet, change: CameraChange, room: Option<ScreenRect>) -> Applied {
    match change {
        CameraChange::PanSheet { by } => {
            if by.length() <= tol::VALUE {
                return Applied::Unchanged;
            }
            sheet.pan(by);
            Applied::Changed
        }
        CameraChange::Pan { grabbed, to } => {
            let held = sheet.frame.project(grabbed);
            let now = sheet.project(held);
            sheet.pan(to.since(now));
            Applied::Changed
        }
        CameraChange::Zoom { steps, holding } => {
            let anchor = match holding {
                ZoomHold::Anchor(anchor) | ZoomHold::Point { anchor, .. } => anchor,
            };
            sheet.zoom_at(anchor, (steps.wheel * WHEEL_RATE).exp(), ZoomLimits::of(sheet.framed_at.px_per_mm))
        }
        CameraChange::Fit { bounds, margin, most } => sheet.fit(on_sheet(sheet, bounds), margin, room, most),
        CameraChange::TurnSheet { turn } => sheet.turn_to(turn),
        CameraChange::Orbit { .. } | CameraChange::Tilt { .. } => Applied::NotInThisView,
        CameraChange::TurnTo { .. }
        | CameraChange::Face { .. }
        | CameraChange::LookAt { .. }
        | CameraChange::Resize(_)
        | CameraChange::Lens { .. } => Applied::Unchanged,
    }
}

/// The point an orbit carries the centre about.
fn point_of(about: OrbitCentre) -> Option<Point3> {
    match about {
        OrbitCentre::ViewCentre => None,
        OrbitCentre::Point(point) => Some(point),
    }
}

/// A world box seen on the sheet: its eight corners in the sketch's plane.
fn on_sheet(sheet: &Sheet, bounds: Box3) -> Box2 {
    let Box3::Spanned(span) = bounds else { return Box2::Empty };
    Box2::of_points(span.corners().into_iter().map(|p| sheet.frame.project(p)))
}
