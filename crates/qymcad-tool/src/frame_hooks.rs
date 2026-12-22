//! The hooks of a tool the frame asks with an answer by default: a choice that writes more than itself, the words of
//! a click that took nothing or took a thing beside the component worked in, the words of Enter short of a pick, the
//! refusal of the tool's operation in its own words, and Enter as a step of the tool. The one job owned here: a hook
//! with a default answer is declared once, and a tool built over the hooks of its workbench hands them through
//! [`crate::Tool::hooks`] in one line, so a hook added here is never threaded through an adapter.

use qymcad_doc::Refusal;
use qymcad_pick::Hit;

use crate::{FieldKey, ModeIs, SwitchIs, ToolRead, ToolState, Wanted};

/// THE HOOKS OF A TOOL THE FRAME ASKS WITH AN ANSWER BY DEFAULT. A tool answers them through [`crate::Tool::hooks`].
pub trait FrameHooks: Send + Sync {
    /// The state a mode chosen that changes the choice in force moves the tool to, `state` already holding the new
    /// choice, when the tool reads more of the choice than the choice itself: the sign before a round value changed
    /// writes the number in its field anew as the other size. `None`, as most tools answer: the choice alone.
    fn chose(&self, _state: &ToolState, _mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        None
    }

    /// The state a switch set that changes its light moves the tool to, `state` already holding the new light, when the
    /// tool reads more of it than the light: the edges of a gap turned write the number in its field anew as the
    /// geometry measures it there. `None`, as most tools answer: the light alone.
    fn switched(&self, _state: &ToolState, _switch: &SwitchIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        None
    }

    /// The state a number typed into a field moves the tool to, `state` already holding the text, when a switch follows
    /// the field: the lock of a freedom of a joint closed by its value typed, as the released box pinned a value typed
    /// into its field; a run that plays stopped at the time given. A place of a track taken ([`crate::Track`]) is a
    /// number given so too. `None`, as most tools answer: the text alone.
    fn typed(&self, _state: &ToolState, _field: &FieldKey) -> Option<ToolState> {
        None
    }

    /// The refusal of a click that found nothing the tool takes (a click past every region of the sketch an extrusion
    /// holds: "Missed - click a contour"); `None` for the host's own words.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        None
    }

    /// The state the pick of what a value of a slot holds moves the tool to, pressed on its row ([`crate::SlotItem`]):
    /// a section of a loft given back as its sketch, so its contour is clicked again on its sheet. `None`, as most
    /// tools answer: no such pick.
    fn item_picked(&self, _state: &ToolState, _at: &crate::ItemAt, _read: &ToolRead<'_>) -> Option<ToolState> {
        None
    }

    /// The refusal Enter says while the tool waits for `wanted`, in place of the ask of what it waits for (a group of
    /// fewer than two parts: "A group needs at least two parts"; a section of a loft given as a sketch whose contour is
    /// still to be clicked, named); `None` says the ask.
    fn short(&self, _state: &ToolState, _wanted: &Wanted, _read: &ToolRead<'_>) -> Option<Refusal> {
        None
    }

    /// The refusal of a click that took nothing over `hit`, a thing of a component beside the one worked in (an edge
    /// of a part beside clicked with the fillet in hand: "The edge belongs to another part"); `None` answers as
    /// [`FrameHooks::missed`] does.
    fn beside(&self, _state: &ToolState, _hit: &Hit) -> Option<Refusal> {
        None
    }

    /// The refusal of the tool's own operation (its check, its trial build or its Apply) put in the tool's own words,
    /// as a command of the released program said what went wrong in its terms rather than the kernel's (a plane
    /// dividing no face: "This plane does not divide the faces"); `None` keeps the refusal as the operation gave it.
    fn restate(&self, _refusal: &Refusal) -> Option<Refusal> {
        None
    }

    /// The state Enter moves the tool to instead of applying, when Enter is a step of the tool (the regions of a new
    /// extrusion picked over the flat sheet: Enter gives the view back for the sizes, the next Enter applies; the parts
    /// a name typed whole names, put in hand to be brought in); `None` for a tool Enter applies.
    fn forward(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Option<ToolState> {
        None
    }
}
