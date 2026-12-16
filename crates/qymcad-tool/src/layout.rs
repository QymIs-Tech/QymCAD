//! THE LAYOUT OF THE BOX OF A TOOL, as its spec declares it: sections - a title, open or folded as the box opens, or
//! opened by a switch of the tool (the second direction of a pattern) - and rows, each a caption and what stands after
//! it on one line: one field, or several each under a short tag (X, Y, Z), the modes, switches and buttons of the tool
//! that belong to that row; and a foot of options under a line over the ends. A field no row names stands in a row of
//! its own at the top, under its own caption: a tool with no layout lays every field so, a row each.
//!
//! The one job owned here: where the box of a tool stands ([`BoxPlace`]), where each field and each option of a tool
//! stands in it, and which fields a person can reach with Tab - a folded section keeps its fields out of the round. An
//! option the layout places stands in the box and not on the bar.
//!
//! Reported behaviour: the box of a joint laid its nine fields one under another, then its switches and buttons wrapped
//! in a heap after them; what belonged to part A, to part B and to the limits could not be told apart.

use qymcad_phrase::{Arg, DisplayName, MessageKey, Phrase, key};

use crate::{
    Derived, FieldKey, FieldSpec, Fold, HandleKey, ModeKey, PressKey, SlotKey, SwitchKey, ToolSpec, ToolState,
};

/// The layout of the box of a tool: its sections, and the options at its foot over the ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoxLayout {
    /// The sections, in the order of the box, after the fields no row names.
    pub sections: Vec<BoxSection>,
    /// The options under a line at the foot of the box, over its ends, wrapped at the width of the rows.
    pub foot: Vec<BoxOption>,
}

/// Where the box of fields stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxPlace {
    /// By the geometry a slot holds.
    BySlot(SlotKey),
    /// By a handle; while the handle is not laid, by the picks, and with none in the corner of the view.
    ByHandle(HandleKey),
    /// By the picks, wherever they are.
    ByPicks,
    /// In a corner of the view.
    ViewCorner,
    /// On the sheet of the open sketch, by the pointer.
    OnSheet,
}

/// One section of a box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxSection {
    /// Its title, a button that folds it; none for the rows at the top of a box, which never fold.
    pub title: Option<SectionTitle>,
    /// Whether it stands open as the box opens.
    pub opens: Opens,
    /// Its rows.
    pub rows: Vec<BoxRow>,
}

/// One direction of a pattern in its box ([`pattern_directions`]): whether its section stands open or opens by its
/// switch, and its rows - what the direction holds (its axis, its copies, its steps) is its workbench's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternDirection {
    /// Whether it stands open as the box opens.
    pub opens: Opens,
    /// Its rows.
    pub rows: Vec<BoxRow>,
}

/// THE DIRECTIONS OF A PATTERN IN ITS BOX, the one layout of every workbench, as the released program laid them: a
/// section each under its title "Direction N", numbered from 1 in their order, standing open or folded and off until
/// its title is pressed, which switches it on. Nothing of them stands on the bar.
#[must_use]
pub fn pattern_directions(directions: Vec<PatternDirection>) -> BoxLayout {
    let sections = directions
        .into_iter()
        .zip(1..)
        .map(|(PatternDirection { opens, rows }, number)| BoxSection {
            title: Some(SectionTitle {
                word: MessageKey::Builtin(key!("box-direction-n")),
                number: Some(number),
                part: None,
            }),
            opens,
            rows,
        })
        .collect();
    BoxLayout { sections, foot: Vec::new() }
}

/// The title of a section: catalogue words, with the number of a direction of a pattern ("Direction 2") where it
/// counts one, or the tag and the name of the part a section of a joint speaks of ("Part A: Bracket").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionTitle {
    /// The words.
    pub word: MessageKey,
    /// The number the words count with (`$n`), when they do.
    pub number: Option<u32>,
    /// The part the section speaks of, when it speaks of one.
    pub part: Option<TitlePart>,
}

/// The part a section title names: its tag (`$tag`: A, B) and the slot whose pick stands on it; the name (`$name`) is
/// the one the tool gives that pick ([`crate::Derived::names`]), empty while the slot holds nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitlePart {
    /// The tag, catalogue words.
    pub tag: MessageKey,
    /// The slot whose pick stands on the part.
    pub slot: SlotKey,
}

