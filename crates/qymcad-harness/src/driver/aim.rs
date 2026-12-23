//! WHERE A CLICK OF A CONTRACT LANDS ON THE WINDOW: a point of the model projected by the camera the window draws the
//! view with (its viewport the rectangle of the view in window points), a point of the sheet lifted onto the plane the
//! scene shows the open sketch on first, a row of the tree or a button of the tool's bar found by its words.

use egui::Pos2;
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_pick::space::{FacesSeen, SpaceScene};
use qymcad_tool::Aim;

use super::{Button, DragPath, Driver, LABEL};
use crate::error::DriverError;

/// How far a box of a tool is dragged off a place it covers, points: farther than a box is wide (some 250).
const BOX_ASIDE: f32 = 330.0;

impl Driver {
    /// THE POINT OF THE WINDOW a click of a contract lands on.
    ///
    /// # Errors
    /// [`DriverError::NotInView`] when the point projects outside the view, even with the whole model framed by the menu
    /// of the view; [`DriverError::NoOpenSketch`] for a point
    /// of the sheet with no sketch open; [`DriverError::NoSuchWords`] for a row or a button not on screen;
    /// [`DriverError::NoPress`] for a button the tool in hand does not have.
    pub fn aim(&mut self, aim: &Aim) -> Result<Pos2, DriverError> {
        match aim {
            // a face, an edge or a corner is clicked where the view shows it, as a person clicks what they see
            Aim::Face(at) | Aim::Edge(at) | Aim::Vertex(at) => {
                let on = self.in_space(*at, aim)?;
                self.seen_at(*at, aim)?;
                Ok(on)
            }
            // a point of space, a datum drawn over the bodies: no face hides them
            Aim::Space(at) | Aim::DatumAxis(at) | Aim::DatumPoint(at) => self.in_space(*at, aim),
            Aim::Sheet(at) => self.on_sheet(*at, aim),
            Aim::OnCurve(near) => {
                let on = self.on_curve(*near)?;
                self.sheet_point(on)?.ok_or_else(|| DriverError::NotInView { aim: aim.clone() })
            }
            Aim::Row(key) => {
                let words = self.say_message(key);
                self.row_place(&words)
            }
            // the tree row of the record named so, as the aim says: a list of a panel naming the same record (the parts
            // a joint grounds) stands after the tree and would take the press
            Aim::Named(name) => self.tree_row_showing(name).map(|row| row.center()),
            Aim::Press(press) => self.press_place(press),
            Aim::Handle { handle, near } => self.handle_place(handle, *near, aim),
        }
    }

    /// Where the tip of the handle `handle` of the tool in hand laid nearest the point `near` stands: of the elements
    /// of that handle (one an edge, for the arrow of a first leg), the one whose foot stands nearest the point on the
    /// screen, clicked at its tip as a person clicks an arrow.
    fn handle_place(&mut self, handle: &qymcad_tool::HandleKey, near: Point3, aim: &Aim) -> Result<Pos2, DriverError> {
        use qymcad_pick::HitLayout as _;
        let at = self.in_space(near, aim)?;
        let camera = self.view()?.camera;
        let laid = self.harness().tool_handles(&camera);
        let not_in_view = || DriverError::NotInView { aim: aim.clone() };
        let handles = laid.ok_or_else(not_in_view)?;
        let mut best: Option<Pos2> = None;
        let mut nearest = f32::INFINITY;
        for element in handles.elements().iter().filter(|e| handles.handle(e.id) == Some(handle)) {
            let Some(foot) = handles.foot(element.id) else { continue };
            let off = qymcad_ui::pos_of(foot).distance(at);
            let tip = match &element.shape {
                qymcad_pick::HitShape::Dot(tip) => Some(*tip),
                qymcad_pick::HitShape::Segment(segment) => Some(segment.to),
                qymcad_pick::HitShape::Polyline(_)
                | qymcad_pick::HitShape::Box(_)
                | qymcad_pick::HitShape::Label(_) => None,
            };
            if let Some(tip) = tip
                && off < nearest
            {
                nearest = off;
                best = Some(qymcad_ui::pos_of(tip));
            }
        }
        best.ok_or_else(not_in_view)
    }

