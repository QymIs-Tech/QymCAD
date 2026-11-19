//! THE BAR OF THE PATH: where the person stands - the steps from the top of the document down to what is open, each a
//! button that goes back to it - the button that leaves what is open, and the switches the contributions give, group
//! by group with a line between. The program gives the words, the icons and the switches; the bar lays them out and
//! says what was asked.

use egui::{Color32, RichText, Ui};
use egui_phosphor::regular as ph;

/// ONE STEP OF THE PATH: its icon (a glyph of the toolkit's icon font), its name and what it is to the person.
pub struct Crumb {
    /// The icon glyph.
    pub icon: &'static str,
    /// The name, said by the program.
    pub name: String,
    /// What the step is.
    pub step: Step,
}

/// WHAT A STEP OF THE PATH IS to the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// A step above where the person stands: a button that goes back to it.
    Above,
    /// The step where the person stands: a button, lit.
    Here,
    /// What is open for editing inside the last step: named in the colour of a hint, not a button - the button that
    /// leaves closes it.
    Open,
}

/// THE BUTTON THAT LEAVES what is open: its word and its hint, said by the program.
pub struct Leave {
    /// The word on the button.
    pub word: String,
    /// The hint on hover.
    pub hint: String,
}

/// THE BAR OF THE PATH to lay out.
pub struct PathBar<'a> {
    /// The steps, from the top of the document.
    pub crumbs: &'a [Crumb],
    /// The button that leaves, when there is something to leave.
    pub leave: Option<Leave>,
    /// The colour of what is open, from the program's scheme.
    pub open_colour: Color32,
}

/// WHAT THE PERSON ASKED of the bar of the path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathAsk {
    /// Go back to a step of the path.
    GoTo {
        /// The step's place in the path, from the top.
        step: usize,
    },
    /// Leave what is open.
    Leave,
}

/// LAY THE BAR OF THE PATH, then the switches `switches` lays, in lines that wrap: a bar put at a side lays its words
/// in lines rather than running out of its strip.
pub fn path_bar(ui: &mut Ui, bar: &PathBar<'_>, switches: impl FnOnce(&mut Ui)) -> Option<PathAsk> {
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        for (step, crumb) in bar.crumbs.iter().enumerate() {
            if step > 0 {
                ui.label(RichText::new(ph::CARET_RIGHT).weak().small());
            }
            let words = format!("{} {}", crumb.icon, crumb.name);
            match crumb.step {
                Step::Open => {
                    ui.label(RichText::new(words).color(bar.open_colour));
                }
                Step::Above | Step::Here => {
                    if ui.selectable_label(crumb.step == Step::Here, words).clicked() {
                        asked = Some(PathAsk::GoTo { step });
                    }
                }
            }
        }
        if let Some(leave) = &bar.leave
            && ui.button(&leave.word).on_hover_text(&leave.hint).clicked()
        {
            asked = Some(PathAsk::Leave);
        }
        ui.separator();
        switches(ui);
    });
    asked
}