/// The name a tool gives what a slot of it holds: the part an anchor of a joint stands on.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotName {
    /// The slot.
    pub slot: SlotKey,
    /// The name, as the tree shows it.
    pub name: DisplayName,
}

impl SectionTitle {
    /// The title as a phrase, the name of a part read from the names the tool gave its slots.
    #[must_use]
    pub fn phrase(&self, names: &[SlotName]) -> Phrase {
        let mut words = Phrase::of_key(self.word.clone());
        if let Some(n) = self.number {
            words = words.with("n", Arg::count(n));
        }
        if let Some(part) = &self.part {
            let name = names.iter().find(|named| named.slot == part.slot).map(|named| named.name.clone());
            let tag = Phrase::of_key(part.tag.clone());
            let name = name.map_or_else(|| Arg::Text(String::new()), Arg::from);
            words = words.with("tag", Arg::Phrase(Box::new(tag))).with("name", name);
        }
        words
    }
}

/// Whether a section stands open as the box opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opens {
    /// Open.
    Open,
    /// Folded until its title is pressed: what is seldom touched (the roundings of a thread, the limits of a joint).
    Folded,
    /// Open exactly while this switch of the tool is on, and its title switches it: a direction of a pattern after the
    /// first, folded and off until its title is pressed.
    BySwitch(SwitchKey),
}

/// One row of a section: its caption and what stands after it on one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxRow {
    /// The caption; none for the caption of the first field of the row.
    pub caption: Option<MessageKey>,
    /// What stands after the caption, in order; the unit of the last field stands after it.
    pub cells: Vec<BoxCell>,
}

/// What stands in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxCell {
    /// A field of the tool.
    Field(BoxField),
    /// An option of the tool.
    Option(BoxOption),
    /// A mode group of the tool standing in the place of the row's caption, as one button that names the choice in
    /// force and takes the next one when pressed: the sign of a round size, "\u{d8}" for a diameter or "R" for a
    /// radius, which the released box of a circle and an arc wore before its number.
    Lead(ModeKey),
}

/// A field of the tool in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxField {
    /// Which field.
    pub key: FieldKey,
    /// The short tag before it, where the row holds several.
    pub tag: Option<Tag>,
    /// The switch that makes the value a reference, drawn "ref." beside the name of the value: while it is on the
    /// field shows its value in brackets, weak, and nothing is typed into it.
    pub reference: Option<SwitchKey>,
}

impl BoxField {
    /// Whether the value stands as a reference now: its "ref." switch on, as the switch stands
    /// ([`crate::switch_lit`]). Nothing is typed into it, and the keyboard is not given to it.
    #[must_use]
    pub fn stands_as_reference(&self, standing: crate::Standing<'_>) -> bool {
        self.reference.as_ref().is_some_and(|switch| crate::switch_lit(standing, switch) == crate::Lit::On)
    }
}

/// A short tag before a field of a row of several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tag {
    /// Catalogue words (X, Y, Z).
    Word(MessageKey),
    /// A number (the first and the second tilt).
    Number(u32),
}

/// An option of the tool placed in its box rather than on its bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoxOption {
    /// A mode group.
    Mode(ModeKey),
    /// A switch.
    Switch(SwitchKey),
    /// A one-shot button.
    Press(PressKey),
    /// The readout of a slot, in weak words, while the tool names what the slot holds: how much the tool holds, said in
    /// the box where the values are typed (the released corner box: "Corners in the set: 2" at its foot). A slot the
    /// tool gives no words of shows nothing there, not the count of its values.
    Readout(SlotKey),
}

/// A section folded or opened by its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldIs {
    /// The place of the section in the layout, first at zero.
    pub section: u32,
    /// How it stands now.
    pub fold: Fold,
}

