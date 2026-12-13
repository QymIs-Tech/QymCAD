//! What the frame draws a tool from: its spec, its state, its stage and gate, and whether it is in hand or a view it
//! left on. The one job owned here: the read-only view of a tool the host holds.

use qymcad_doc::Refusal;
use qymcad_notice::Notice;
use qymcad_ops::Preview;

use super::{Boxed, Gate, Keyboard, Stage, ask_of, boxed, ends_now, shown_fields, wanted_notice};
use crate::{BoxUndo, Derived, EditingKind, Follow, InputRef, Preset, ToolSpec, ToolState};

/// A handle held by the pointer: its key and the value of its slot it stands for, apart from the other arrows of one
/// key laid at every value ([`crate::Drives::EachItem`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraggedHandle<'a> {
    /// The handle.
    pub handle: &'a crate::HandleKey,
    /// The value it stands for.
    pub item: crate::HandleItem,
}

/// What the frame draws the tool in hand from: its spec, its state, its stage and gate, what it derived, what follows
/// the pointer, its words, its preview.
#[derive(Clone, Copy)]
pub struct ToolView<'a> {
    /// The spec.
    pub spec: &'a ToolSpec,
    /// The state.
    pub state: &'a ToolState,
    /// The stage.
    pub stage: &'a Stage,
    /// Which field holds the keyboard.
    pub keyboard: &'a Keyboard,
    /// What the tool derived.
    pub derived: &'a Derived,
    /// What follows the pointer.
    pub follow: &'a Follow,
    /// The words of the last event on the plate that are no refusal: the selection a take left, a hint. A refusal or
    /// an error an event is answered with is said once on the status line ([`super::HostEffect::Say`]), never here.
    pub told: &'a [Notice],
    /// The preview shown.
    pub preview: Option<&'a Preview>,
    /// The ghost of a rounding the kernel refused, while the refusal stands: where the rounding asked would run.
    pub ghost: Option<&'a qymcad_ops::Ghost>,
    /// The arrows of the first legs of the chamfer previewed, as the kernel lays them whether it built the bevel or
    /// refused it: what a handle that flips a leg draws and is clicked at.
    pub legs: Option<&'a qymcad_ops::LegArrows>,
    /// The row of one value of a field given per item or per set the pointer stands on in the box: the view lights the
    /// values of that row (the edge of "Radius (2)"), as a pro-CAD lights the edge of the row under the pointer.
    pub pointed_row: Option<&'a crate::ItemField>,
    /// The operation the tool would apply as it stands: what decides the range and the unit of a number whose spec
    /// the choices of the operation decide (the radius of a primitive).
    pub draft: Option<&'a qymcad_ops::OpRequest>,
    /// The modes and switches the tool was taken with: the command row lit is the one with this preset.
    pub preset: Option<&'a Preset>,
    /// Whether the tool is in hand or a view it left on after Enter.
    pub held_as: HeldAs,
    /// The handle held by the pointer while it is dragged, and the value it stands for: drawn hot, thicker than the
    /// others.
    pub dragged: Option<DraggedHandle<'a>>,
    /// Whether Esc steps the tool back as it stands rather than putting it down ([`crate::Back::Nothing`] is not the
    /// tool's answer): a pattern of a sketch, put down with what it picked at once, has no step back.
    pub steps_back: bool,
}

/// What a switch of a tool stands by: its spec, its state, what it worked out.
#[derive(Clone, Copy)]
pub struct Standing<'a> {
    /// The spec.
    pub spec: &'a ToolSpec,
    /// The state.
    pub state: &'a ToolState,
    /// What it worked out.
    pub derived: &'a Derived,
}