    /// Whether the point `at` of the model is the one the view shows where it projects: the face the one picker takes
    /// at that point of the screen stands no nearer the eye than it, within [`hidden_depth`]. The face is the nearest
    /// seen from its front: with the bodies drawn see-through a click takes the face behind, which this check calls
    /// hidden.
    fn seen_at(&mut self, at: Point3, aim: &Aim) -> Result<(), DriverError> {
        let view = self.view()?;
        let camera = view.camera;
        let faces = FacesSeen::Front;
        let space = SpaceScene { scene: &view.scene, camera: &camera, layouts: &[], sketch: None, faces };
        let target = camera.project(at);
        // nothing under the point - an edge on the outline, a place a click is meant to miss - hides nothing
        let Some(seen) = qymcad_viewport::face_at(&space, target.screen) else { return Ok(()) };
        if camera.project(seen).depth.mm < target.depth.mm - hidden_depth(&view.scene, seen) {
            return Err(DriverError::Hidden { aim: aim.clone(), seen });
        }
        Ok(())
    }

    /// Where the point `at` of the model stands in the window; a person who cannot see what to click frames the whole
    /// model first, as the menu of the view offers.
    fn in_space(&mut self, at: Point3, aim: &Aim) -> Result<Pos2, DriverError> {
        if let Some(on) = self.on_screen(at) {
            return Ok(on);
        }
        self.menu(&[key!("menu-view"), key!("menu-fit-view")])?;
        self.on_screen(at).ok_or_else(|| DriverError::NotInView { aim: aim.clone() })
    }

    /// Where the place `at` of the open sketch stands in the window; as in space, a person who cannot see the place on
    /// the sheet frames the whole drawing first.
    fn on_sheet(&mut self, at: Point2, aim: &Aim) -> Result<Pos2, DriverError> {
        if let Some(on) = self.sheet_point(at)? {
            return Ok(on);
        }
        self.menu(&[key!("menu-view"), key!("menu-fit-view")])?;
        self.sheet_point(at)?.ok_or_else(|| DriverError::NotInView { aim: aim.clone() })
    }

    /// Where the row showing `words` stands: a row under the Origin of the tree, which stands folded, is reached as a
    /// person reaches it, by unfolding the Origin by its heading first.
    fn row_place(&mut self, words: &str) -> Result<Pos2, DriverError> {
        if let Ok(at) = self.place_of(words) {
            return Ok(at);
        }
        let origin = self.say(key!("tree-origin-node"));
        let heading = self.tree_row_showing(&origin)?;
        self.click(heading.center())?;
        self.place_of(words)
    }

    /// Where the button of the press `press` of the tool in hand stands, by its words.
    fn press_place(&self, press: &qymcad_tool::PressKey) -> Result<Pos2, DriverError> {
        let word = self
            .harness
            .held(|tool| tool.spec.presses.iter().find(|spec| spec.key == *press).map(|spec| spec.word.clone()))
            .flatten()
            .ok_or_else(|| DriverError::NoPress { press: press.clone() })?;
        let words = self.say_message(&word);
        self.place_of(&words)
    }

    /// CLICK WHERE A CLICK OF A CONTRACT LANDS.
    ///
    /// # Errors
    /// As [`Driver::aim`], [`DriverError::Covered`] where a box laid over the view would take the click, and
    /// [`DriverError::StillBusy`] when the program does not come to rest after the click.
    pub fn click_aim(&mut self, aim: &Aim) -> Result<(), DriverError> {
        // with a drag held the next place of the contract is where the drag is carried, the button still down
        if self.dragging() {
            return self.lead_to(aim);
        }
        // a button laid in a folded section ("More options") is reached by opening the section first
        if let Aim::Press(press) = aim {
            self.open_section_holding(
                |cell| matches!(cell, qymcad_tool::BoxCell::Option(qymcad_tool::BoxOption::Press(key)) if key == press),
            )?;
        }
        let at = self.aim(aim)?;
        if in_the_view(aim) && !self.harness().view_open_at(at) {
            return Err(DriverError::Covered { aim: aim.clone() });
        }
        self.click(at)
    }

