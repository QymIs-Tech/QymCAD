//! WHAT A TOOL MAKES: the draft of its request, what it still waits for, and the product applied - a change of the
//! document, a section, a view or a clip.

use super::{
    ClipRequest, FieldKey, FieldSet, Id, InputRef, ModeIs, OpCode, OpRequest, Phrase, Plane, Refusal, SketchRec,
    SlotKey, SlotPut, SwitchIs, WorkbenchId,
};

/// The request a tool would apply now, what it still waits for, or why it cannot be made.
#[derive(Clone, Debug, PartialEq)]
pub enum Draft {
    /// Something is missing.
    Waiting(Wanted),
    /// Complete.
    Ready(Product),
    /// Nothing the tool holds can be applied, and why, standing at the input it names (the face of a text gone from
    /// the machine): Enter says it and keeps the tool, as a refusal of the operation's check does.
    Refused(DraftRefusal),
    /// The document holds already what the tool would make (a constraint the sketch holds): nothing is applied, the
    /// words are said in the tone of information, the selection is let go and the tool is put down at once, whatever
    /// its flow.
    Settled(Phrase),
}

/// Why a draft cannot be made, and where the refusal stands in the tool.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftRefusal {
    /// Why.
    pub refusal: Refusal,
    /// The input it stands at.
    pub at: InputRef,
}

/// What a draft waits for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Wanted {
    /// A pick for this slot.
    Slot(SlotKey),
    /// A value in this field.
    Field(FieldKey),
}

/// What a complete draft makes.
#[derive(Clone, Debug, PartialEq)]
pub enum Product {
    /// A change of the document: one request, one undo step. Boxed: a request is many times the size of the other
    /// products.
    Operation(Box<OpRequest>),
    /// A change of an add-on's own section: one undo step too.
    Section(SectionRequest),
    /// A change of the view only: no step.
    View(ViewRequest),
    /// A copy or a cut put on the clipboard (sketch geometry with its base point): no step, the document is left as it
    /// is until a paste lands. The frame hands it to the session's clipboard door, which judges it by the same check
    /// ([`qymcad_ops::clip_refusal`]). Boxed: a request names its picks.
    Clip(Box<ClipRequest>),
    /// Nothing (a measure).
    Nothing,
}

impl Product {
    /// The change of the document the product is, when it is one.
    #[must_use]
    pub fn request(&self) -> Option<&OpRequest> {
        match self {
            Product::Operation(request) => Some(request),
            Product::Section(_) | Product::View(_) | Product::Clip(_) | Product::Nothing => None,
        }
    }
}

/// A change of the view a tool asks for. Never a step: a view is not the document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewRequest {
    /// Cut the view by this plane, the side the normal points to taken away.
    Section(Plane),
    /// Show the sheet of this sketch flat for a while (the region picker), keeping the view to return to.
    Flat(Id<SketchRec>),
    /// Show the space for a while, the 3D view in front of a sheet shown flat, keeping the view to return to: what a
    /// command of the Part borrows while it picks on bodies.
    Space,
    /// The view as it was before the tool asked: no section, the flat view returned.
    Restore,
    /// The view the tool borrowed given back as it was ([`ViewRequest::Flat`], [`ViewRequest::Space`]), a section left
    /// standing by another tool kept.
    GiveBack,
    /// The view the tool borrowed let go as the tool is put down: given back where the tool showed another kind of view
    /// (a sheet flat for its pick), the camera the person moved kept where it showed the same.
    LetGo,
}

/// A change of an add-on's own section, as its tool asks for it: the operation of the add-on and what the tool holds.
/// The add-on's operation reads it; nothing else does.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionRequest {
    /// The add-on whose section changes.
    pub bench: WorkbenchId,
    /// Its operation.
    pub op: OpCode,
    /// The modes of the tool.
    pub choices: Vec<ModeIs>,
    /// The switches of the tool.
    pub switches: Vec<SwitchIs>,
    /// The values of the fields.
    pub values: Vec<FieldSet>,
    /// The texts of the fields of words.
    pub words: Vec<crate::WordsSet>,
    /// The picks.
    pub picks: Vec<SlotPut>,
}

impl SectionRequest {
    /// THE REQUEST OF THE OPERATION `op` OF `bench` ON NOTHING YET: no choice, switch, value, text or pick - what a
    /// tool or a row holds is put over it.
    #[must_use]
    pub fn of(bench: &WorkbenchId, op: &OpCode) -> SectionRequest {
        SectionRequest {
            bench: bench.clone(),
            op: op.clone(),
            choices: Vec::new(),
            switches: Vec::new(),
            values: Vec::new(),
            words: Vec::new(),
            picks: Vec::new(),
        }
    }
}