/// WHERE A SWITCH STANDS: as the person set it, else as the tool worked it out ([`crate::Derived::switches`]), else its
/// spec's default - the one reading of a switch, by the bar, the box, the handles and the order of the box alike.
#[must_use]
pub fn switch_lit(standing: Standing<'_>, switch: &crate::SwitchKey) -> crate::Lit {
    let Standing { spec, state, derived } = standing;
    if let Some(lit) = state.switches.get(switch) {
        return *lit;
    }
    let worked = derived.switches.iter().find(|set| set.key == *switch).map(|set| set.is);
    let default = spec.switches.iter().find(|one| one.key == *switch).map(|one| one.default);
    worked.or(default).unwrap_or(crate::Lit::Off)
}

impl ToolView<'_> {
    /// WHETHER THE FIRST ESC LETS THE TOOL GO, a field holding the keyboard or not: a record reopened whose spec
    /// leaves what follows Apply to the host, or a record the tool's step back has nothing to step through (a shape
    /// opened by a double click). Reported behaviour: after a dimension was opened by a double click, Esc had to be
    /// pressed twice, the first only leaving the field.
    #[must_use]
    pub fn lets_go_at_esc(&self) -> bool {
        reopened(self.spec, self.state) || (self.state.editing.kind() == EditingKind::Existing && !self.steps_back)
    }
}

/// Whether `state` holds a record reopened for editing and `spec` leaves what follows Apply to the host (any
/// [`crate::AfterApply`] but `Continue`): the one rule the view and the host read.
pub(super) fn reopened(spec: &ToolSpec, state: &ToolState) -> bool {
    state.editing.kind() == EditingKind::Existing && spec.after_apply != crate::AfterApply::Continue
}

/// What Undo does with a tool in hand ([`ToolView::undo_at_box`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoAtBox {
    /// No box that takes Undo stands ([`crate::Derived::box_undo`]): Undo is the document's, or the text's of a field
    /// holding the keyboard.
    Past,
    /// A box that takes Undo stands at a record not made yet (a new dimension): the tool starts again, empty,
    /// and nothing else is taken back.
    Closes,
    /// A box that takes Undo stands at a record of the document (a shape just drawn, a dimension reopened): the
    /// tool starts again, empty, then the document's last step is taken back.
    ClosesAndUndoes,
}

/// How the frame holds the tool it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldAs {
    /// In hand: clicks on the model go to it, its bar and box end in its own ends.
    InHand,
    /// A view it made left on after Enter (a section): no tool in hand - clicks on the model select and Esc goes past
    /// it - while its bar and its box stand, ending in "Close (Esc)", as the released section stood after Enter until
    /// it was turned off.
    LeftOn,
}

