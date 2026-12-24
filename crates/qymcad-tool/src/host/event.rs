//! The events of the tool in hand and their payloads, as the frame's input phase reads them once per frame, and the
//! answers of the preview service and the session. The one job owned here: name every event a tool in hand can be
//! told, so the stage machine of [`super::ToolHost::step`] has one input type.

use std::path::PathBuf;
use std::time::Duration;

use qymcad_doc::Refusal;
use qymcad_ops::Preview;
use qymcad_pick::Hit;

use super::{ApplyTicket, PreviewTicket};
use crate::{FieldKey, HandleKey, ItemField, Made, ModeIs, Pick, PressKey, SlotKey, SwitchIs};

/// One event of the tool in hand, read once per frame by the frame's input phase.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolEvent {
    /// A click with the tool in hand. A drawing laid shape by shape ([`crate::Lays::EachShape`]: a segment of a
    /// chain) or on the last or the placing click of its shape ([`crate::Finish::LastClick`],
    /// [`crate::Finish::Placed`]) applies on the click that completes its draft, with no Enter.
    Pick(Pick),
    /// The second click of a double click, sent after its [`ToolEvent::Pick`]: it finishes a drawing. A drawing laid
    /// once that a double click finishes ([`crate::Lays::AtFinish`] with [`crate::Finish::DoubleClick`]: a spline)
    /// applies its draft; any other drawing (a chain of lines) ends its chain and starts again, fresh, once the click's
    /// own step has landed. A tool that does not draw takes nothing more from it.
    DoubleClick(Pick),
    /// A click of the view with the tool in hand that hit nothing at all: refused in words on the status line, the
    /// tool and its picks kept. A click with a tool in hand is never dropped in silence.
    Missed,
    /// A click of the view with the tool in hand that took nothing, over a thing of a component beside the one worked
    /// in that the tool's kinds would take ([`qymcad_pick::space::beyond_context`]): refused in the tool's words for
    /// such a thing ([`crate::FrameHooks::beside`]), else as [`ToolEvent::Missed`].
    MissedBeside(Hit),
    /// The press that starts a drag: given to the tool as a click.
    DragBegin(Pick),
    /// The pointer moved while a drag holds: followed by the tool ([`crate::Tool::pointer`], its pick marked
    /// [`crate::Gesture::DragStep`]), which may move its state (the trail of a fence); nothing is taken as a click.
    DragStep(Pick),
    /// The release that ends a drag: given to the tool as a click, then the draft, complete and checked, is applied
    /// once, so a drag is one undo step; a draft that waits or is refused says why, as Enter does.
    DragEnd(Pick),
    /// The pointer resting with the tool in hand: followed by the tool, which may move its state (the side of an
    /// offset).
    Hover(Pick),
    /// A frame of the view drawn while the tool animates ([`crate::Animates::EveryFrame`]); a tool that does not
    /// animate takes nothing from it.
    Frame(FrameTick),
    /// The place of a track dragged or pressed ([`crate::Derived::track`]): the number goes into its field, as one
    /// dragged by a handle does, and the keyboard stays where it is.
    Tracked(Tracked),
    /// Text typed into a field.
    Typed(FieldTyped),
    /// Text typed into the field of one value of a slot ([`crate::FieldValue::PerItem`]).
    TypedAt(ItemTyped),
    /// A field took the keyboard.
    Focused(FieldKey),
    /// A field gave the keyboard up.
    LeftField(FieldKey),
    /// Text typed into the name row of a field.
    Named(FieldNamed),
    /// The words of an offer of the tool ([`crate::Derived::offers`]), as the interface said them: they stand in the
    /// field of words while the person has typed nothing there.
    OfferSaid(FieldTyped),
    /// A file chosen in the chooser a tool asked for ([`super::HostEffect::ChooseFile`]): its path goes into the
    /// field of words named.
    FileChosen(FileChosen),
    /// A mode chosen on the bar.
    Chose(ModeIs),
    /// A switch set on the bar.
    Switched(SwitchIs),
    /// A one-shot button of the bar pressed.
    Pressed(PressKey),
    /// The reset of a slot pressed.
    ResetSlot(SlotKey),
    /// A press on the row of a value of a slot ([`crate::SlotItem`]).
    Item(crate::ItemEvent),
    /// The elements an expansion of a pick found ([`crate::Expansion`]), given to a slot whole: what the slot held is
    /// replaced by them, as many as the slot takes.
    Described(DescribedFill),
    /// A handle dragged.
    HandleMoved(HandleMove),
    /// A handle let go.
    HandleReleased(HandleKey),
    /// A handle clicked and not dragged: the number it drives asked to be typed, as the released gizmo opened one
    /// field for the arrow or the ring clicked; the edge an arrow of a first leg stands at flipped.
    HandleClicked(HandleClick),
    /// The person's files of the shelf changed: what the tool offers of them is read again.
    ShelfChanged,
    /// Enter.
    Enter,
    /// Esc.
    Esc,
    /// Tab or Shift+Tab.
    Tab(TabWay),
    /// The title of a section of the box pressed: the section folded or opened ([`crate::BoxLayout`]).
    Folded(crate::FoldIs),
    /// The Apply button.
    ApplyButton,
    /// The Cancel button, of a bar or of a box at the geometry.
    CancelButton,
    /// The Close button of a bar: the tool is put down.
    CloseButton,
    /// Undo pressed while a box that takes it stands ([`crate::ToolView::undo_at_box`]): the tool starts
    /// again, empty, and what its box held is not laid.
    Undo,
    /// "Add a set" under the sets of a slot pressed: a new set opened, the values picked from now on going into it.
    NewSet(SlotKey),
    /// The row of a set of a slot pressed: that set picked into from now on.
    SetChosen(SetAt),
    /// The pointer came onto the row of one value of a field given per item or per set ([`ItemField`]: the field and
    /// the value's place, or the set's number), or left the row it was on (`None`): what the view lights as the
    /// pointed row's values ([`crate::ToolView::pointed_row`]).
    RowPointed(Option<ItemField>),
    /// A preview job answered.
    Previewed(PreviewAnswer),
    /// An Apply answered.
    Applied(ApplyAnswer),
}

