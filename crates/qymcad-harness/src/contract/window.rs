//! THE WINDOW AROUND A TOOL: the bar of the tools of the workbench and the 3D view stand still when the tool is taken
//! and put down, the bar of the tool in hand stands still while its clicks are made, the camera comes back when it is
//! put down; a change of the language in the settings window, made with the tool in hand, keeps the tool, its box and
//! the text of every field.

use qymcad_tool::{FieldKey, SkipWhy};

use super::PointFault;
use super::flow::Run;
use super::points::{Done, unless};
use crate::check::StepKind;
use crate::error::DriverError;

impl Run<'_> {
    /// THE BARS AND THE VIEW STAY: the bar of the tools and the rectangle of the view are the same at rest, with the
    /// tool in hand and after it is put down; the bar of the tool in hand (its name on it) stands where it stood when
    /// taken after the ordinary clicks; the camera with the tool in hand and after it is put down is the camera at rest,
    /// for every tool but one of the view, which moves the camera by its nature.
    pub(super) fn bar_stays(&mut self) -> Result<Done, DriverError> {
        let rest = self.at_rest()?;
        self.take()?;
        let held = self.stand()?;
        let name = self.driver.say_message(&self.spec.head.name);
        // the head of the bar of the command, read on that bar: the row under it may grow to a second row on a narrow
        // window and move the panels below, which is no move of the bar
        let taken = self.driver.command_bar_rect(&name);
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        let used = if self.in_hand() { self.driver.command_bar_rect(&name) } else { taken };
        self.down()?;
        self.finish_opened(rest.sketch)?;
        let down = self.stand()?;
        Ok(Done::of(self.stand_faults(&Stands { rest: rest.stand, held, down }, Bars { taken, used })))
    }

    /// The window at rest on a fresh fixture: a person who cannot see where the clicks go turns the wheel before taking
    /// the tool, so the view at rest is the view the clicks are made in and a turn of the wheel the harness makes to
    /// reach a pick is not the tool's.
    fn at_rest(&mut self) -> Result<Rest, DriverError> {
        self.fresh()?;
        let picks = self.contract.picks.clone();
        for pick in picks.iter().filter(|pick| in_the_view(pick)) {
            let _seen = self.driver.aim(pick)?;
        }
        let stand = self.stand()?;
        let sketch = self.driver.view()?.sketch;
        Ok(Rest { stand, sketch })
    }

    /// A tool whose click opens a sketch (a sketch laid on a face) has applied: the sketch is finished, as a person
    /// finishes it, before the bar and the view are read again.
    fn finish_opened(&mut self, rest_sketch: Option<qymcad_doc::Id<qymcad_doc::SketchRec>>) -> Result<(), DriverError> {
        if rest_sketch.is_none() {
            self.finish_open_sketch()?;
        }
        Ok(())
    }

    /// THE SKETCH OPEN FINISHED, as a person finishes it: a new sketch left empty is taken back by its finish (opened
    /// by mistake, by the program's own rule [`qymcad_session::SessionView::sketch_as_made`]), so a line is drawn in
    /// such a one first, as a person draws in the sketch they meant; nothing with no sketch open.
    pub(super) fn finish_open_sketch(&mut self) -> Result<(), DriverError> {
        let Some(sketch) = self.driver.view()?.sketch else { return Ok(()) };
        let as_made = self.driver.harness().read(|read| read.sketch_as_made(sketch)).unwrap_or(false);
        if as_made {
            let ends = [qymcad_math::Point2 { x: 1.0, y: 1.0 }, qymcad_math::Point2 { x: 4.0, y: 2.0 }];
            let drawn = crate::fixture::steps::lines(self.driver, &ends);
            self.watched("a line drawn in the sketch", StepKind::Edit, drawn)?;
        }
        let finished = self.driver.finish_open();
        self.watched("the sketch finished", StepKind::Edit, finished)
    }

    /// Whether the view moved: its rectangle with the tool in hand against at rest, or after the tool against with it.
    /// A panel beside the view widened by what the tool listed, as the released panel of joints did, narrows the view
    /// from its right after Apply and moves nothing else.
    fn view_moved(&self, stands: &Stands) -> bool {
        let widens = self.contract.skips.iter().any(|skip| skip.why == SkipWhy::ListWidensPanel);
        let then = stands.held.camera.viewport;
        let now = stands.down.camera.viewport;
        let level = qymcad_view::ScreenPoint { x: now.max.x, ..then.max } == now.max;
        let narrowed = then.min == now.min && level && now.max.x <= then.max.x;
        let after = if widens { !narrowed } else { then != now };
        stands.rest.camera.viewport != stands.held.camera.viewport || after
    }

    /// What moved: a button of the bar of tools, the view, the bar of the tool in hand, or the camera of a tool that
    /// is none of the view.
    fn stand_faults(&self, stands: &Stands, bars: Bars) -> Vec<PointFault> {
        let mut faults = Vec::new();
        // every button of the bar at rest stands where it stood with the tool in hand and after it is put down; a
        // button of the tool's own bar named as a command is no button of the bar of tools
        let stays = |then: &Stand| stands.rest.tools.iter().all(|button| then.tools.contains(button));
        faults.extend(unless((!stays(&stands.held) || !stays(&stands.down)).then_some(PointFault::ToolsBarMoved)));
        faults.extend(unless(self.view_moved(stands).then_some(PointFault::Moved)));
        // where the head stands, its top left corner: the row may grow a point taller with Apply and Cancel beside it
        let corner = |rect: Option<egui::Rect>| rect.map(|rect| rect.min);
        faults.extend(unless((corner(bars.taken) != corner(bars.used)).then_some(PointFault::CommandBarMoved)));
        // a measure, a switch of the bar, a constraint move no camera either: only a tool of the view turns it, and one
        // that frames the plate it chooses
        let views = self.spec.product.each().contains(&qymcad_tool::ProductKind::View)
            || self.contract.skips.iter().any(|skip| skip.why == SkipWhy::FramesWhatItLays);
        let moved = stands.held.looks_otherwise(&stands.rest) || stands.down.looks_otherwise(&stands.rest);
        faults.extend(unless((!views && moved).then_some(PointFault::CameraMoved)));
        faults
    }

    /// Where the bar of the tools and the camera of the view stand now.
    fn stand(&mut self) -> Result<Stand, DriverError> {
        let tools = self.driver.command_buttons();
        let camera = self.driver.view()?.camera;
        Ok(Stand { tools, camera })
    }

    /// A CHANGE OF LANGUAGE KEEPS THE BOX: after the ordinary clicks and the first typical value typed, the language
    /// switched in the settings window leaves the tool in hand, the language changed, and every field shown after its
    /// caption (said in the new language) holding the text it held; the language is switched back after, and the
    /// document is as the ordinary clicks left it (a drawing has laid its shape by them, a step of its own). A tool
    /// its ordinary clicks apply and put down (a constraint laid at once, a text placed by its click: the released ones
    /// were put down so) is in hand with nothing to keep after them; it is held instead with every click but the last
    /// made, its box shown and nothing applied, and the switch is judged there.
    pub(super) fn language_keeps_box(&mut self) -> Result<Done, DriverError> {
        let mut before = self.ordinary_kept()?;
        let puts_down = self.spec.after_apply.puts_down_at_factory();
        if puts_down && !self.in_hand() {
            before = self.fresh()?;
            self.take()?;
            let picks = self.picks_after_take();
            self.click_all(picks.split_last().map_or(&[][..], |(_, rest)| rest))?;
        }
        if let Some(case) = self.typed_case() {
            self.type_number(&case.field, case.typical)?;
        }
        let held = self.field_texts();
        let language = self.driver.harness().settings().map(|settings| settings.general.language.clone());
        let switched = self.driver.switch_language();
        let switch = self.watched_answer("the language switched", switched)?;
        if let Some(watch) = self.watch.as_mut() {
            watch.step(self.driver, "the language seen", Ok(StepKind::Look));
        }
        let now = self.driver.harness().settings().map(|settings| settings.general.language.clone());
        let mut faults = unless((now == language).then_some(PointFault::LanguageNotChanged));
        faults.extend(unless((!self.in_hand()).then_some(PointFault::NotInHand)));
        let after = self.field_texts();
        for field in held.iter().filter(|field| !after.contains(field)) {
            faults.push(PointFault::BoxLost { field: field.field.clone() });
        }
        let back = self.driver.switch_back(switch);
        self.watched_answer("the language switched back", back)?;
        self.down()?;
        faults.extend(self.unchanged(&before).err());
        Ok(Done::of(faults))
    }

    /// The text of every field the tool in hand shows, read on screen after its caption in the language shown.
    fn field_texts(&mut self) -> Vec<FieldText> {
        let shown = self
            .driver
            .harness()
            .held(|tool| {
                let captioned = |spec: &&qymcad_tool::FieldSpec| Captioned {
                    field: spec.key.clone(),
                    caption: tool.derived.field_words(spec),
                };
                tool.shown_fields().iter().map(captioned).collect::<Vec<_>>()
            })
            .unwrap_or_default();
        shown
            .into_iter()
            .map(|Captioned { field, caption }| {
                let words = self.driver.harness().say(&caption);
                let text = self.driver.field_at_geometry(&words).and_then(|node| node.value);
                FieldText { field, text }
            })
            .collect()
    }
}