impl ToolView<'_> {
    /// Where a switch stands: as the person set it, else as the tool worked it out ([`crate::Derived::switches`]),
    /// else its spec's default.
    #[must_use]
    pub fn lit(&self, switch: &crate::SwitchKey) -> crate::Lit {
        switch_lit(Standing { spec: self.spec, state: self.state, derived: self.derived }, switch)
    }

    /// The choice in force in `group`: as the state holds it, else the group's default. The one door the bar, the box and
    /// the checks read it by, as [`ToolView::lit`] is for a switch.
    #[must_use]
    pub fn chosen<'s>(&'s self, group: &'s crate::ModeGroup) -> &'s crate::ChoiceKey {
        self.state.choice(&group.key).unwrap_or(&group.default)
    }

    /// THE WORDS OF CHOICE `choice` OF `group` as the bar, the box and the checks show it: the tool's for this take,
    /// else the choice's own; `None` for a key the group does not hold.
    #[must_use]
    pub fn choice_word(&self, group: &crate::ModeGroup, choice: &crate::ChoiceKey) -> Option<qymcad_phrase::Phrase> {
        let choice = self.derived.choices_of(group).into_iter().find(|one| one.key == *choice)?;
        Some(self.derived.choice_words(&group.key, &choice).word)
    }

    /// What the bar and the box end in now: "Close (Esc)" alone for a view left on; in hand, the tool's own ends,
    /// [`crate::Ends::ByBox`] being Apply and Cancel while a box of values stands - a drawing box at a shape it
    /// reopened (the fields a drawing shows on a new take are numbers of its bar moved into the box), any other
    /// tool's box with a field shown - and Close while none does, as the bars of the released sketch ended.
    #[must_use]
    pub fn ends(&self) -> crate::Ends {
        match self.held_as {
            HeldAs::InHand => ends_now(self.spec, self.state, self.derived),
            HeldAs::LeftOn => crate::Ends::Close,
        }
    }

    /// What Undo (its key, or the menu's) does with this tool in hand, as the released sketch took it while the box of
    /// a shape or of a dimension stood: the shape is in the document already, so Undo is meant for it, not for the text
    /// of the field. A view left on, a tool whose box is down, and a tool that does not declare it
    /// ([`crate::Derived::box_undo`]) let it past.
    #[must_use]
    pub fn undo_at_box(&self) -> UndoAtBox {
        let stands = boxed(self.spec, self.state, self.derived) == Boxed::Open;
        let takes = self.held_as == HeldAs::InHand && self.derived.box_undo == BoxUndo::TakesTheBox && stands;
        if !takes {
            return UndoAtBox::Past;
        }
        match self.state.editing.kind() {
            EditingKind::New => UndoAtBox::Closes,
            EditingKind::Existing => UndoAtBox::ClosesAndUndoes,
        }
    }

    /// The gate.
    #[must_use]
    pub fn gate(&self) -> Gate {
        gate_of(self)
    }

    /// The fields shown, in the order of the box: by the spec's conditions and not hidden by the tool.
    #[must_use]
    pub fn shown_fields(&self) -> Vec<&crate::FieldSpec> {
        shown_fields(self.spec, self.state, self.derived)
    }

    /// The readout of a slot on the bar: what it holds named by the tool for this take while it holds something
    /// ([`crate::OptionOf::Slot`], "Plane: World XY" as the released bar named it), else its readout with the count of
    /// values it holds.
    #[must_use]
    pub fn readout(&self, slot: &crate::SlotSpec) -> qymcad_phrase::Phrase {
        // words given a slot while it is empty are its ask ([`ask_of`]), never its readout
        let held = !self.state.values(&slot.key).is_empty();
        if let Some(named) = self.derived.words_of(&crate::OptionOf::Slot(slot.key.clone())).filter(|_| held) {
            return named.word;
        }
        qymcad_phrase::Phrase::of_key(slot.readout.clone())
            .with("n", qymcad_phrase::Arg::count(self.state.values(&slot.key).len()))
    }

    /// What a slot asks for on the bar while it holds nothing, for this take ([`ask_of`]).
    #[must_use]
    pub fn ask(&self, slot: &crate::SlotSpec) -> qymcad_phrase::Phrase {
        ask_of(slot, self.state, self.derived)
    }

    /// The refusal standing at a field, when the stage stands refused there.
    #[must_use]
    pub fn refusal_at(&self, at: &InputRef) -> Option<&Refusal> {
        match self.stage {
            Stage::Refused { refusal, at: standing } => (standing == at).then_some(refusal),
            Stage::Waiting { .. } | Stage::Checking { .. } | Stage::Ready { .. } | Stage::Applying { .. } => None,
        }
    }
}

/// The gate of the stage of `view`.
fn gate_of(view: &ToolView<'_>) -> Gate {
    let spec = view.spec;
    match view.stage {
        Stage::Waiting { wanted } => Gate::Waiting(wanted_notice(wanted, spec, view.state, view.derived)),
        Stage::Checking { .. } if spec.preview == crate::PreviewKind::Trial => Gate::Checking,
        Stage::Checking { .. } | Stage::Ready { .. } => Gate::Open,
        Stage::Refused { refusal, .. } => Gate::Refused(refusal.clone()),
        Stage::Applying { .. } => Gate::Applying,
    }
}