impl BoxLayout {
    /// Whether the layout places option `option` in the box - in a row, at the foot, as the "ref." of a value or as
    /// the title of a section opened by a switch: such a mode, switch or press is not drawn on the bar (a slot's
    /// readout is read on the bar by the bar's own rule).
    #[must_use]
    pub fn places(&self, option: &BoxOption) -> bool {
        let titled = |section: &BoxSection| matches!((&section.opens, option), (Opens::BySwitch(key), BoxOption::Switch(switch)) if key == switch);
        self.foot.contains(option)
            || self.sections.iter().any(titled)
            || self.sections.iter().flat_map(|s| &s.rows).flat_map(|r| &r.cells).any(|cell| match cell {
                BoxCell::Option(placed) => placed == option,
                BoxCell::Lead(mode) => matches!(option, BoxOption::Mode(placed) if placed == mode),
                BoxCell::Field(field) => field
                    .reference
                    .as_ref()
                    .is_some_and(|key| matches!(option, BoxOption::Switch(switch) if switch == key)),
            })
    }

    /// Whether a row of the layout names field `key`.
    #[must_use]
    pub fn names(&self, key: &FieldKey) -> bool {
        self.fields().any(|field| field.key == *key)
    }

    /// The place of the field `key` in the layout: its section and its own entry.
    #[must_use]
    pub fn field(&self, key: &FieldKey) -> Option<&BoxField> {
        self.fields().find(|field| field.key == *key)
    }

    /// The mode group standing in the place of the caption of the row of field `key`, when one leads it: the field
    /// stands under the word of its choice in force.
    #[must_use]
    pub fn lead_of(&self, key: &FieldKey) -> Option<&ModeKey> {
        let row = self
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|row| row.cells.iter().any(|cell| matches!(cell, BoxCell::Field(field) if field.key == *key)))?;
        row.cells.iter().find_map(|cell| match cell {
            BoxCell::Lead(mode) => Some(mode),
            BoxCell::Field(_) | BoxCell::Option(_) => None,
        })
    }

    /// Whether mode group `group` leads a row of the layout: its one button stands in the place of the row's caption.
    #[must_use]
    pub fn leads(&self, group: &ModeKey) -> bool {
        self.sections.iter().flat_map(|s| &s.rows).flat_map(|r| &r.cells).any(|cell| match cell {
            BoxCell::Lead(mode) => mode == group,
            BoxCell::Field(_) | BoxCell::Option(_) => false,
        })
    }

    /// Every field the rows name.
    fn fields(&self) -> impl Iterator<Item = &BoxField> {
        self.sections.iter().flat_map(|s| &s.rows).flat_map(|r| &r.cells).filter_map(|cell| match cell {
            BoxCell::Field(field) => Some(field),
            BoxCell::Option(_) | BoxCell::Lead(_) => None,
        })
    }
}

impl BoxSection {
    /// The rows at the top of a box: no title, never folded.
    #[must_use]
    pub fn plain(rows: Vec<BoxRow>) -> BoxSection {
        BoxSection { title: None, opens: Opens::Open, rows }
    }

    /// A section under the title of catalogue words `word`, opened as `opens` says.
    #[must_use]
    pub fn titled(word: MessageKey, opens: Opens, rows: Vec<BoxRow>) -> BoxSection {
        BoxSection { title: Some(SectionTitle { word, number: None, part: None }), opens, rows }
    }
}

impl BoxRow {
    /// A row of no caption and nothing in it yet.
    #[must_use]
    pub fn bare() -> BoxRow {
        BoxRow { caption: None, cells: Vec::new() }
    }

    /// The row of field `key` under the field's own caption.
    #[must_use]
    pub fn of(key: &FieldKey) -> BoxRow {
        BoxRow { caption: None, cells: vec![BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: None })] }
    }

    /// A row under caption `caption` with nothing after it yet.
    #[must_use]
    pub fn captioned(caption: MessageKey) -> BoxRow {
        BoxRow { caption: Some(caption), cells: Vec::new() }
    }

    /// The same row with field `key` after what it holds, `tag` before it.
    #[must_use]
    pub fn tagged(mut self, tag: Tag, key: &FieldKey) -> BoxRow {
        self.cells.push(BoxCell::Field(BoxField { key: key.clone(), tag: Some(tag), reference: None }));
        self
    }

    /// The same row led by mode group `mode`: its choice in force stands in the place of the caption, pressed to take
    /// the next.
    #[must_use]
    pub fn led(mut self, mode: &ModeKey) -> BoxRow {
        self.cells.insert(0, BoxCell::Lead(mode.clone()));
        self
    }

    /// The same row with field `key` after what it holds, under the field's own caption.
    #[must_use]
    pub fn field(mut self, key: &FieldKey) -> BoxRow {
        self.cells.push(BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: None }));
        self
    }

    /// The same row with option `option` after what it holds.
    #[must_use]
    pub fn option(mut self, option: BoxOption) -> BoxRow {
        self.cells.push(BoxCell::Option(option));
        self
    }
}

