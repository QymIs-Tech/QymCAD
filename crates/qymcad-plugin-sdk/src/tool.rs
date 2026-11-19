//! A plugin's tool: its spec as data and its hooks, the program's tool hooks method for method. The one job owned
//! here: which of a plugin's tools a hook of the host is for.

use crate::View;
use crate::wit::qymcad::plugin::requests::Applied;
use crate::wit::qymcad::plugin::types::Refusal;
use crate::wit::qymcad::plugin::ui_types::{
    After, AfterApply, Back, BoxPlace, Derived, Draft, Ends, Flow, Follow, Ghost, Hit, HitAnswer, PointerPlace,
    PressAnswer, PreviewKind, Previews, Product, ProductKind, Remember, ReopenTarget, ToolHead, ToolRef, ToolSpec,
    ToolStart, ToolState,
};

/// A tool of a plugin. Every hook is a pure function of the state, the event and the view: the host holds the
/// state, draws the bar, the box and the plate from the spec and the state, and calls a hook on an event only. No
/// hook writes the document: the draft [`Tool::request`] answers is applied by the host on Enter, as one undo step.
///
/// A hook with a default answers the neutral answer: the event changes nothing.
pub trait Tool {
    /// The tool as data: its reference (its bench and its code), head, flow, modes, slots, fields and product.
    /// Registered once, in `start`; the hooks of the reference reach this tool.
    fn spec(&self) -> ToolSpec;

    /// The state the tool is taken with, from the selection sorted into its slots, the command's preset and what it
    /// kept.
    ///
    /// # Errors
    ///
    /// The refusal said when the tool cannot be taken here.
    fn start(&self, start: ToolStart, view: &View) -> Result<ToolState, Refusal>;

    /// What the tool does with a pick its waiting slot wants.
    fn on_hit(&self, _state: ToolState, _hit: Hit, _view: &View) -> HitAnswer {
        HitAnswer::Pass
    }

    /// What a one-shot button of the bar does, by the button's code.
    fn pressed(&self, _state: ToolState, _press: String, _view: &View) -> PressAnswer {
        PressAnswer::Pass
    }

    /// What follows the pointer.
    fn on_pointer(&self, _state: ToolState, _at: PointerPlace, _view: &View) -> Follow {
        Follow::Nothing
    }

    /// Derived defaults, words on the plate, handles, inputs drawn, the words offered to its fields of words, the
    /// words a field is chosen among, and what the preview shows.
    fn derive(&self, _state: ToolState, _view: &View) -> Derived {
        nothing_derived()
    }

    /// The request the tool would apply now, what it still waits for, or why nothing it holds can be applied
    /// ([`Draft::Refused`]: Enter says the refusal at the input it names and keeps the tool).
    fn request(&self, state: ToolState, view: &View) -> Draft;

    /// What Esc releases.
    fn step_back(&self, _state: ToolState) -> Back {
        Back::Nothing
    }

    /// What follows an applied step, for a tool whose spec continues.
    fn after_applied(&self, _state: ToolState, _applied: Applied, _view: &View) -> After {
        After::PutDown
    }

    /// The state the tool is reopened with on a record it made.
    ///
    /// # Errors
    ///
    /// By default a refusal of cause `unsupported`: a tool whose spec reopens nothing is never reopened.
    fn reopen(&self, _target: ReopenTarget, _view: &View) -> Result<ToolState, Refusal> {
        Err(unsupported())
    }
}

/// Nothing derived: no defaults, nothing hidden, no words, no handles, no inputs drawn, no words offered or listed,
/// and the preview showing the draft.
#[must_use]
pub fn nothing_derived() -> Derived {
    Derived {
        defaults: Vec::new(),
        hidden: Vec::new(),
        says: Vec::new(),
        handles: Vec::new(),
        inputs: Ghost { lines: Vec::new(), points: Vec::new(), sheet_lines: Vec::new(), sheet_points: Vec::new() },
        offers: Vec::new(),
        lists: Vec::new(),
        previews: Previews::Draft,
    }
}

/// The draft of a tool this plugin does not serve: complete, and writing nothing, so Enter changes nothing.
pub(crate) fn writes_nothing() -> Draft {
    Draft::Ready(Product::Nothing)
}

/// The refusal of a hook for a tool or a record this plugin does not serve.
pub(crate) fn unsupported() -> Refusal {
    crate::unsupported("plugin-hook-unserved")
}

/// The spec of a command tool named `id` with `head`, producing `product`: no modes, switches, presses, slots,
/// fields or handles yet, Apply and Cancel ending it, put down after Apply, reopening nothing, remembering nothing,
/// its box in a corner of the view and the operation previewed. A tool fills in the lists it has.
#[must_use]
pub fn command_spec(id: ToolRef, head: ToolHead, product: ProductKind) -> ToolSpec {
    ToolSpec {
        id,
        head,
        flow: Flow::Command,
        modes: Vec::new(),
        switches: Vec::new(),
        presses: Vec::new(),
        slots: Vec::new(),
        fields: Vec::new(),
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product,
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::OfOperation,
    }
}

/// The tool of `tools` whose spec carries the reference `id`.
///
/// # Errors
///
/// A refusal of cause `unsupported` when no tool carries it: the host calls only tools the plugin registered, so
/// this is a reference the plugin's own registration did not make.
pub fn tool_of<'a>(tools: &'a [Box<dyn Tool>], id: &ToolRef) -> Result<&'a dyn Tool, Refusal> {
    tools.iter().map(AsRef::as_ref).find(|tool| tool.spec().id == *id).ok_or_else(unsupported)
}
