//! WHERE A CLICK OF A CONTRACT LANDS ON THE WINDOW: a point of the model projected by the camera the window draws the
//! view with (its viewport the rectangle of the view in window points), a point of the sheet lifted onto the plane the
//! scene shows the open sketch on first, a row of the tree or a button of the tool's bar found by its words.

use egui::Pos2;
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::Aim;

use super::Driver;
use crate::error::DriverError;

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
            Aim::Face(at)
            | Aim::Edge(at)
            | Aim::Vertex(at)
            | Aim::Space(at)
            | Aim::DatumAxis(at)
            | Aim::DatumPoint(at) => self.in_space(*at, aim),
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
        let laid = self.harness().held(|tool| qymcad_viewport::ToolHandles::lay(tool, &camera));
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
    /// As [`Driver::aim`], and [`DriverError::StillBusy`] when the program does not come to rest after the click.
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
        self.click(at)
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