/// Whether section `at` of the layout of `spec` stands open over `state`: a section opened by a switch while the switch
/// is on; else as a person left it, or as its spec opens it. A section with no title never folds.
#[must_use]
pub fn section_open(spec: &ToolSpec, state: &ToolState, at: u32) -> bool {
    let Some(section) = usize::try_from(at).ok().and_then(|at| spec.layout.sections.get(at)) else {
        return false;
    };
    if section.title.is_none() {
        return true;
    }
    match &section.opens {
        Opens::BySwitch(switch) => state.lit(switch) == crate::Lit::On,
        Opens::Open | Opens::Folded => {
            let folded = if section.opens == Opens::Folded { Fold::Folded } else { Fold::Open };
            state.folds.get(&at).copied().unwrap_or(folded) == Fold::Open
        }
    }
}

/// WHETHER A FIELD WAITS FOR ITS SLOT and is not drawn yet: a field at a slot waits for the slot - the sizes of a hole
/// are typed at the face once a face is clicked, as the hint says, not in a box standing over the view before anything
/// was pointed at. A record reopened waits for nothing: its values are there to be set, whether or not its slots hold
/// picks (a dimension reopened by a double click on its caption holds none).
#[must_use]
pub fn waits_for_its_slot(field: &FieldSpec, state: &ToolState) -> bool {
    match &field.anchor {
        crate::FieldAnchor::AtSlot(slot) => {
            state.editing.kind() == crate::EditingKind::New && state.values(slot).is_empty()
        }
        crate::FieldAnchor::InBox | crate::FieldAnchor::AtHandle(_) => false,
    }
}

/// THE FIELDS OF THE BOX IN THE ORDER A PERSON MEETS THEM: the shown fields no row names first, in the order of the
/// spec, then the fields of each section in the order of its rows. Only what is drawn and takes typing is in it, so
/// Tab goes round it and the keyboard is given only there: the fields of a folded section are left out, so is a field
/// waiting for its slot ([`waits_for_its_slot`]), a field greyed in the mode chosen (the length of a cut up to a face)
/// and a value standing as a reference ("ref." ticked) - a keyboard in a field the box does not draw, or draws to take
/// no typing, keeps Esc from the tool. Reported behaviour: the width of an ellipse reopened as a reference holds the
/// keyboard through every Esc; Tab in a fillet with no edge picked gives the keyboard to its radius, which is not
/// drawn, and the tool stays in hand through every Esc; up to a face, the first Esc only took the keyboard from the
/// greyed length.
#[must_use]
pub fn box_order<'s>(spec: &'s ToolSpec, state: &ToolState, derived: &Derived) -> Vec<&'s FieldSpec> {
    let standing = crate::Standing { spec, state, derived };
    let as_reference =
        |field: &FieldSpec| spec.layout.field(&field.key).is_some_and(|placed| placed.stands_as_reference(standing));
    box_fields(spec, state, derived)
        .into_iter()
        .filter(|field| {
            !as_reference(field) && !waits_for_its_slot(field, state) && !derived.inactive.contains(&field.key)
        })
        .collect()
}

/// The fields of the box in the order a person meets them, a value standing as a reference among them.
fn box_fields<'s>(spec: &'s ToolSpec, state: &ToolState, derived: &Derived) -> Vec<&'s FieldSpec> {
    let shown = crate::host::shown_fields(spec, state, derived);
    let layout = &spec.layout;
    let mut order: Vec<&FieldSpec> = shown.iter().copied().filter(|field| !layout.names(&field.key)).collect();
    for (at, section) in layout.sections.iter().enumerate() {
        let open = u32::try_from(at).is_ok_and(|at| section_open(spec, state, at));
        if !open {
            continue;
        }
        for cell in section.rows.iter().flat_map(|r| &r.cells) {
            if let BoxCell::Field(placed) = cell
                && let Some(field) = shown.iter().copied().find(|field| field.key == placed.key)
            {
                order.push(field);
            }
        }
    }
    order
}
