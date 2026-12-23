//! WHAT A PERSON DOES, in the person's own steps, each made of the driver's gestures: a tool used (taken, its modes and
//! switches set, its clicks, its values typed into its fields, Enter), a new document from the File menu, a file saved
//! and opened through the system's chooser, a sketch finished, a part stepped into and left, a row of the tree
//! selected or reopened. Nothing here reaches the program but through a frame.

mod box_sections;
mod modes;
mod rows;
use std::path::Path;

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_home::{Answered, Chosen};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{
    Aim, BoxCell, Code, CommandId, FieldKey, ItemField, Keyboard, Lit, ModeIs, Opens, Runs, SwitchIs, ToolId,
};

pub use modes::{KeyChoice, ListChoice, Reached};
pub use rows::{CHECK_BOX, RowButton, RowEntry};

use crate::driver::{Driver, Entry};
use crate::error::DriverError;
use qymcad::harness::SeenNode;

/// The role the accessibility tree gives a field of text.
const TEXT_INPUT: &str = "TextInput";

/// A TOOL USED AS A PERSON USES IT: taken by its command, its modes and switches set on its bar, its clicks in the
/// order of its slots, its values typed into its fields, and ended.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolUse {
    /// The tool.
    pub tool: ToolId,
    /// The modes chosen on its bar.
    pub modes: Vec<ModeIs>,
    /// The switches set on its bar.
    pub switches: Vec<SwitchIs>,
    /// Its clicks.
    pub picks: Vec<Aim>,
    /// Its values.
    pub values: Vec<Typed>,
    /// How it ends.
    pub end: End,
}

/// Text typed into a field of the tool in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    /// The field.
    pub field: FieldKey,
    /// The text: a number, a formula, words.
    pub text: String,
}

impl Typed {
    /// A number typed into `field`.
    #[must_use]
    pub fn number(field: Code, value: f64) -> Typed {
        Typed { field: FieldKey::of(field), text: format!("{value}") }
    }
}

/// The spec of a field held by the tool in hand and the record it edits.
struct HeldField {
    spec: qymcad_tool::FieldSpec,
    editing: qymcad_tool::Editing,
}

/// How a tool used ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Enter applies it.
    Enter,
    /// Its clicks applied it (a drawing, an action): nothing is pressed after them, and it is put down.
    PutDown,
    /// It stays in hand.
    InHand,
}

/// The kind of a new document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewDoc {
    /// A part.
    Part,
    /// An assembly.
    Assembly,
}

impl ToolUse {
    /// The tool with these clicks and values, applied by Enter.
    #[must_use]
    pub fn of(tool: ToolId, picks: Vec<Aim>, values: Vec<Typed>) -> ToolUse {
        ToolUse { tool, modes: Vec::new(), switches: Vec::new(), picks, values, end: End::Enter }
    }

    /// A drawing tool laid by its clicks, then put down.
    #[must_use]
    pub fn drawn(tool: ToolId, picks: Vec<Aim>) -> ToolUse {
        ToolUse { tool, modes: Vec::new(), switches: Vec::new(), picks, values: Vec::new(), end: End::PutDown }
    }
}

/// The modes and the switches of a tool used that stand on screen only once its picks bring the popup up.
struct SetLater<'u> {
    /// The modes left for after the picks.
    modes: Vec<&'u ModeIs>,
    /// The switches left for after the picks.
    switches: Vec<&'u SwitchIs>,
}

