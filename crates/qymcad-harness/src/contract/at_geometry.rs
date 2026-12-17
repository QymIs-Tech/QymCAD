//! WHETHER THE NUMBERS OF A TOOL STAND AT THE GEOMETRY: every field of the tool in hand found on screen by its caption,
//! inside the view, the fields of one place in one box, the box clear of the place of the last click.

use qymcad_tool::FieldKey;

use super::PointFault;
use super::flow::Run;
use super::points::{Done, unless};
use crate::error::DriverError;

impl Run<'_> {
    /// Every number stands at the geometry: inside the view, none in a bar, and the box of them beside the place of
    /// the last click, never over it - the pointer stays where the person clicked, and the box does not hide it.
    pub(super) fn at_geometry(&mut self) -> Result<Done, DriverError> {
        self.ordinary()?;
        let view = self.driver.view()?.camera.viewport;
        let pointer = match self.contract.picks.last() {
            Some(last) => Some(self.driver.aim(last)?),
            None => None,
        };
        let mut faults = Vec::new();
        // the fields of one place stand in one box (the frame's rule): a box at each handle of a gizmo judged apart
        let mut boxes: Vec<PlaceBox> = Vec::new();
        self.open_every_section()?;
        for shown in self.shown_captions() {
            // the field at the geometry first: a panel beside the view may show the same caption
            match self.at_geometry_by_words(&shown) {
                Some(Beside { field, label }) => {
                    let rect = field.union(label.filter(|l| view_holds(view, *l)).unwrap_or(field));
                    match boxes.iter_mut().find(|place| place.anchor == shown.anchor) {
                        Some(place) => place.rect = place.rect.union(rect),
                        None => boxes.push(PlaceBox { anchor: shown.anchor, rect }),
                    }
                }
                None if self.driver.field_after(&shown.caption).is_some() => faults.push(PointFault::FieldOffGeometry),
                None => faults.push(PointFault::FieldMissing),
            }
        }
        if let Some(at) = pointer
            && boxes.iter().any(|place| place.rect.is_positive() && place.rect.contains(at))
        {
            faults.push(PointFault::PointerCovered);
        }
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Every field shown is on screen after its caption.
    pub(super) fn every_field(&mut self) -> Result<Done, DriverError> {
        self.ordinary()?;
        self.open_every_section()?;
        let captions = self.shown_captions();
        let missing = captions.iter().filter(|shown| self.at_geometry_by_words(shown).is_none()).count();
        self.down()?;
        Ok(Done::of(unless((missing > 0).then_some(PointFault::FieldMissing))))
    }

    /// Every section of the box that holds a field shown opened, as a person opens it to see what it holds.
    fn open_every_section(&mut self) -> Result<(), DriverError> {
        let shown = self
            .driver
            .harness()
            .held(|tool| tool.shown_fields().iter().map(|field| field.key.clone()).collect::<Vec<_>>());
        for key in shown.unwrap_or_default() {
            self.driver.open_section_of(&key)?;
        }
        self.driver.settle()
    }

    /// The words of the captions of the fields shown, each with the tag it stands after where its row of the box
    /// holds several values (the X, Y and Z of a datum point, the 1 and 2 of the tilts of a section): such a field
    /// stands on a line of its own after its tag, and its own caption is not on screen.
    fn shown_captions(&self) -> Vec<ShownCaption> {
        let fields = self
            .driver
            .harness()
            .held(|tool| {
                // a field whose row a mode group leads stands under the word of its choice in force (the sign of a
                // round size); while that group is hidden, under its own caption, as the frame lays it
                let as_shown = |field: &&qymcad_tool::FieldSpec| {
                    let lead = tool
                        .spec
                        .layout
                        .lead_of(&field.key)
                        .and_then(|mode| tool.spec.mode(mode))
                        .filter(|group| group.shown.holds(tool.state));
                    // the words the frame shows the choice by: the tool's for this take, else its own
                    let word = lead.and_then(|group| tool.choice_word(group, tool.chosen(group)));
                    Captioned {
                        field: (*field).clone(),
                        caption: word.unwrap_or_else(|| tool.derived.field_words(field)),
                    }
                };
                tool.shown_fields().iter().map(as_shown).collect::<Vec<_>>()
            })
            .unwrap_or_default();
        fields
            .iter()
            .map(|Captioned { field, caption }| ShownCaption {
                anchor: field.anchor.clone(),
                caption: self.driver.harness().say(caption),
                tag: self.tag_of(&field.key).map(|tag| match tag {
                    qymcad_tool::Tag::Word(word) => self.driver.say_message(&word),
                    qymcad_tool::Tag::Number(number) => number.to_string(),
                }),
            })
            .collect()
    }

    /// The tag of field `key` in the layout of the box, where its row gives it one; the first field of a row with a
    /// caption of its own and no tag stands after the row's caption, which takes the place of the field's own
    /// ([`qymcad_tool::BoxRow::caption`]: the turn of a part's end of a joint under "Turn").
    fn tag_of(&self, key: &FieldKey) -> Option<qymcad_tool::Tag> {
        self.spec.layout.sections.iter().flat_map(|section| &section.rows).find_map(|row| {
            let fields = row.cells.iter().filter_map(|cell| match cell {
                qymcad_tool::BoxCell::Field(placed) => Some(placed),
                qymcad_tool::BoxCell::Option(_) | qymcad_tool::BoxCell::Lead(_) => None,
            });
            fields.enumerate().find(|(_, placed)| placed.key == *key).and_then(|(at, placed)| {
                let row_caption = (at == 0).then(|| row.caption.clone().map(qymcad_tool::Tag::Word)).flatten();
                placed.tag.clone().or(row_caption)
            })
        })
    }

    /// The field at the geometry standing after its caption, else after its tag, with the label it stands after.
    fn at_geometry_by_words(&mut self, shown: &ShownCaption) -> Option<Beside> {
        [Some(&shown.caption), shown.tag.as_ref()].into_iter().flatten().find_map(|words| {
            let field = self.driver.field_at_geometry(words).and_then(|node| node.bounds)?;
            let label = self.driver.caption(words).and_then(|node| node.bounds);
            Some(Beside { field, label })
        })
    }
}

/// Whether a rectangle of the window stands in the view.
fn view_holds(view: qymcad_view::ScreenRect, rect: egui::Rect) -> bool {
    view.contains(qymcad_ui::screen_of(rect.center()))
}

/// A field shown and the words of its caption: its own, or the choice in force of the group leading its row.
struct Captioned {
    field: qymcad_tool::FieldSpec,
    caption: qymcad_phrase::Phrase,
}

/// The words a field of the tool in hand is found by on screen: its caption, and the tag it stands after in a row of
/// several values.
struct ShownCaption {
    anchor: qymcad_tool::FieldAnchor,
    caption: String,
    tag: Option<String>,
}

/// The box of the fields standing at one place, as found on screen.
struct PlaceBox {
    anchor: qymcad_tool::FieldAnchor,
    rect: egui::Rect,
}

/// A field found on screen and the label it stands after.
struct Beside {
    field: egui::Rect,
    label: Option<egui::Rect>,
}
