//! THE ORDINARY PICKS TAKEN: each click of the contract taken with no refusal; the first of a command held by its
//! slot, named on its bar and lit as an input of the tool, and, for a slot of many values, let go by a second click.

use qymcad_tool::{Aim, Flow, Takes};

use super::PointFault;
use super::flow::Run;
use super::points::Done;
use crate::error::DriverError;

/// What a person sees of a command in hand: how many values each slot holds, the words of its bar, the inputs it
/// lights.
#[derive(PartialEq)]
struct Seen {
    /// The values held, slot by slot in the order of the spec.
    held: Vec<usize>,
    /// The words on the line of its bar; empty when its name is not found on screen.
    bar: Vec<String>,
    /// What the window lights of the tool: the picks it holds lit as the selection is, and the inputs it draws over
    /// the view (the plane taken).
    lit: qymcad_raster::OverlayList,
    /// The whole bodies and components the scene paints hot as held: a whole body taken is lit by its own look, not
    /// by an overlay.
    painted: Vec<qymcad_scene::ItemLook>,
    /// How many joints the slots hold: a joint taken is lit by its row in the list of the rules.
    joints: usize,
}

/// Whether the first ordinary pick was clicked already by the check of it, and stands taken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstPick {
    /// Clicked and taken: the ordinary picks go on from the second.
    Taken,
    /// Not clicked: the ordinary picks start from it.
    Left,
}

impl Run<'_> {
    /// The ordinary clicks are taken: none is refused, the tool stays in hand or applies.
    pub(super) fn picks(&mut self) -> Result<Done, DriverError> {
        let before = self.fresh()?;
        self.take()?;
        let mut faults = Vec::new();
        let picks = self.picks_after_take();
        let mut first = FirstPick::Left;
        if let Some(aim) = picks.first().filter(|aim| self.lit_and_named(aim)) {
            first = FirstPick::Taken;
            faults.extend(self.taken_and_let_go(aim, picks.get(1))?);
        }
        let skip = usize::from(first == FirstPick::Taken);
        for aim in picks.iter().skip(skip) {
            self.click(aim)?;
            let said = self.refusals(&before);
            if !said.is_empty() {
                faults.push(PointFault::OtherRefusal { said });
            }
        }
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Whether a click on `aim` is a pick a command shows: a thing of the model, not a point of space or of the sheet
    /// nor a button of the bar.
    fn lit_and_named(&self, aim: &Aim) -> bool {
        self.spec.flow == Flow::Command && !matches!(aim, Aim::Space(_) | Aim::Sheet(_) | Aim::Press(_))
    }

    /// THE FIRST PICK HELD, NAMED AND LIT: clicked, its slot holds more, the bar says otherwise and the tool lights
    /// another input. For a slot of many values a second click lets it go - the values held, the bar and the inputs as
    /// before the first click - and a third takes it again, for the ordinary picks to go on from the second. A slot of
    /// one value keeps its value on a second click, as a pick of the value held does there, so it is not clicked again.
    /// Nor is a pick the contract makes twice running (`next` is the same aim): there the second click goes to the next
    /// slot by design (a face, then the sheet lying on it), not back to the first, and the let-go of that first slot is
    /// not judged here.
    fn taken_and_let_go(&mut self, aim: &Aim, next: Option<&Aim>) -> Result<Vec<PointFault>, DriverError> {
        let untaken = self.seen();
        self.click(aim)?;
        // a tool its first pick finishes (a sketch laid on the face) has nothing more to show of it
        let (Some(untaken), Some(taken)) = (untaken, self.seen()) else { return Ok(Vec::new()) };
        let mut faults = Vec::new();
        if taken.held == untaken.held {
            faults.push(PointFault::PickNotHeld);
        }
        if !untaken.bar.is_empty() && taken.bar == untaken.bar {
            faults.push(PointFault::PickNotNamed);
        }
        // a joint this click took (by the relation) is lit by its row in the list of the rules, as the released row of
        // a joint held stood lit, not in the view this light is read from
        if taken.lit == untaken.lit && taken.painted == untaken.painted && taken.joints == untaken.joints {
            faults.push(PointFault::PickNotLit);
        }
        if self.first_slot_takes_many() && next != Some(aim) {
            self.click(aim)?;
            if self.seen().is_some_and(|again| again != untaken) {
                faults.push(PointFault::PickNotLetGo);
            }
            self.click(aim)?;
        }
        Ok(faults)
    }

    /// Whether the first slot of the tool takes any number of values: a pick of a value it holds takes it out.
    fn first_slot_takes_many(&self) -> bool {
        self.spec.slots.first().is_some_and(|slot| matches!(slot.takes, Takes::Many { .. }))
    }

    /// What a person sees of the tool in hand; `None` with no tool in hand.
    fn seen(&mut self) -> Option<Seen> {
        let slots = &self.spec.slots;
        let shown = self.driver.view().ok()?;
        let scene = shown.scene;
        let sag = qymcad_math::tol::sag_on_screen(shown.camera.scale.px_per_mm);
        let seen = self.driver.harness().held(|tool| {
            let mut lit = qymcad_viewport::HeldLit::of(tool).overlays(&scene, sag);
            lit.items.extend(tool.derived.inputs.items.iter().cloned());
            let painted = qymcad_viewport::held_painted(tool);
            let joints = tool
                .state
                .slots
                .values()
                .flat_map(qymcad_tool::SlotFill::values)
                .filter(|value| {
                    value.stands_on().is_some_and(|picked| {
                        matches!(picked.item, qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Joint(_)))
                    })
                })
                .count();
            Seen {
                joints,
                held: slots
                    .iter()
                    .map(|slot| tool.state.slots.get(&slot.key).map_or(0, |fill| fill.values().len()))
                    .collect(),
                bar: Vec::new(),
                lit,
                painted,
            }
        })?;
        Some(Seen { bar: self.bar_words(), ..seen })
    }

    /// The words on the line of the bar of the tool in hand: every widget whose middle stands between the top and the
    /// bottom of the caption of the tool's name on it; none when the caption is not on screen.
    fn bar_words(&self) -> Vec<String> {
        let name = self.driver.say_message(&self.spec.head.name);
        let Some(line) = self.driver.caption(&name).and_then(|node| node.bounds) else { return Vec::new() };
        self.driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.bounds.is_some_and(|rect| (line.top()..=line.bottom()).contains(&rect.center().y)))
            .filter_map(|node| crate::words_of(node).map(str::to_owned))
            .collect()
    }
}