impl Driver {
    /// The modes and the switches of `using` set where they stand on screen now; what is not on screen yet - a mode or
    /// a switch of the popup the picks bring up - is answered, to be set after the picks, as a person reaches it.
    fn set_what_is_shown<'u>(&mut self, using: &'u ToolUse) -> Result<SetLater<'u>, DriverError> {
        let mut later = SetLater { modes: Vec::new(), switches: Vec::new() };
        for mode in &using.modes {
            if self.set_mode_if_shown(mode)? == Reached::NotShown {
                later.modes.push(mode);
            }
        }
        for switch in &using.switches {
            if self.set_switch_if_shown(switch)? == Reached::NotShown {
                later.switches.push(switch);
            }
        }
        Ok(later)
    }

    /// USE A TOOL as `using` says.
    ///
    /// # Errors
    /// The first gesture that could not be made.
    pub fn use_tool(&mut self, using: &ToolUse) -> Result<(), DriverError> {
        // A tool no command takes comes into hand by its press of the view on its first click, which is its first pick.
        let picks = match (self.harness().grab_of(&using.tool), using.picks.split_first()) {
            (Some(by), Some((first, rest))) if !self.commands_take(&using.tool) => {
                self.grab(&using.tool, by, first, rest.first())?;
                rest
            }
            (Some(_) | None, _) => {
                self.take(&using.tool)?;
                using.picks.as_slice()
            }
        };
        let later = self.set_what_is_shown(using)?;
        for pick in picks {
            self.click_past_box(pick)?;
        }
        for mode in later.modes {
            self.set_mode(mode)?;
        }
        for switch in later.switches {
            self.set_switch(switch)?;
        }
        for typed in &using.values {
            self.type_field(&typed.field, &typed.text)?;
        }
        match using.end {
            End::Enter => {
                self.enter()?;
                self.put_down()
            }
            End::PutDown => self.put_down(),
            End::InHand => Ok(()),
        }
    }

    /// TYPE THE NUMBER `value` INTO A FIELD of the tool in hand as a person types it there: in the unit the field is
    /// shown in ([`qymcad_tool::shown_text`]), so the share 0.5 is typed `50`; then as [`Driver::type_field`].
    ///
    /// # Errors
    /// [`DriverError::NoField`] when the tool in hand shows no such field.
    pub fn type_number(&mut self, field: &FieldKey, value: f64) -> Result<(), DriverError> {
        let text = qymcad_tool::shown_text(self.field_spec(field).as_ref(), value);
        self.type_field(field, &text)
    }

    /// THE SPEC A FIELD OF THE TOOL IN HAND IS JUDGED BY, from the one place it is declared
    /// ([`qymcad_tool::usual::field_value_spec`]); `None` for a field the operation alone judges (the drive of a joint
    /// follows the kind of joint not chosen yet), or with no tool in hand.
    #[must_use]
    pub fn field_spec(&self, field: &FieldKey) -> Option<qymcad_value::ValueSpec> {
        let harness = self.harness();
        let held = harness.held(|tool| {
            let spec = tool.spec.field(field).cloned()?;
            Some(HeldField { spec, editing: tool.state.editing })
        });
        let HeldField { spec, editing } = held.flatten()?;
        harness.read(|read| qymcad_tool::usual::field_value_spec(&spec, None, &editing, &read.doc())).flatten()
    }

    /// TYPE `text` INTO A FIELD of the tool in hand: straight in when the field holds the keyboard, else into the field
    /// standing after its caption when a click there gives it the keyboard, else after Tab has brought the keyboard
    /// round to it. The click alone is not trusted: the counts of the directions of a pattern share the caption
    /// "Copies", and the click took the count of the second direction for the first.
    ///
    /// # Errors
    /// [`DriverError::NoField`] when the tool in hand shows no such field.
    pub fn type_field(&mut self, field: &FieldKey, text: &str) -> Result<(), DriverError> {
        let missing = || DriverError::NoField { field: field.clone() };
        let caption = self.caption_of(field).ok_or_else(missing)?;
        if self.keyboard_in(field) {
            return self.replace_text(text);
        }
        if self.found_field(field, &caption)?.is_some() {
            return self.replace_text(text);
        }
        let fields = self.harness().held(|tool| tool.shown_fields().len()).unwrap_or(0);
        for _ in 0..=fields {
            if self.keyboard_in(field) {
                return self.replace_text(text);
            }
            self.tab()?;
        }
        Err(missing())
    }

    /// THE FIELD `field` OF THE TOOL IN HAND as it stands with the keyboard in it, read after the click that gave it
    /// the keyboard: the field after its caption first, then every other field of the view, the fields of the panels
    /// last, each clicked until the keyboard stands in `field` - a box writes a caption of its own on a row ("Copies"
    /// for the count of the second direction), two directions share one ("Pitch"), a row led by a choice writes none,
    /// so the caption alone may name another field or none, and the click is not trusted.
    ///
    /// # Errors
    /// [`DriverError::NoField`] when the tool in hand shows no such field or no click reaches it.
    pub fn field_node(&mut self, field: &FieldKey) -> Result<SeenNode, DriverError> {
        let missing = || DriverError::NoField { field: field.clone() };
        let caption = self.caption_of(field).ok_or_else(missing)?;
        self.found_field(field, &caption)?.ok_or_else(missing)
    }

    /// The words the tool in hand writes for its field `field`; `None` when it shows no such field.
    fn caption_of(&self, field: &FieldKey) -> Option<Phrase> {
        self.harness()
            .held(|tool| {
                tool.shown_fields().iter().find(|spec| spec.key == *field).map(|spec| tool.derived.field_words(spec))
            })
            .flatten()
    }

    /// The field `field` found by clicks, its caption `caption`, read after the click; `None` when no click gives it
    /// the keyboard.
    fn found_field(&mut self, field: &FieldKey, caption: &Phrase) -> Result<Option<SeenNode>, DriverError> {
        self.open_section_of(field)?;
        let words = self.harness().say(caption);
        let mut candidates: Vec<egui::Rect> =
            self.fields_at_geometry(&words).into_iter().filter_map(|node| node.bounds).collect();
        let view = self.view().map(|view| view.clear).ok();
        let in_view = |rect: &egui::Rect| view.is_some_and(|view| view.contains(qymcad_ui::screen_of(rect.center())));
        let mut others: Vec<egui::Rect> = self.text_fields().filter(|rect| !candidates.contains(rect)).collect();
        others.sort_by_key(|rect| !in_view(rect));
        candidates.extend(others);
        for at in candidates {
            self.click(at.center())?;
            if self.keyboard_in(field) {
                let node = self
                    .harness()
                    .seen()
                    .nodes
                    .iter()
                    .filter(|node| node.role == TEXT_INPUT)
                    .find(|node| node.bounds.is_some_and(|bounds| bounds.contains(at.center())))
                    .cloned();
                return Ok(node);
            }
        }
        Ok(None)
    }

    /// GIVE THE VALUE OF A FIELD A NAME: `name` typed into the name standing beside the field of the tool in hand.
    ///
    /// # Errors
    /// [`DriverError::NoField`] when the tool in hand shows no such field or no name beside it.
    pub fn name_field(&mut self, field: &FieldKey, name: &str) -> Result<(), DriverError> {
        let missing = || DriverError::NoField { field: field.clone() };
        let value = self.field_node(field)?.bounds.ok_or_else(missing)?;
        let row = self.name_beside(value).ok_or_else(missing)?;
        self.click(row.center())?;
        self.replace_text(name)
    }

    /// GIVE A NUMBER OF A CARD A NAME: the text of `entry` typed into the name standing under the field of a panel
    /// after its caption, as a person names a coordinate of a datum point in its card.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no field of a panel stands after the caption, or no name under it.
    pub fn name_in_panels(&mut self, entry: &Entry<'_>) -> Result<(), DriverError> {
        let missing = || DriverError::NoSuchWords { words: entry.caption.to_owned() };
        let value = self.field_in_panels(entry.caption).and_then(|node| node.bounds).ok_or_else(missing)?;
        let row = self.name_under(value).ok_or_else(missing)?;
        self.click(row.center())?;
        self.replace_text(entry.text)
    }

    /// The field of the name beside the field of a value at `value`: the nearest field on its line to its right. The
    /// name of a value stands in the last column of the value's row, as the box lays every row: the caption, the value
    /// with its unit, the name. A row of several values (X, Y, Z) lays each value on a line of its own with its name
    /// beside it.
    fn name_beside(&self, value: egui::Rect) -> Option<egui::Rect> {
        self.text_fields()
            .filter(|rect| rect.center().y >= value.top() && rect.center().y <= value.bottom())
            .filter(|rect| rect.left() >= value.right())
            .min_by(|a, b| a.left().total_cmp(&b.left()))
    }

    /// The field of the name under the field of a number of a card at `value`: the nearest field below it whose span
    /// across meets the value's, as a card lays the name on a line of its own under the number.
    fn name_under(&self, value: egui::Rect) -> Option<egui::Rect> {
        self.text_fields()
            .filter(|rect| rect.top() >= value.bottom() && rect.left() <= value.right() && rect.right() >= value.left())
            .min_by(|a, b| a.top().total_cmp(&b.top()))
    }

    /// The places of every field of text shown.
    fn text_fields(&self) -> impl Iterator<Item = egui::Rect> + '_ {
        self.harness().seen().nodes.iter().filter(|node| node.role == TEXT_INPUT).filter_map(|node| node.bounds)
    }

    /// TYPE `text` INTO THE ROW OF ONE VALUE of a field of one number for each value of a slot: the row captioned by
    /// the field's caption and the value's place in the slot; for a field given per set, `at.item` is the number of the
    /// set and the row is the set's.
    ///
    /// # Errors
    /// [`DriverError::NoField`] when the tool in hand shows no such row.
    pub fn type_item(&mut self, at: &ItemField, text: &str) -> Result<(), DriverError> {
        let missing = || DriverError::NoField { field: at.field.clone() };
        let caption = self
            .harness()
            .held(|tool| {
                tool.spec.fields.iter().find(|spec| spec.key == at.field).map(|spec| tool.derived.field_words(spec))
            })
            .flatten()
            .ok_or_else(missing)?;
        let words = self.harness().say(&caption);
        // a field given per set is typed at the row of the set: the field's caption, the set's place among the sets
        // standing and how many values it holds
        let by_set = self
            .harness()
            .held(|tool| match tool.spec.field(&at.field).map(|spec| &spec.value) {
                Some(qymcad_tool::FieldValue::PerItem(per)) if per.grouping == qymcad_tool::Grouping::BySet => {
                    let values = tool.state.values(&per.slot);
                    let sets = tool.state.sets.get(&per.slot).cloned().unwrap_or_default();
                    let place = sets.standing(values).iter().position(|set| *set == at.item)?;
                    Some(SetRow { place: qymcad_value::count32(place), held: sets.held_by(values, at.item) })
                }
                Some(_) | None => None,
            })
            .flatten();
        let numbered = match by_set {
            Some(row) => Phrase::new(key!("name-set-numbered"))
                .with("name", Arg::Text(words))
                .with("n", Arg::place(row.place))
                .with("count", Arg::count(row.held)),
            None => Phrase::new(key!("name-numbered")).with("name", Arg::Text(words)).with("n", Arg::place(at.item)),
        };
        let row = self.harness().say(&numbered);
        let place = self.field_at_geometry(&row).and_then(|node| node.bounds).ok_or_else(missing)?;
        self.click(place.center())?;
        self.replace_text(text)
    }

    /// Whether `field` of the tool in hand holds the keyboard.
    fn keyboard_in(&self, field: &FieldKey) -> bool {
        self.harness().held(|tool| *tool.keyboard == Keyboard::InField(field.clone())).unwrap_or(false)
    }

    /// SET A SWITCH on the bar or in the box of the tool in hand: pressed when it stands the other way, the folded
    /// section of the box holding it opened first.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the switch is neither on the bar nor in a box standing.
    pub fn set_switch(&mut self, switch: &SwitchIs) -> Result<(), DriverError> {
        let found =
            self.harness().held(|tool| {
                let spec = tool.spec.switches.iter().find(|spec| spec.key == switch.key)?;
                let now = tool.lit(&spec.key);
                // a switch the box lays out is pressed where it stands: the title of the section it opens, the "ref."
                // of the value it makes a reference, else its own words
                let layout = &tool.spec.layout;
                let titled = layout.sections.iter().find_map(|section| match &section.opens {
                    Opens::BySwitch(key) if *key == switch.key => {
                        section.title.as_ref().map(|title| title.phrase(&tool.derived.names))
                    }
                    Opens::BySwitch(_) | Opens::Open | Opens::Folded => None,
                });
                let reference =
                    layout.sections.iter().flat_map(|s| &s.rows).flat_map(|r| &r.cells).any(
                        |cell| matches!(cell, BoxCell::Field(field) if field.reference.as_ref() == Some(&switch.key)),
                    );
                let word = match (titled, reference) {
                    (Some(title), _) => title,
                    (None, true) => Phrase::new(key!("sk-ref-short")),
                    (None, false) => tool.derived.switch_words(spec).word,
                };
                Some(SwitchNow { word, now })
            });
        let found = found.flatten().ok_or_else(|| DriverError::NoSuchWords { words: format!("{switch:?}") })?;
        if found.now == switch.is {
            return Ok(());
        }
        self.open_section_holding(
            |cell| matches!(cell, BoxCell::Option(qymcad_tool::BoxOption::Switch(key)) if *key == switch.key),
        )?;
        let words = self.harness().say(&found.word);
        self.press_words(&words)
    }

    /// SELECT with nothing in hand: the first click alone, every next one with Shift held, as a person adds to a
    /// selection.
    ///
    /// # Errors
    /// The first click that could not be made.
    pub fn select(&mut self, aims: &[Aim]) -> Result<(), DriverError> {
        self.put_down()?;
        for (place, aim) in aims.iter().enumerate() {
            let at = self.aim(aim)?;
            if place == 0 {
                self.click(at)?;
            } else {
                self.click_holding(at, egui::Modifiers::SHIFT)?;
            }
        }
        Ok(())
    }

    /// LET THE SELECTION GO: a click on empty space of the view with nothing in hand, at the top left corner of the
    /// view, where no fixture stands.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended; what the click answers.
    pub fn clear_selection(&mut self) -> Result<(), DriverError> {
        self.put_down()?;
        // the corner of the part no panel covers: the corner of the whole view lies under the bar of tools
        let viewport = self.view()?.clear;
        let corner = egui::pos2(viewport_inset(viewport.min.x), viewport_inset(viewport.min.y));
        self.click(corner)
    }

    /// A NEW DOCUMENT from the File menu; work left unsaved is let go.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the menu does not show the item.
    pub fn new_document(&mut self, kind: NewDoc) -> Result<(), DriverError> {
        self.put_down()?;
        let item = match kind {
            NewDoc::Part => key!("start-new-part"),
            NewDoc::Assembly => key!("start-new-assembly"),
        };
        self.menu(&[key!("menu-file"), item])?;
        self.let_unsaved_go()
    }

    /// The question about unsaved work answered "do not save", when it is asked.
    fn let_unsaved_go(&mut self) -> Result<(), DriverError> {
        let dont = self.say(key!("nav-dont-save"));
        if self.widget(&dont).is_some() { self.press_words(&dont) } else { Ok(()) }
    }

    /// SAVE THE DOCUMENT AS `path`: File, Save as, the chooser answered with the path.
    ///
    /// # Errors
    /// [`DriverError::NothingAsked`] when no chooser came up.
    pub fn save_as(&mut self, path: &Path) -> Result<(), DriverError> {
        self.put_down()?;
        self.menu(&[key!("menu-file"), key!("file-save-as")])?;
        self.answer_file(path)
    }

    /// OPEN THE DOCUMENT AT `path`: File, Open, work left unsaved let go when the program asks about it (before the
    /// chooser, as released), the chooser answered. A tool in hand is left as it is, as a person leaves it: the program
    /// puts it down with the document it was taken in.
    ///
    /// # Errors
    /// [`DriverError::NothingAsked`] when no chooser came up.
    pub fn open(&mut self, path: &Path) -> Result<(), DriverError> {
        self.menu(&[key!("menu-file"), key!("file-open")])?;
        self.let_unsaved_go()?;
        self.answer_file(path)
    }

    /// IMPORT THE FILE AT `path` into the document: File, Import, the chooser answered.
    ///
    /// # Errors
    /// [`DriverError::NothingAsked`] when no chooser came up.
    pub fn import(&mut self, path: &Path) -> Result<(), DriverError> {
        self.put_down()?;
        self.menu(&[key!("menu-file"), key!("file-import")])?;
        self.answer_file(path)
    }

    /// ANSWER THE CHOOSER the program put up with `path`, then let the program come to rest.
    ///
    /// # Errors
    /// [`DriverError::NothingAsked`] when no chooser is waiting.
    pub fn answer_file(&mut self, path: &Path) -> Result<(), DriverError> {
        self.settle()?;
        match self.harness().os().answer(Chosen::Path(path.to_path_buf())) {
            Answered::Sent => self.settle(),
            Answered::NobodyAsked => Err(DriverError::NothingAsked),
        }
    }

    /// FINISH WHAT IS OPEN, one level up: the Finish of the bar of the path - the sketch open, the part or assembly
    /// stepped into - the tool in hand put down first.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when nothing is open.
    pub fn finish_open(&mut self) -> Result<(), DriverError> {
        self.put_down()?;
        self.press(key!("wb-finish"))
    }

    /// THE STEPS THE HISTORY CAN UNDO now.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn undo_steps(&self) -> Result<usize, DriverError> {
        self.harness().read(|read| read.names().undo.len()).ok_or(DriverError::NotRunning)
    }

    /// THE STEPS THE HISTORY CAN REDO now.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn redo_steps(&self) -> Result<usize, DriverError> {
        self.harness().read(|read| read.names().redo.len()).ok_or(DriverError::NotRunning)
    }

    /// The words of the row of a record in the tree: its name as the tree shows it (a node by what it does,
    /// "Fillet R2 (1 edges)").
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended.
    pub fn row_words(&self, item: AnyId) -> Result<String, DriverError> {
        self.harness().row_name(item).ok_or(DriverError::NotRunning)
    }

    /// The last node of the timeline, of `kind` when one is named.
    ///
    /// # Errors
    /// [`DriverError::NoSuchNode`] when there is none.
    pub fn last_node(&self, kind: Option<FeatureCode>) -> Result<AnyId, DriverError> {
        let found = self
            .harness()
            .read(|read| {
                read.doc()
                    .timeline()
                    .in_order()
                    .filter(|node| kind.is_none_or(|kind| node.kind.code() == kind))
                    .last()
                    .map(|node| AnyId::Node(node.id))
            })
            .flatten();
        found.ok_or(DriverError::NoSuchNode { kind: kind.unwrap_or(FeatureCode::Sketch) })
    }

    /// The first node of `kind` made in the document.
    ///
    /// # Errors
    /// [`DriverError::NoSuchNode`] when there is none.
    pub fn first_node(&self, kind: FeatureCode) -> Result<AnyId, DriverError> {
        let of_kind = |read: qymcad_session::SessionView<'_>| {
            let mut nodes = read.doc().timeline().in_order();
            nodes.find(|node| node.kind.code() == kind).map(|node| AnyId::Node(node.id))
        };
        self.harness().read(of_kind).flatten().ok_or(DriverError::NoSuchNode { kind })
    }

    /// The last component made.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program has ended or holds no component but its root.
    pub fn last_component(&self) -> Result<AnyId, DriverError> {
        self.harness()
            .read(|read| {
                let doc = read.doc();
                let root = doc.root();
                doc.components().store().ids().filter(|id| *id != root).max().map(AnyId::Component)
            })
            .flatten()
            .ok_or(DriverError::NotRunning)
    }

    /// SELECT THE ROW of a record in the tree.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the row is not on screen.
    pub fn select_row(&mut self, item: AnyId) -> Result<(), DriverError> {
        self.put_down()?;
        let at = self.tree_row_of(item)?.center();
        self.click(at)
    }

    /// DOUBLE-CLICK THE ROW of a record in the tree: a part stepped into, a sketch opened, a node reopened. The row of
    /// a node stands in the tree of the part it builds: a node of another part than the one worked in (the mirrored
    /// copy of a part, made from the assembly) is reached as a person reaches it, the part stepped into by a double
    /// click on its row first, as the released tree listed a node under the part it built.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the row is not on screen.
    pub fn open_row(&mut self, item: AnyId) -> Result<(), DriverError> {
        self.put_down()?;
        let elsewhere = self
            .harness()
            .read(|read| {
                let AnyId::Node(node) = item else { return None };
                let part = read.doc().node(node)?.part;
                let worked_in = qymcad_ops::component_worked_in(read.doc(), read.context());
                (part != worked_in).then_some(part)
            })
            .flatten();
        if let Some(part) = elsewhere {
            let at = self.tree_row_of(AnyId::Component(part))?.center();
            self.double_click(at)?;
            self.settle()?;
        }
        let at = self.tree_row_of(item)?.center();
        self.double_click(at)
    }

    /// CLICK THE ITEM OF A CONNECTOR in the list of the panel of joints, which names it first and its part after
    /// (`jp-conn-row`): a click on it reopens the connector in its tool. Of the widgets naming it, the one furthest
    /// right: the tree stands left of every panel.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no item of the list names it.
    pub fn pick_list_row(&mut self, item: AnyId) -> Result<(), DriverError> {
        self.put_down()?;
        let words = self.row_words(item)?;
        let at = self
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| crate::driver::words_of(node).is_some_and(|said| said.starts_with(&words)))
            .filter_map(|node| node.bounds)
            .max_by(|a, b| a.left().total_cmp(&b.left()))
            .map(|rect| rect.center())
            .ok_or(DriverError::NoSuchWords { words })?;
        self.click(at)
    }

    /// DOUBLE-CLICK THE ROW OF A JOINT, A MATE OR A RELATION in the list of the panel of joints, which says its name
    /// (`jp-mate-row`), its kind and parts weak after it: the released double click on a joint's row opened it for
    /// editing. The last button drawn with exactly the name is the list's: the tree lists no joints, mates or
    /// relations, and the card of the joint picked heads itself with its name in a label.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no row of the list names it.
    pub fn open_list_row(&mut self, item: AnyId) -> Result<(), DriverError> {
        self.put_down()?;
        let words = self.row_words(item)?;
        let at = self
            .harness()
            .seen()
            .nodes
            .iter()
            // the row itself, a button: the card of the joint picked heads itself with the same name in a label
            .filter(|node| node.role == crate::driver::BUTTON)
            .filter(|node| crate::driver::words_of(node).is_some_and(|said| said == words))
            .filter_map(|node| node.bounds)
            .next_back()
            .map(|rect| rect.center())
            .ok_or(DriverError::NoSuchWords { words })?;
        self.double_click(at)
    }

    /// THE ROW OF THE TREE of the record `item`: of the widgets showing its name, the ones standing furthest left, as
    /// the tree stands left of the view and of every panel that names the same record (the grounding list of the
    /// Assembly names every part); of those, a row showing the icon of its kind first. Parts of one name (the plates a
    /// file brings twice) stand in the tree in the order they were made: the part is the row at its own place among
    /// them, counted from the top.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no widget shows the record's name; [`DriverError::NotRunning`] when the
    /// program has ended.
    pub fn tree_row_of(&self, item: AnyId) -> Result<egui::Rect, DriverError> {
        let words = self.row_words(item)?;
        let rank = self.named_alike_before(item, &words);
        self.tree_row_ranked(&words, rank)
    }

    /// THE ROW OF THE TREE SHOWING `words` - a body's row, a heading, a row of a given name - by the rule of
    /// [`Driver::tree_row_of`], the first from the top.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no widget shows the words.
    pub fn tree_row_showing(&self, words: &str) -> Result<egui::Rect, DriverError> {
        self.tree_row_ranked(words, 0)
    }

    /// The row showing `words` the `rank`-th from the top in the column furthest left, a row with the icon of its
    /// kind first.
    fn tree_row_ranked(&self, words: &str, rank: usize) -> Result<egui::Rect, DriverError> {
        let rows = |taken: RowWidgets| {
            let found: Vec<egui::Rect> = self
                .widgets(words)
                .into_iter()
                .filter(|node| match taken {
                    RowWidgets::Any => true,
                    RowWidgets::IconFirst => {
                        node.role != crate::driver::LABEL
                            && node.label.as_deref().is_some_and(|label| label.starts_with(crate::driver::is_icon))
                    }
                })
                .filter_map(|node| node.bounds)
                .collect();
            let left = found.iter().map(egui::Rect::left).min_by(f32::total_cmp)?;
            let mut column: Vec<egui::Rect> =
                found.into_iter().filter(|rect| (rect.left() - left).abs() < SAME_COLUMN).collect();
            column.sort_by(|a, b| a.top().total_cmp(&b.top()));
            column.get(rank).or(column.first()).copied()
        };
        // A row of the tree writes its words after the icon of its kind; a label with the same words is not a row.
        rows(RowWidgets::IconFirst)
            .or_else(|| rows(RowWidgets::Any))
            .ok_or(DriverError::NoSuchWords { words: words.to_owned() })
    }

    /// How many parts made before `item` show the same words in the tree; 0 for any other record.
    fn named_alike_before(&self, item: AnyId, words: &str) -> usize {
        let AnyId::Component(id) = item else { return 0 };
        let before: Vec<AnyId> = self
            .harness()
            .read(|read| {
                read.doc().components().store().ids().filter(|other| *other < id).map(AnyId::Component).collect()
            })
            .unwrap_or_default();
        before.into_iter().filter(|other| self.row_words(*other).is_ok_and(|named| named == words)).count()
    }

    /// THE TOOL OF A WORKBENCH by its code, as the registry's commands take it, or as its contract names it for a
    /// tool no command takes (the gizmo of a body, taken by a click on it).
    ///
    /// # Errors
    /// [`DriverError::NoSuchToolCode`] when no command takes it and no contract names it.
    pub fn tool(&self, bench: &'static str, tool: Code) -> Result<ToolId, DriverError> {
        let of = |id: &ToolId| id.bench.to_string() == bench && id.tool == tool;
        self.harness()
            .commands()
            .into_iter()
            .find_map(|row| match row.runs {
                Runs::Tool(run) if of(&run.tool) => Some(run.tool),
                Runs::Tool(_) | Runs::Action(_) | Runs::Press(_) => None,
            })
            .or_else(|| self.harness().contracts().into_iter().map(|contract| contract.tool).find(|id| of(id)))
            .ok_or(DriverError::NoSuchToolCode { bench, tool })
    }

    /// RUN A COMMAND OF A WORKBENCH by its code (an action: a new part of an assembly).
    ///
    /// # Errors
    /// [`DriverError::NoSuchToolCode`] when the registry holds no such command; what [`Driver::run_command`] answers.
    pub fn run_named(&mut self, bench: &'static str, command: Code) -> Result<(), DriverError> {
        let found: Option<CommandId> = self
            .harness()
            .commands()
            .into_iter()
            .map(|row| row.command)
            .find(|id| id.bench.to_string() == bench && id.command == command);
        let found = found.ok_or(DriverError::NoSuchToolCode { bench, tool: command })?;
        self.run_command(&found)
    }
}

/// A switch of the tool in hand as it stands.
struct SwitchNow {
    /// The words it is pressed by.
    word: Phrase,
    now: Lit,
}

/// A coordinate of the view's corner moved inward by [`CORNER_INSET`], as the toolkit lays out.
fn viewport_inset(edge: f64) -> f32 {
    qymcad_math::single(edge + CORNER_INSET)
}

/// How far inside the view's top left corner a click that lets the selection go lands, points: clear of the edge,
/// short of the cube drawn in the opposite corner and of every fixture about the middle.
const CORNER_INSET: f64 = 30.0;

/// How far apart the left edges of two widgets may stand and still be rows of one column of the tree, in points.
const SAME_COLUMN: f32 = 1.0;

/// Which widgets showing some words count as a row of the tree.
#[derive(Clone, Copy)]
enum RowWidgets {
    /// Those that write the icon of their kind before the words, as a row of the tree does.
    IconFirst,
    /// Any of them.
    Any,
}

/// The row of a set in the box of the tool in hand: its place among the sets standing and how many values it holds.
struct SetRow {
    place: u32,
    held: usize,
}