    /// CLICK WHERE `aim` LANDS THOUGH A BOX OF THE TOOL LIES OVER IT: the box is dragged off it first by a caption in
    /// it, as a person drags it.
    ///
    /// # Errors
    /// As [`Driver::click_aim`]; [`DriverError::Covered`] where nothing to drag lies there, or the box dragged still
    /// covers the place.
    pub fn click_past_box(&mut self, aim: &Aim) -> Result<(), DriverError> {
        match self.click_aim(aim) {
            Err(DriverError::Covered { .. }) => {
                self.box_dragged_off(aim)?;
                self.click_aim(aim)
            }
            done => done,
        }
    }

    /// The box laid over the place of `aim` dragged by its caption nearest that place to the side of the view with
    /// more room.
    fn box_dragged_off(&mut self, aim: &Aim) -> Result<(), DriverError> {
        let at = self.aim(aim)?;
        let clear = self.view()?.clear;
        let harness = self.harness();
        let labels = harness.seen().nodes.iter().filter(|node| node.role == LABEL).filter_map(|node| node.bounds);
        let over_the_view =
            |place: &Pos2| clear.contains(qymcad_ui::screen_of(*place)) && !harness.view_open_at(*place);
        let captions = labels.map(|bounds| bounds.center()).filter(over_the_view);
        let from = captions
            .min_by(|one, other| one.distance(at).total_cmp(&other.distance(at)))
            .ok_or_else(|| DriverError::Covered { aim: aim.clone() })?;
        let middle = f64::midpoint(clear.min.x, clear.max.x);
        let to_side = if qymcad_ui::screen_of(at).x < middle { BOX_ASIDE } else { -BOX_ASIDE };
        self.drag(&DragPath { from, to: from + egui::vec2(to_side, 0.0), button: Button::Primary, steps: None })
    }

    /// THE VIEW TURNED TO LOOK FROM A SIDE, as a person turns it: the place of the view cube of that side clicked at
    /// its middle as the cube lays it, home by the button beside the cube, the turn waited for. A place the cube hides
    /// (the back seen from the front) is reached as a person reaches it: through the place shown nearest it, turned to
    /// first.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] with no 3D view; [`DriverError::NoCubeFace`] for a side the cube has no place of, or
    /// one not reached in [`CUBE_TURNS`] clicks; [`DriverError::StillBusy`] when a turn does not come to rest.
    pub fn look_from(&mut self, side: qymcad_view::StandardView) -> Result<(), DriverError> {
        let cube_size = self.harness().settings().map(|settings| settings.viewport.viewcube).unwrap_or_default();
        let zones = qymcad_view::viewcube_zones();
        let Some(wanted) = zones.iter().find(|zone| zone.view == side) else {
            if side == qymcad_view::StandardView::Home {
                // home is the button beside the cube, not a place of it
                let seen = self.view()?;
                let cube = qymcad_view::CubeLayout::of(seen.clear, seen.camera.orbit.basis(), cube_size);
                return self.click(qymcad_ui::pos_of(cube.home_button().centre()));
            }
            return Err(DriverError::NoCubeFace { side });
        };
        for _ in 0..CUBE_TURNS {
            let seen = self.view()?;
            let cube = qymcad_view::CubeLayout::of(seen.clear, seen.camera.orbit.basis(), cube_size);
            // a place clicked where the cube shows it: its own middle lands on it, not on the home button under the
            // cube, which the corner below the home view reaches
            let home = cube.home_button();
            let shown = |zone: &qymcad_view::ViewCubeZone| {
                let middle = zone.middle(&cube);
                !home.contains(middle)
                    && qymcad_view::viewcube_zone_at(&cube, middle).is_some_and(|under| under.view == zone.view)
            };
            if shown(wanted) {
                // a click settles, and settling waits for the turn to arrive
                return self.click(qymcad_ui::pos_of(wanted.middle(&cube)));
            }
            let toward = wanted.dir.get();
            let mut best: Option<&qymcad_view::ViewCubeZone> = None;
            // a zone the view already looks straight at turns nothing: it is not clicked again
            let ahead = seen.camera.basis().forward.get();
            for zone in zones.iter().filter(|zone| shown(zone) && zone.dir.get().dot(ahead) > -STRAIGHT_ON) {
                if best.is_none_or(|was| zone.dir.get().dot(toward) > was.dir.get().dot(toward)) {
                    best = Some(zone);
                }
            }
            let Some(through) = best else { break };
            self.click(qymcad_ui::pos_of(through.middle(&cube)))?;
        }
        Err(DriverError::NoCubeFace { side })
    }