/// Whether a click lands in the view (a place of the model or the sheet), which the wheel may have to bring into it; a
/// row of the tree and a button of the bar are no place of the view.
fn in_the_view(aim: &qymcad_tool::Aim) -> bool {
    use qymcad_tool::Aim;
    match aim {
        Aim::Face(_)
        | Aim::Edge(_)
        | Aim::Vertex(_)
        | Aim::Sheet(_)
        | Aim::OnCurve(_)
        | Aim::Space(_)
        | Aim::DatumAxis(_)
        | Aim::DatumPoint(_)
        | Aim::Handle { .. } => true,
        Aim::Row(_) | Aim::Named(_) | Aim::Press(_) => false,
    }
}

/// The window at rest before the tool is taken: the bar of the tools and the camera, and the sketch open.
struct Rest {
    stand: Stand,
    sketch: Option<qymcad_doc::Id<qymcad_doc::SketchRec>>,
}

/// Where the bars and the camera stood at rest, with the tool in hand, and after it was put down.
struct Stands {
    rest: Stand,
    held: Stand,
    down: Stand,
}

/// Where the bar of the tool in hand stood when it was taken and after its clicks.
#[derive(Clone, Copy)]
struct Bars {
    taken: Option<egui::Rect>,
    used: Option<egui::Rect>,
}

/// Where the bar of the tools and the camera stand.
struct Stand {
    tools: Vec<crate::driver::CommandButton>,
    camera: qymcad_view::Camera,
}

impl Stand {
    /// Whether the camera looks otherwise than it did `then`: its turn, its centre, its zoom or its projection. What
    /// the scene occupies (the extent the depth range is read from) grows with what a tool lays and is no move of the
    /// camera: a point laid at (60, 10) took the extent from a sphere of 25 about (20, 15) to one of 33.5 about
    /// (30, 15), the view as it was.
    fn looks_otherwise(&self, then: &Stand) -> bool {
        let now = &self.camera;
        let was = &then.camera;
        now.orbit != was.orbit
            || now.target != was.target
            || now.scale != was.scale
            || now.framed_at != was.framed_at
            || now.projection != was.projection
    }
}

/// A field shown and its caption.
struct Captioned {
    field: FieldKey,
    caption: qymcad_phrase::Phrase,
}

/// The text a field shows on screen; `None` when it is not on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FieldText {
    field: FieldKey,
    text: Option<String>,
}
