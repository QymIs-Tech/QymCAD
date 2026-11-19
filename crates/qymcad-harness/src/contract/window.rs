//! THE WINDOW AROUND A TOOL: the bar of the tools of the workbench and the 3D view stand still when the tool is taken
//! and put down, the bar of the tool in hand stands still while its clicks are made, the camera comes back when it is
//! put down; a change of the language in the settings window, made with the tool in hand, keeps the tool, its box and
//! the text of every field.

use qymcad_tool::{FieldKey, SkipWhy, number_text};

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
        self.fresh()?;
        // a person who cannot see where the clicks go turns the wheel before taking the tool: the view at rest is the
        // view the clicks are made in, so a turn of the wheel the harness makes to reach a pick is not the tool's
        let picks = self.contract.picks.clone();
        for pick in picks.iter().filter(|pick| in_the_view(pick)) {
            let _seen = self.driver.aim(pick)?;
        }
        let rest = self.stand()?;
        let rest_sketch = self.driver.view()?.sketch;
        self.take()?;
        let held = self.stand()?;
        let name = self.driver.say_message(&self.spec.head.name);
        let taken_bar = self.driver.widget(&name).and_then(|node| node.bounds);
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        // the bar stands where it stood when a widget of its name still stands there: the clicks may lay a record the
        // panel lists under the same name (a dimension listed as "Dimension"), which is no bar
        let still = |bounds| self.driver.widgets(&name).iter().any(|node| node.bounds == bounds);
        let used_bar = if !self.in_hand() || still(taken_bar) {
            taken_bar
        } else {
            self.driver.widget(&name).and_then(|node| node.bounds)
        };
        self.down()?;
        // a tool whose click opens a sketch (a sketch laid on a face) has applied: the sketch is finished, as a person
        // finishes it, before the bar and the view are read again
        if self.driver.view()?.sketch.is_some() && rest_sketch.is_none() {
            let finished = self.driver.finish_sketch();
            self.watched("the sketch finished", StepKind::Edit, finished)?;
        }
        let down = self.stand()?;
        let mut faults = Vec::new();
        // every button of the bar at rest stands where it stood with the tool in hand and after it is put down; a
        // button of the tool's own bar named as a command is no button of the bar of tools
        let stays = |then: &Stand| rest.tools.iter().all(|button| then.tools.contains(button));
        faults.extend(unless((!stays(&held) || !stays(&down)).then_some(PointFault::ToolsBarMoved)));
        // a panel beside the view widened by what the tool listed, as the released panel of joints did, narrows the
        // view from its right after Apply and moves nothing else
        let widens = self.contract.skips.iter().any(|skip| skip.why == SkipWhy::ListWidensPanel);
        let (then, now) = (held.camera.viewport, down.camera.viewport);
        let level = qymcad_view::ScreenPoint { x: now.max.x, ..then.max } == now.max;
        let narrowed = then.min == now.min && level && now.max.x <= then.max.x;
        let after = if widens { !narrowed } else { then != now };
        let view_moved = rest.camera.viewport != held.camera.viewport || after;
        faults.extend(unless(view_moved.then_some(PointFault::Moved)));
        faults.extend(unless((taken_bar != used_bar).then_some(PointFault::CommandBarMoved)));
        // a measure, a switch of the bar, a constraint move no camera either: only a tool of the view turns it
        let views = self.spec.product.each().contains(&qymcad_tool::ProductKind::View);
        let moved = held.looks_otherwise(&rest) || down.looks_otherwise(&rest);
        faults.extend(unless((!views && moved).then_some(PointFault::CameraMoved)));
        Ok(Done::of(faults))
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
        let puts_down =
            matches!(self.spec.after_apply, qymcad_tool::AfterApply::PutDown | qymcad_tool::AfterApply::PutDownEmpty);
        if puts_down && !self.in_hand() {
            before = self.fresh()?;
            self.take()?;
            let picks = self.picks_after_take();
            self.click_all(picks.split_last().map_or(&[][..], |(_, rest)| rest))?;
        }
        if let Some(case) = self.typed_case() {
            self.type_text(&case.field, &number_text(case.typical))?;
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
        | Aim::DatumPoint(_) => true,
        Aim::Row(_) | Aim::Named(_) | Aim::Press(_) => false,
    }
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