    /// A STEP DONE WITH THE VIEW TURNED TO `side`, as a person turns the view to what the home view hides, and turned
    /// home after it.
    ///
    /// # Errors
    /// The step's own error first; else what [`Driver::look_from`] answers turning the view there or home.
    pub fn looking_from<T>(
        &mut self,
        side: qymcad_view::StandardView,
        step: impl FnOnce(&mut Driver) -> Result<T, DriverError>,
    ) -> Result<T, DriverError> {
        self.look_from(side)?;
        let done = step(self);
        let home = self.look_from(qymcad_view::StandardView::Home);
        let answer = done?;
        home.map(|()| answer)
    }

    /// Where a point of the model stands in the window, by the camera of the view shown; `None` outside the view.
    pub fn on_screen(&mut self, at: Point3) -> Option<Pos2> {
        let view = self.view().ok()?;
        clicked_in_view(view.clear, view.camera.project(at).screen)
    }

    /// THE PLACE OF A CURVE OF THE OPEN SKETCH nearest `near`, on the sheet: of every curve the sketch holds, the
    /// one passing nearest.
    ///
    /// # Errors
    /// [`DriverError::NoOpenSketch`] when no sketch is open or it holds no curve.
    pub fn on_curve(&mut self, near: Point2) -> Result<Point2, DriverError> {
        let sketch = self.view()?.sketch.ok_or(DriverError::NoOpenSketch)?;
        self.harness()
            .read(|read| {
                let doc = read.doc();
                let held = doc.sketch(sketch)?;
                held.entities
                    .iter()
                    .filter_map(|entity| held.curve(entity))
                    .map(|curve| curve.nearest(near).point)
                    .min_by(|a, b| a.distance(near).total_cmp(&b.distance(near)))
            })
            .flatten()
            .ok_or(DriverError::NoOpenSketch)
    }

    /// Where a point of the sheet of the open sketch stands in the window, the sheet zoomed out by the wheel at the
    /// middle of the view until it shows the point, as a person does who draws past the edge; `None` when it never
    /// does.
    fn sheet_point(&mut self, at: Point2) -> Result<Option<Pos2>, DriverError> {
        let mut lines = -1.0;
        let mut far = f32::INFINITY;
        for _ in 0..SHEET_ZOOMS {
            if let Some(on) = self.sheet_on_screen(at)? {
                return Ok(Some(on));
            }
            let view = self.view()?;
            let middle = qymcad_ui::pos_of(view.clear.centre());
            let sketch = view.sketch.and_then(|sketch| view.scene.sketch(sketch)).ok_or(DriverError::NoOpenSketch)?;
            let now = qymcad_ui::pos_of(view.camera.project(sketch.lift(at)).screen).distance(middle);
            // the wheel turned the wrong way brought the point further out: it turns the other way from then on
            if now > far {
                lines = -lines;
            }
            far = now;
            self.wheel(middle, lines)?;
        }
        Ok(None)
    }

    /// Where a point of the sheet of the open sketch stands in the window; `None` outside the view.
    ///
    /// # Errors
    /// [`DriverError::NoOpenSketch`] when no sketch is open or the scene does not show it.
    pub fn sheet_on_screen(&mut self, at: Point2) -> Result<Option<Pos2>, DriverError> {
        let view = self.view()?;
        let sketch = view.sketch.and_then(|sketch| view.scene.sketch(sketch)).ok_or(DriverError::NoOpenSketch)?;
        Ok(clicked_in_view(view.clear, view.camera.project(sketch.lift(at)).screen))
    }
}

