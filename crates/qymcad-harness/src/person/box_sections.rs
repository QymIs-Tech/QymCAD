//! THE SECTIONS AND THE SETS OF THE BOX OF THE TOOL IN HAND, as a person reaches them: whether the box lays a switch,
//! a folded section opened by its title before what it holds is reached, a new set of a slot opened by "Add a set". The
//! one job owned here: reaching what the box holds behind a section or a set.

use qymcad_phrase::{Phrase, key};
use qymcad_tool::{BoxCell, FieldKey, section_open};

use crate::{Driver, DriverError};

impl Driver {
    /// Whether the tool in hand lays the switch `switch` in its box: there it is reached once a pick brings the box up.
    #[must_use]
    pub fn in_box(&self, switch: &qymcad_tool::SwitchKey) -> bool {
        self.harness()
            .held(|tool| {
                tool.spec
                    .layout
                    .sections
                    .iter()
                    .flat_map(|s| &s.rows)
                    .flat_map(|r| &r.cells)
                    .any(|cell| matches!(cell, BoxCell::Option(qymcad_tool::BoxOption::Switch(key)) if key == switch))
            })
            .unwrap_or(false)
    }

    /// OPEN THE SECTION OF THE BOX that holds `field`, by its title, when it stands folded: a person opens it to reach
    /// the field.
    pub(super) fn open_section_of(&mut self, field: &FieldKey) -> Result<(), DriverError> {
        self.open_section_holding(|cell| matches!(cell, BoxCell::Field(f) if f.key == *field))
    }

    /// OPEN THE SECTION OF THE BOX holding a cell `holds` takes, by its title, when it stands folded: a field or a
    /// switch laid in a folded section is reached as a person reaches it, by opening the section first.
    pub(super) fn open_section_holding(&mut self, holds: impl Fn(&BoxCell) -> bool) -> Result<(), DriverError> {
        let title = self.harness().held(|tool| {
            let at = tool
                .spec
                .layout
                .sections
                .iter()
                .position(|section| section.rows.iter().flat_map(|r| &r.cells).any(&holds))?;
            let at = u32::try_from(at).ok()?;
            let section = tool.spec.layout.sections.get(usize::try_from(at).ok()?)?;
            let folded = !section_open(tool.spec, tool.state, at);
            folded.then(|| section.title.as_ref().map(|title| title.phrase(&tool.derived.names))).flatten()
        });
        match title.flatten() {
            Some(title) => {
                let words = self.harness().say(&title);
                self.press_words(&words)
            }
            None => Ok(()),
        }
    }

    /// OPEN A NEW SET of the values of a slot of the tool in hand: "+" under the rows of its sets pressed, so the
    /// values picked from now on go into it.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the box shows no "+".
    pub fn new_set(&mut self) -> Result<(), DriverError> {
        let words = self.harness().say(&Phrase::new(key!("cmd-new-set")));
        self.press_words(&words)?;
        self.settle()
    }
}