impl ToolEvent {
    /// Whether the event comes from the bar or the box of a tool, not from the model or a key: what a view left on
    /// after Enter still answers with nothing in hand.
    #[must_use]
    pub fn is_of_bar_or_box(&self) -> bool {
        match self {
            ToolEvent::Typed(_)
            | ToolEvent::Tracked(_)
            | ToolEvent::TypedAt(_)
            | ToolEvent::Focused(_)
            | ToolEvent::LeftField(_)
            | ToolEvent::Named(_)
            | ToolEvent::OfferSaid(_)
            | ToolEvent::Pressed(_)
            | ToolEvent::Folded(_)
            | ToolEvent::NewSet(_)
            | ToolEvent::SetChosen(_)
            | ToolEvent::RowPointed(_)
            | ToolEvent::CancelButton
            | ToolEvent::CloseButton => true,
            ToolEvent::Pick(_)
            | ToolEvent::DoubleClick(_)
            | ToolEvent::Missed
            | ToolEvent::MissedBeside(_)
            | ToolEvent::DragBegin(_)
            | ToolEvent::DragStep(_)
            | ToolEvent::DragEnd(_)
            | ToolEvent::Hover(_)
            | ToolEvent::Frame(_)
            | ToolEvent::FileChosen(_)
            | ToolEvent::Chose(_)
            | ToolEvent::Switched(_)
            | ToolEvent::ResetSlot(_)
            | ToolEvent::Item(_)
            | ToolEvent::Described(_)
            | ToolEvent::HandleMoved(_)
            | ToolEvent::HandleReleased(_)
            | ToolEvent::HandleClicked(_)
            | ToolEvent::ShelfChanged
            | ToolEvent::Enter
            | ToolEvent::Esc
            | ToolEvent::Undo
            | ToolEvent::Tab(_)
            | ToolEvent::ApplyButton
            | ToolEvent::Previewed(_)
            | ToolEvent::Applied(_) => false,
        }
    }
}

/// A set of the values of a slot ([`crate::SlotSets`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetAt {
    /// The slot.
    pub slot: SlotKey,
    /// The number of the set.
    pub set: u32,
}

/// The elements an expansion of a pick found, for a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct DescribedFill {
    /// The slot.
    pub slot: SlotKey,
    /// The elements, in the order found.
    pub items: Vec<qymcad_select::Picked>,
    /// The description they were found by, kept with them in the slot.
    pub query: Option<qymcad_doc::TopoQuery>,
}

/// A place on the track of a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Tracked {
    /// The field of the track.
    pub field: FieldKey,
    /// The number there.
    pub at: f64,
}

/// Text typed into a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldTyped {
    /// The field.
    pub field: FieldKey,
    /// The whole text of the field now.
    pub text: String,
}

/// Text typed into the field of one value of a slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemTyped {
    /// The field and the value.
    pub at: ItemField,
    /// The whole text of that field now; empty gives the value back the number of its field.
    pub text: String,
}

/// Text typed into the name row of a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldNamed {
    /// The field.
    pub field: FieldKey,
    /// The whole text of the name row now; empty takes the name away.
    pub text: String,
}

/// A handle dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleMove {
    /// The handle.
    pub handle: HandleKey,
    /// How far since the last move: mm for an arrow, deg for a ring.
    pub by: f64,
    /// Which value of its slot the handle stands for.
    pub item: crate::HandleItem,
    /// The keys held while it moved: the command key snaps a stepped handle as the switch of the snap does.
    pub held: qymcad_select::Modifiers,
}

/// A handle clicked and not dragged: the handle, and the value of its slot or the edge it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleClick {
    /// The handle.
    pub handle: HandleKey,
    /// What it stands for.
    pub item: crate::HandleItem,
}

/// Which way Tab goes round the fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabWay {
    /// Tab.
    Forward,
    /// Shift+Tab.
    Back,
}

/// A preview job answered.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewAnswer {
    /// The job's ticket.
    pub ticket: PreviewTicket,
    /// What the operation door answered.
    pub preview: Preview,
}

/// An Apply answered by the session.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyAnswer {
    /// The Apply's ticket.
    pub ticket: ApplyTicket,
    /// What came of it.
    pub outcome: ApplyOutcome,
}

/// What came of an Apply.
#[derive(Clone, Debug, PartialEq)]
pub enum ApplyOutcome {
    /// One undo step was made.
    Made(Made),
    /// The document did not change: no step.
    Unchanged,
    /// Refused; nothing changed (the session's door is atomic).
    Refused(Refusal),
    /// A document is being opened; nothing ran.
    Busy,
    /// A step the person made while the request waited overtook it: nothing ran, and who let it go says so.
    Overtaken,
}

/// A frame of the view while the tool animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTick {
    /// The pointer where it stands.
    pub pointer: Pick,
    /// The time since the frame before.
    pub since: Duration,
}

/// A file chosen for a field of words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChosen {
    /// The field of words.
    pub into: FieldKey,
    /// The file.
    pub path: PathBuf,
}