/// How far inside the clear view a place is clicked, logical points: past the grip by which a panel at the edge of the
/// view is resized, which reaches 5 into the view (egui's `resize_grab_radius_side`). Measured: a side wheeled to
/// x = 987.5 of a view clear to 990 was clicked on the grip of the panel at the right, 987 to 993, and nothing was
/// taken.
const CLICK_INSIDE: f64 = 8.0;

/// Whether a click of `aim` lands in the view, not on a row of a panel or a button of a bar.
fn in_the_view(aim: &Aim) -> bool {
    match aim {
        Aim::Face(_)
        | Aim::Edge(_)
        | Aim::Vertex(_)
        | Aim::Space(_)
        | Aim::DatumAxis(_)
        | Aim::DatumPoint(_)
        | Aim::Sheet(_)
        | Aim::OnCurve(_)
        | Aim::Handle { .. } => true,
        Aim::Row(_) | Aim::Named(_) | Aim::Press(_) => false,
    }
}

/// Where a place of the view at `screen` is clicked: `None` under a panel over the view or on the grip at its edge,
/// where a click lands on the panel.
fn clicked_in_view(clear: qymcad_view::ScreenRect, screen: qymcad_view::ScreenPoint) -> Option<Pos2> {
    let inside = qymcad_view::ScreenVec { x: CLICK_INSIDE, y: CLICK_INSIDE };
    let within = qymcad_view::ScreenRect {
        min: clear.min.moved(inside),
        max: clear.max.moved(qymcad_view::ScreenVec { x: -CLICK_INSIDE, y: -CLICK_INSIDE }),
    };
    within.contains(screen).then(|| qymcad_ui::pos_of(screen))
}

/// The most turns of the wheel a point of the sheet out of view is looked for with.
const SHEET_ZOOMS: u32 = 12;

/// How much nearer the eye than the point clicked the face the view shows there may stand before the point is hidden,
/// mm: the faces are picked on their triangles, which stand off a hollow face toward the eye by the deflection of the
/// drawing, that over the cosine of a glancing look. The coarsest deflection of the largest body shown
/// ([`qymcad_kernel_port::GeomQuality::deflection`]) times [`GLANCING`], so no density of the drawing hides a point
/// that is seen; a face hidden behind a wall stands the wall's thickness nearer, far past it.
fn hidden_depth(scene: &qymcad_scene::Scene, seen: Point3) -> f64 {
    // the smallest body whose box holds the point seen: the one the face belongs to, a thin wall of a small part not
    // judged by the deflection of the largest body of an assembly
    let holds = |span: &qymcad_math::Span3| {
        let inside = |low: f64, at: f64, high: f64| low - BOX_SLACK_MM <= at && at <= high + BOX_SLACK_MM;
        inside(span.min.x, seen.x, span.max.x)
            && inside(span.min.y, seen.y, span.max.y)
            && inside(span.min.z, seen.z, span.max.z)
    };
    let diagonal = scene
        .items()
        .iter()
        .filter_map(qymcad_scene::SceneItem::bounds)
        .filter(holds)
        .map(|span| span.max.distance(span.min))
        .fold(f64::INFINITY, f64::min);
    let diagonal = if diagonal.is_finite() { diagonal } else { 0.0 };
    qymcad_kernel_port::GeomQuality::Draft.deflection(qymcad_math::Length::mm(diagonal)).mm * GLANCING
}

/// How far outside its box a point of a body may stand and still be its, mm: the box is of the triangles drawn.
const BOX_SLACK_MM: f64 = 0.01;

/// How many times the deflection a face looked at glancingly stands off along the ray: 1 / cos 75 deg, about 3.9.
const GLANCING: f64 = 4.0;

/// The most clicks on the view cube a side it hides is reached in: the back seen from the front is reached through
/// the edge between them and the top, two clicks.
const CUBE_TURNS: u32 = 4;

/// How near the direction of a zone of the cube may stand to the way back to the eye before the view is taken to look
/// straight at it already: the cosine of half a degree.
const STRAIGHT_ON: f64 = 0.999_96;
