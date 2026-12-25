//! The stage of the tool in hand worked out again after its state changed: the tool's derived defaults put in, its
//! draft asked, the draft judged by the operation's own check, a preview asked when the request shown changed (the
//! draft, or a request the tool shows and never applies). The one place a stage is decided, so the field, the bar,
//! Enter and the plate read one verdict.

use std::sync::Arc;

use qymcad_doc::{InputSlot, Refusal, RefusalCode, ValueInput, ValueRefusal};
use qymcad_ops::{MadeNumber, NameTaken, NamedRequest, NamedValue, OpRequest, ValueName};
use qymcad_threads::Numbers;
use qymcad_value::{ExprError, Ident, ValueSpec};

use super::gesture::{Gesturing, InDrag};
use super::{
    ApplyJob, ApplyRequest, ApplyTicket, GestureJob, GestureShow, GestureStage, HeldTool, HostEffect, HostView,
    Keyboard, KeyboardOwed, PreviewJob, PreviewTicket, ShownBy, ShownView, Stage, ToolHost,
};
use crate::said::{self, HostSaid};
use crate::{
    Back, Borrows, BoxKeyboard, Draft, FieldInput, FieldSpec, FieldValue, Flow, InputRef, NameEntry, NameReach, Naming,
    OpField, OpKind, PreviewKind, Previews, Product, ProductKind, SlotValue, ToolSpec, ToolState, ViewRequest, Wanted,
    usual,
};

impl ToolHost {
    /// WHAT THE TOOL IN HAND WORKS OUT, WORKED OUT AGAIN after jobs of the session landed: a count of the surfaces of a
    /// mesh, a rebuild, read by its hooks through the facts of the view, stands only after the frame it landed in.
    /// Without it the recognition said "Looking for surfaces..." until the next click, though the count had landed.
    /// A tool applying waits for its answer, as a step of it does.
    pub fn landed(&mut self, view: &HostView<'_>) -> Vec<HostEffect> {
        if matches!(self.held.as_ref().map(|held| &held.stage), Some(Stage::Applying { .. })) {
            return Vec::new();
        }
        refresh(self, view)
    }
}

/// WHAT WAS PICKED IS GONE: the head moved (undo, redo, a delete by another door) and a thing a slot of the tool in
/// hand holds no longer exists, by the judge the selection is dropped by ([`qymcad_select::Picked::fate`]). Every pick
/// is let go at once ([`usual::release_every_pick`]), as the released command cleared its picks, and the tool says
/// "What was picked is gone from the document - <what to pick now>" (`apply_feature_cmd`: `cmd-picks-gone`) on the
/// status line. The names are those of the last rebuild landed, as the selection's are: a face merged by a rebuild
/// still running is found gone only by a later move of the head. A tool a click on a body took is put down instead: it
/// stands on what was clicked.
pub(super) fn picks_gone(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    // the tool's own step moved the head: what it goes on with is its own answer, not a pick undo took away
    let own = std::mem::replace(&mut held.own_step, OwnStep::None);
    if own == OwnStep::Laid || matches!(held.stage, Stage::Applying { .. }) {
        return Vec::new();
    }
    let names = view.facts.names();
    let gone = held
        .state
        .slots
        .values()
        .flat_map(crate::SlotFill::values)
        .filter_map(SlotValue::stands_on)
        .any(|picked| picked.fate(&view.doc, names).is_some());
    if !gone {
        return Vec::new();
    }
    // A TOOL A CLICK ON A BODY TOOK STANDS ON WHAT WAS CLICKED, as the gizmo stands on the component selected and on
    // nothing once it is gone (`gizmo_component`): its pick gone, it is put down with its box, not left waiting for a
    // pick no one asked it for. Reported behaviour: a part selected and deleted, the box of its
    // gizmo hung in the top left corner of the window.
    if held.origin.taken_by_click() {
        return super::take::put_down(host, super::PutDownWhy::RecordGone);
    }
    let Back::Replace(state) = usual::release_every_pick(held.tool.spec(), &held.state) else { return Vec::new() };
    held.state = *state;
    let mut effects = refresh(host, view);
    let Some(held) = host.held.as_ref() else { return effects };
    let spec = held.tool.spec();
    let ask = match &held.stage {
        Stage::Waiting { wanted } => Some(super::wanted_notice(wanted, spec, &held.state, &held.derived).phrase),
        Stage::Checking { .. } | Stage::Ready { .. } | Stage::Refused { .. } | Stage::Applying { .. } => {
            spec.slots.first().map(|slot| super::ask_of(slot, &held.state, &held.derived))
        }
    };
    if let Some(ask) = ask {
        effects.push(HostEffect::Say(said::notice(&HostSaid::PicksGone { ask })));
    }
    effects
}

/// Whether the head was last moved by a step the tool in hand made itself: a tool that goes on after its step with
/// the state it chose (a plugin that keeps its picks while it thinks) is not told its picks are gone by its own step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OwnStep {
    /// No step of the tool's since the head last moved.
    None,
    /// The tool's Apply made a step: the next move of the head seen, which holds it and any other move of the same
    /// frame, is not judged.
    Laid,
}

/// THE PICKS AND THE CHOICES THE HANDLES WERE LAID FOR: a handle kept while a field does not read is kept only for
/// these.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LaidFor {
    /// The values of the slots.
    slots: std::collections::BTreeMap<crate::SlotKey, crate::SlotFill>,
    /// The choices of the groups.
    modes: std::collections::BTreeMap<crate::ModeKey, crate::ChoiceKey>,
}

impl LaidFor {
    /// What `state` holds of picks and choices.
    fn of(state: &ToolState) -> LaidFor {
        LaidFor { slots: state.slots.clone(), modes: state.modes.clone() }
    }
}

/// Works the stage out again; answers the effects of the change (a preview job, a view, an Apply of an action tool).
pub(super) fn refresh(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let counter = &host.numbers;
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    held.state.origin = held.origin.clone();
    let derived = tool.derive(&held.state, &view.read());
    usual::put_derived_defaults(spec, &mut held.state, &derived);
    // every number a tool put in a field reads in the decimals of the settings. Reported behaviour: the fields a tool
    // filled read three and four decimals and more, past the setting of the decimals
    super::shown::numbers_as_shown(held, view);
    let mut effects = borrowed(held, derived.borrows);
    effects.extend(said_first(held, &derived));
    // A CHOICE IN FORCE THAT BECAME DIMMED falls back to its group's default: the extent of an extrusion stayed through
    // everything once the operation was switched back from cutting to adding, and the addition was built through the
    // body's box
    fall_back_dimmed(spec, &mut held.state, &derived.unavailable);
    let laid = held_at_press(spec, held);
    let stood = held.derived.handles.clone();
    let same_picks = held.laid_for == LaidFor::of(&held.state);
    held.derived = derived;
    stand_as(&mut held.derived.handles, &laid);
    keyboard_to_box(held);
    let draft = tool.request(&held.state, &view.read());
    // A FIELD TYPED THAT DOES NOT READ LEAVES EACH HANDLE WHERE THE LAST NUMBER READ PUT IT, while the picks and the
    // choices stand as they were laid for; a handle laid anew for what was picked since stands where it is laid.
    // Reported behaviour: an X of the gizmo dragged to 40 and "40+" typed, the handles jumped back to the part's place.
    let waits_on_text = matches!(&draft, Draft::Waiting(Wanted::Field(field))
        if held.state.fields.get(field).is_some_and(|entry| entry.input != FieldInput::Empty));
    if waits_on_text && same_picks {
        stand_as(&mut held.derived.handles, &stood);
    } else {
        held.laid_for = LaidFor::of(&held.state);
    }
    let mut settled = None;
    held.stage = match draft {
        Draft::Waiting(wanted) => waiting(spec, &held.state, wanted, view),
        Draft::Ready(product) => {
            let product = with_names(product, spec, &held.state, view);
            let stage = ready(held, view, &product, &mut Asked { effects: &mut effects, counter });
            held.product = Some(product);
            stage
        }
        // a refusal of the whole draft may speak of a number past the range of its field: it stands at that field
        Draft::Refused(refused) => match refused.at {
            InputRef::Whole => own_refusal(spec, &held.state, view),
            InputRef::Slot(_) | InputRef::Field(_) | InputRef::Mode(_) => None,
        }
        .unwrap_or(Stage::Refused { refusal: refused.refusal, at: refused.at }),
        Draft::Settled(phrase) => {
            settled = Some(phrase);
            Stage::Ready { preview: None }
        }
    };
    if let Some(phrase) = settled {
        return settle(host, phrase, effects);
    }
    forget_product(held);
    effects.extend(dropped_gesture(held));
    effects.extend(dropped_view(held));
    if acts_at_once(spec, held) {
        effects.extend(apply(held, counter));
    }
    effects
}

/// The words a tool says once, the first time they stand.
fn said_first(held: &HeldTool, derived: &crate::Derived) -> Option<HostEffect> {
    derived
        .said_once
        .as_ref()
        .filter(|said| held.derived.said_once.as_ref() != Some(*said))
        .map(|said| HostEffect::Say(said.clone()))
}

/// Each choice in force that the tool now dims falls back to its group's default.
fn fall_back_dimmed(spec: &ToolSpec, state: &mut ToolState, unavailable: &[crate::ModeIs]) {
    for dimmed in unavailable {
        if state.choice(&dimmed.group) == Some(&dimmed.choice)
            && let Some(group) = spec.mode(&dimmed.group)
        {
            state.modes.insert(dimmed.group.clone(), group.default.clone());
        }
    }
}

/// The handles of a drag that holds them at the press, taken off the values derived last: they stand there until the
/// release, each handle laid now taking the place it had at the press; none for any other drag.
fn held_at_press(spec: &ToolSpec, held: &mut HeldTool) -> Vec<crate::HandlePlace> {
    let stays = held.dragging.as_ref().is_some_and(|drag| {
        spec.handles.iter().any(|one| one.key == drag.handle && one.held == crate::HandleHeld::StaysAtPress)
    });
    if stays { std::mem::take(&mut held.derived.handles) } else { Vec::new() }
}

/// Each handle of `handles` that stood in `were` - the same handle at the same value - takes its place there; a handle
/// that was not there stands where it is laid now.
fn stand_as(handles: &mut [crate::HandlePlace], were: &[crate::HandlePlace]) {
    for handle in handles {
        if let Some(was) = were.iter().find(|was| was.handle == handle.handle && was.item == handle.item) {
            handle.clone_from(was);
        }
    }
}

/// A stage that is no draft forgets its product and its previews, the arrows of the first legs laid from the preview
/// among them. Reported behaviour: Esc let the edges of a chamfer go, and the arrow of the first leg stayed where the
/// edge was.
fn forget_product(held: &mut HeldTool) {
    if !matches!(held.stage, Stage::Checking { .. } | Stage::Ready { .. }) {
        held.product = None;
        held.previewed = None;
        held.preview = None;
        held.ghost = None;
        held.legs = None;
    }
}

/// Whether an action applies its draft at once: not while the drag of one that lays its draft step by step goes on,
/// which applies once, at the release.
fn acts_at_once(spec: &ToolSpec, held: &HeldTool) -> bool {
    let trailing = spec.preview == PreviewKind::InputsOrTrail && held.in_drag == InDrag::Yes;
    spec.flow == Flow::Action && !trailing && matches!(held.stage, Stage::Checking { .. } | Stage::Ready { .. })
}

/// The box of the tool in hand made anew, by a way chosen that [`crate::Derived::box_anew_on`] names: it comes up
/// again at the next refresh, so the keyboard goes to it as [`crate::Tool::keyboard_at_box`] asks.
pub(super) fn box_anew(held: &mut HeldTool) {
    held.boxed = super::Boxed::Closed;
}

/// THE KEYBOARD GIVEN TO THE BOX as the tool asks ([`crate::Tool::keyboard_at_box`]). [`BoxKeyboard::FirstField`]: each
/// time the box comes up or is made anew ([`box_anew`]), to its first field - the released box of a shape just drawn
/// took the keyboard with its first value selected, so a number typed right after the last click stood in its place
/// (stand `the_life_of_the_box_of_a_rectangle`: 55 typed at once and Enter laid a width of 55).
/// [`BoxKeyboard::FirstFieldOnce`]: once per take and again when the tool goes on after its step, to the first field
/// the box shows - at once where the box stands at the take, after the pick a field waits for (the sizes of a hole at
/// the face clicked); the sheet laid flat to pick its contours on (not the space every command borrows) lets it go, as
/// the released command box stood only over the model and the pick of contours dropped its focus
/// (`enter_contour_pick`).
fn keyboard_to_box(held: &mut HeldTool) {
    let spec = held.tool.spec();
    let now = super::boxed(spec, &held.state, &held.derived);
    let came_up = now == super::Boxed::Open && held.boxed == super::Boxed::Closed;
    held.boxed = now;
    let first = match held.tool.keyboard_at_box() {
        BoxKeyboard::FirstField if came_up || held.first_field == KeyboardOwed::Owed => {
            crate::box_order(spec, &held.state, &held.derived).first().copied()
        }
        BoxKeyboard::Stays | BoxKeyboard::FirstField => None,
        BoxKeyboard::FirstFieldOnce if held.first_field == KeyboardOwed::Paid => None,
        BoxKeyboard::FirstFieldOnce if matches!(held.derived.borrows, Borrows::View(ViewRequest::Flat(_))) => {
            held.first_field = KeyboardOwed::Paid;
            None
        }
        BoxKeyboard::FirstFieldOnce => crate::box_order(spec, &held.state, &held.derived).first().copied(),
    };
    if let Some(field) = first {
        held.keyboard = Keyboard::InField(field.key.clone());
        held.first_field = KeyboardOwed::Paid;
    }
    // THE KEYBOARD STAYS ONLY IN A FIELD THE BOX DRAWS: a field hidden since it took the keyboard, or waiting for its
    // slot, is not drawn, so no widget of it gives the keyboard up, and the frame would hold every Esc for it. Reported
    // behaviour: a dimension clicked off every curve kept the keyboard in its value, not drawn, through every Esc, and
    // the tool stayed in hand.
    if let Keyboard::InField(key) = &held.keyboard
        && !crate::box_order(spec, &held.state, &held.derived).iter().any(|field| field.key == *key)
    {
        held.keyboard = Keyboard::Free;
    }
}

/// A draft the document holds already ([`Draft::Settled`]): its words said in the tone of information, the selection
/// let go, the tool put down, a gesture it laid taken back by the put-down.
fn settle(host: &mut ToolHost, phrase: qymcad_phrase::Phrase, mut effects: Vec<HostEffect>) -> Vec<HostEffect> {
    effects.push(HostEffect::Say(qymcad_notice::Notice { tone: qymcad_phrase::Tone::Info, phrase }));
    effects.extend(super::after::put_down_clearing(host, super::PutDownWhy::Applied));
    effects
}

/// THE GESTURE OF A DRAFT NO LONGER TRIED, dropped: the draft came to wait for a pick (the box of a shape closed by
/// Esc, a click on the sheet that starts the next shape, the tool stepped back), so what the gesture laid is taken back
/// and the document is as it was when the gesture began. A draft that waits for a field emptied or stands refused keeps
/// what the last good value laid, as the released sketch kept the geometry where the last good value left it while a
/// number was erased or half typed.
fn dropped_gesture(held: &mut HeldTool) -> Option<HostEffect> {
    let waits_for_pick = matches!(held.stage, Stage::Waiting { wanted: Wanted::Slot(_) });
    if held.gesturing == Gesturing::Open && waits_for_pick {
        held.gesturing = Gesturing::Closed;
        return Some(HostEffect::Gesture(GestureJob::Cancel));
    }
    None
}

/// THE VIEW OF A DRAFT NO LONGER SHOWN, given back: the section whose plane was let go (clicked again, or by Esc)
/// stops cutting the view, as the released section did (`section_pick_click`: the plane let go, the view whole). A
/// draft that waits for a field emptied keeps the view the last good value laid, as a gesture does.
fn dropped_view(held: &mut HeldTool) -> Option<HostEffect> {
    let waits_for_pick = matches!(held.stage, Stage::Waiting { wanted: Wanted::Slot(_) });
    let shown = held.shown_view.is_some_and(|shown| shown.by == ShownBy::Product);
    if waits_for_pick && shown {
        held.shown_view = None;
        return Some(HostEffect::View(ViewRequest::Restore));
    }
    None
}

/// The view the tool borrows shown or returned: shown when it asks for one it is not shown, returned when it stops
/// asking. A view that is the tool's product is left to the product.
fn borrowed(held: &mut HeldTool, borrows: Borrows) -> Vec<HostEffect> {
    let lent = held.shown_view.filter(|shown| shown.by == ShownBy::Borrowed).map(|shown| shown.request);
    match borrows {
        Borrows::View(request) if lent != Some(request) => {
            held.shown_view = Some(ShownView { request, by: ShownBy::Borrowed });
            vec![HostEffect::View(request)]
        }
        Borrows::Nothing if lent.is_some() => {
            held.shown_view = None;
            vec![HostEffect::View(ViewRequest::LetGo)]
        }
        Borrows::View(_) | Borrows::Nothing => Vec::new(),
    }
}

/// Whether the field of `entry` is given the name `name` itself.
fn gives(entry: &crate::FieldEntry, name: &Ident) -> bool {
    matches!(&entry.name, NameEntry::Typed { text } if text == name.as_str())
}

/// The refusal of a formula in `entry` that reads the name given to its own field; `None` for any other.
fn own_circle(entry: &crate::FieldEntry, view: &HostView<'_>) -> Option<Refusal> {
    let FieldInput::Parsed(input @ ValueInput::Formula(_)) = &entry.input else { return None };
    let Err(ExprError::UnknownName { name }) = view.read().number(input) else { return None };
    gives(entry, &name).then(|| ValueRefusal::Circle { chain: vec![name.clone(), name] }.whole())
}

/// THE STAGE OF A DRAFT THAT WAITS, in the order of the released gate (`trial_refusal` before the wait of a pick): a
/// field shown whose formula the document does not take (a name it does not hold) stands refused at that field before
/// the tool says it waits for a pick, so a wrong formula is seen as it is typed, the first such field in the order of
/// the spec, and so does a formula that reads the name of its own field and a number the person gave past the range of
/// its field; then a field whose text does not read, or whose number of one value of its slot does not read
/// ([`crate::FieldValue::PerItem`]), stands refused with the reason; else the tool waits. A field still to come up (at
/// a slot that holds nothing yet) is not judged, and a name a formula reads that another field of the tool gives is
/// left to the check of the whole draft, which reads the names given with it.
fn waiting(spec: &ToolSpec, state: &ToolState, wanted: Wanted, view: &HostView<'_>) -> Stage {
    let given: Vec<&str> = spec
        .fields
        .iter()
        .filter_map(|field| match &state.entry(&field.key)?.name {
            NameEntry::Typed { text } => Some(text.as_str()),
            NameEntry::None | NameEntry::Kept { .. } | NameEntry::Cleared { .. } => None,
        })
        .collect();
    let up = |field: &&FieldSpec| !crate::waits_for_its_slot(field, state);
    for field in spec.fields.iter().filter(|field| field.shown.holds(state)).filter(up) {
        let Some(entry) = state.entry(&field.key) else { continue };
        if let Some(refusal) = entry_refusal(&Entered { field, entry, given: &given }, view) {
            return Stage::Refused { refusal, at: InputRef::Field(field.key.clone()) };
        }
    }
    if let Wanted::Field(field) = &wanted {
        let own = state.entry(field).into_iter();
        let of_items = state.per_item.iter().filter(|(at, _)| at.field == *field).map(|(_, entry)| entry);
        let unreadable = own.chain(of_items).find_map(|entry| match &entry.input {
            FieldInput::Unreadable(error) => Some(error),
            FieldInput::Empty | FieldInput::Parsed(_) | FieldInput::Words => None,
        });
        if let Some(error) = unreadable {
            let refusal = ValueRefusal::Expr(error.clone()).whole();
            return Stage::Refused { refusal, at: InputRef::Field(field.clone()) };
        }
    }
    Stage::Waiting { wanted }
}

/// A field of a draft that waits, what stands in it, and the names the fields of the tool give.
struct Entered<'e> {
    field: &'e FieldSpec,
    entry: &'e crate::FieldEntry,
    given: &'e [&'e str],
}

/// Why what stands in a field of a draft that waits is refused at once ([`waiting`]); `None` with nothing wrong yet.
/// The number is judged by the spec its field has whatever is chosen: the kind of the record edited may be changed in
/// the draft (a chamfer of a leg and an angle made one of two legs), and only the operation reads the draft whole.
fn entry_refusal(entered: &Entered<'_>, view: &HostView<'_>) -> Option<Refusal> {
    let Entered { field, entry, given } = entered;
    if let Some(refusal) = own_circle(entry, view) {
        return Some(refusal);
    }
    match &entry.input {
        FieldInput::Unreadable(error) => return Some(ValueRefusal::Expr(error.clone()).whole()),
        FieldInput::Parsed(input @ ValueInput::Formula(_)) => match view.read().number(input) {
            // a name another field of the tool gives has no number yet: the check of the whole draft reads it
            Err(ExprError::UnknownName { name }) if given.contains(&name.as_str()) => return None,
            Err(error) => return Some(ValueRefusal::Expr(error).whole()),
            Ok(_) => {}
        },
        FieldInput::Parsed(ValueInput::Literal(_)) | FieldInput::Empty | FieldInput::Words => {}
    }
    let own =
        entry.origin.given_by_person().then(|| usual::field_value_spec(field, None, &crate::Editing::New, &view.doc));
    past_range(own.flatten(), entry, view)
}

/// The refusal of the number in `entry` by the spec `own`; `None` where there is no spec, no number, or it is taken.
fn past_range(own: Option<ValueSpec>, entry: &crate::FieldEntry, view: &HostView<'_>) -> Option<Refusal> {
    let FieldInput::Parsed(input) = &entry.input else { return None };
    judge_own(&own?, input, view).err()
}

/// Where the effects of a refresh go, and the numbering of the jobs asked.
struct Asked<'e> {
    effects: &'e mut Vec<HostEffect>,
    counter: &'e Numbers,
}

/// A refusal of the tool's own operation in the tool's words ([`crate::FrameHooks::restate`]), whether its check, its
/// trial or its Apply refused: the check of a split tries the kernel, and its refusal of a plane crossing no face
/// stood in the kernel's words while the trial's was restated.
pub(super) fn restated(tool: &dyn crate::Tool, refusal: Refusal) -> Refusal {
    tool.hooks().and_then(|hooks| hooks.restate(&refusal)).unwrap_or(refusal)
}

/// The stage of a complete draft.
fn ready(held: &mut HeldTool, view: &HostView<'_>, product: &Product, asked: &mut Asked<'_>) -> Stage {
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    // the document's check, once: a value it already refuses (it reads itself through a chain of names) stands first,
    // before the tool's own refusals, as the released gate put the document's refusal first
    let checked = match product {
        Product::Operation(request) => view.ops.check(request).map(|refusal| {
            let refusal = restated(&*tool, refusal);
            let tool = usual::RefusedTool { spec, state: &held.state, draft: Some(request), doc: &view.doc };
            let at = usual::refusal_place(&tool, &refusal);
            Stage::Refused { refusal, at }
        }),
        Product::Section(_) | Product::View(_) | Product::Clip(_) | Product::Nothing => None,
    };
    if let Some(stage) = reads_itself(checked.as_ref()) {
        return stage;
    }
    if let Some(stage) = own_refusal(spec, &held.state, view) {
        return stage;
    }
    if !fits(spec, product) {
        return Stage::Refused { refusal: said::refusal(&HostSaid::ProductMismatch), at: InputRef::Whole };
    }
    match product {
        Product::Operation(boxed) => operation_stage(held, view, boxed, checked, asked),
        Product::Section(request) => match view.sections.check(request) {
            Some(refusal) => Stage::Refused { refusal, at: InputRef::Whole },
            None => Stage::Ready { preview: None },
        },
        Product::View(request) => view_stage(held, *request, asked),
        Product::Clip(request) => match qymcad_ops::clip_refusal(&view.doc, request) {
            Some(refusal) => Stage::Refused { refusal, at: InputRef::Whole },
            None => Stage::Ready { preview: None },
        },
        Product::Nothing => Stage::Ready { preview: None },
    }
}

/// The refusal of a value that reads itself through a chain of names, which stands first, before the tool's own
/// refusals, as the released gate put the document's refusal first.
fn reads_itself(checked: Option<&Stage>) -> Option<Stage> {
    if let Some(stage @ Stage::Refused { refusal, .. }) = checked
        && matches!(refusal.cause, RefusalCode::Value(ValueRefusal::Circle { .. }))
    {
        return Some(stage.clone());
    }
    None
}

/// The stage of the draft of an operation: its check, its input marks alone, or a preview asked of what is shown.
fn operation_stage(
    held: &mut HeldTool,
    view: &HostView<'_>,
    request: &OpRequest,
    checked: Option<Stage>,
    asked: &mut Asked<'_>,
) -> Stage {
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    if let Some(stage) = checked {
        // the check refuses from the memory of the trial the preview of this very draft runs: the stage waits for
        // that answer, which brings the refusal and the ghost of a rounding with it. Reported behaviour: a rounding
        // of R12 refused shows no ghost - its answer comes to a stage already refused and is dropped as stale.
        if matches!(held.stage, Stage::Checking { .. }) && held.previewed.as_ref() == Some(request) {
            return held.stage.clone();
        }
        return stage;
    }
    if marks_only(spec, held.in_drag) {
        return Stage::Ready { preview: None };
    }
    let Some(shown) = shown_request(held, request, view) else { return Stage::Ready { preview: None } };
    ask_preview(held, spec, shown, asked)
}

/// Whether the preview of the draft is its input marks alone.
fn marks_only(spec: &ToolSpec, in_drag: InDrag) -> bool {
    match spec.preview {
        PreviewKind::InputsOnly => true,
        PreviewKind::InputsOrTrail => in_drag == InDrag::No,
        PreviewKind::OfOperation | PreviewKind::Trial | PreviewKind::Gesture => false,
    }
}

/// The request shown for the draft: the draft, or a request shown in its place, checked as the draft is; `None` for
/// one refused, which shows nothing and leaves the draft to Enter.
fn shown_request(held: &mut HeldTool, request: &OpRequest, view: &HostView<'_>) -> Option<OpRequest> {
    match &held.derived.previews {
        Previews::Draft => Some(request.clone()),
        Previews::Request(other) if view.ops.check(other).is_none() => Some((**other).clone()),
        Previews::Request(_) => {
            held.previewed = None;
            held.preview = None;
            held.ghost = None;
            None
        }
    }
}

/// The preview of `shown` asked, a gesture for a draft laid in the document; the stage kept when it is the one shown
/// already.
fn ask_preview(held: &mut HeldTool, spec: &ToolSpec, shown: OpRequest, asked: &mut Asked<'_>) -> Stage {
    let same = held.previewed.as_ref() == Some(&shown);
    if same && matches!(held.stage, Stage::Checking { .. } | Stage::Ready { .. }) {
        return held.stage.clone();
    }
    let ticket = PreviewTicket { number: asked.counter.next().number() };
    let job = PreviewJob { ticket, request: shown.clone() };
    asked.effects.push(if matches!(spec.preview, PreviewKind::Gesture | PreviewKind::InputsOrTrail) {
        // the draft laid in the document: the gesture begins with the first, moves on with every later one
        let step = match held.gesturing {
            Gesturing::Closed => GestureStage::Begins,
            Gesturing::Open => GestureStage::Moves,
        };
        held.gesturing = Gesturing::Open;
        HostEffect::Gesture(GestureJob::Show(GestureShow { job, step }))
    } else {
        HostEffect::Preview(job)
    });
    held.previewed = Some(shown);
    // the last preview stands while the new one is worked out, as the released tool kept its last answer: cleared on
    // every job, the body of an extrusion blinked out at every key typed into its field. An answer to an older job is
    // dropped by its ticket, and a refusal clears it
    Stage::Checking { ticket }
}

/// The stage of the draft of a view: the view shown, once.
fn view_stage(held: &mut HeldTool, request: ViewRequest, asked: &mut Asked<'_>) -> Stage {
    let shown = ShownView { request, by: ShownBy::Product };
    if held.shown_view != Some(shown) {
        asked.effects.push(HostEffect::View(request));
        held.shown_view = Some(shown);
    }
    Stage::Ready { preview: None }
}

/// Whether a draft makes what the tool's spec says it makes, one of its kinds for a spec of several; a draft that
/// does not is a fault of the tool, refused rather than applied.
fn fits(spec: &ToolSpec, product: &Product) -> bool {
    spec.product.each().iter().any(|kind| match (kind, product) {
        (ProductKind::Operation(kind), Product::Operation(request)) => OpKind::of(request) == *kind,
        (ProductKind::Section(op), Product::Section(request)) => request.op == *op && request.bench == spec.id.bench,
        (ProductKind::View, Product::View(_))
        | (ProductKind::Clip, Product::Clip(_))
        | (ProductKind::Nothing, Product::Nothing) => true,
        (
            ProductKind::Operation(_)
            | ProductKind::Section(_)
            | ProductKind::View
            | ProductKind::Clip
            | ProductKind::Nothing
            | ProductKind::Several(_),
            Product::Operation(_) | Product::Section(_) | Product::View(_) | Product::Clip(_) | Product::Nothing,
        ) => false,
    })
}

/// A refusal the tool's own fields give before the operation is asked: a name that does not read as a name, a number
/// of a field of the tool's own outside its spec, a step of a placement that does not read as a number (the tool turns
/// it into a number of the placement, so its text never reaches the request), a count the person gave past the most a
/// person gives, whatever more the record holds, a formula that reads the name of its own field. The other fields the
/// operation stores, and the names given with them (taken, closing a circle), are judged by the operation alone: the
/// names travel inside its request.
fn own_refusal(spec: &ToolSpec, state: &ToolState, view: &HostView<'_>) -> Option<Stage> {
    for field in spec.fields.iter().filter(|f| f.shown.holds(state)) {
        let Some(entry) = state.entry(&field.key) else { continue };
        let at = || InputRef::Field(field.key.clone());
        if let NameEntry::Typed { text } = &entry.name
            && let Err(error) = Ident::new(text)
        {
            let refusal = ValueRefusal::BadName(error).whole();
            return Some(Stage::Refused { refusal, at: at() });
        }
        // the operation reads the name before it is given and finds it nowhere: it says no such name, at no field
        if let Some(refusal) = own_circle(entry, view) {
            return Some(Stage::Refused { refusal, at: at() });
        }
        let judged_here = matches!(field.value, FieldValue::Own(_) | FieldValue::Op(OpField::Placement(_)));
        let own = if judged_here {
            usual::field_value_spec(field, None, &state.editing, &view.doc)
        } else if entry.origin.given_by_person() {
            usual::typed_bound(field, &state.editing, view.doc)
        } else {
            None
        };
        if let Some(refusal) = past_range(own, entry, view) {
            return Some(Stage::Refused { refusal, at: at() });
        }
    }
    None
}

/// The draft with the names typed with the values of its fields: a request of the document carries them
/// ([`OpRequest::Named`]), so the operation checks them with its own check and gives them in its own edit, one undo
/// step with the values. A name of a value the tool edits goes to its key; a name of a value the request makes goes
/// to its field, found among the records made - to the first of them, or, for a field whose one value lays several
/// numbers ([`NameReach::EveryLaid`]), to the first with every other reading it. A name that does not read is the
/// tool's own refusal and is not sent; a name of a field of the tool's own has no value of the document to go to.
///
/// A draft the tool named itself is left as it is: a tool whose request makes several records holding one number
/// (both connectors of a new joint) names each by its place among them, which the fields alone cannot tell, and a
/// second wrap would give every name again, the second end's name to the first end's number, where it is refused as
/// taken.
fn with_names(product: Product, spec: &ToolSpec, state: &ToolState, view: &HostView<'_>) -> Product {
    let Product::Operation(request) = product else { return product };
    if matches!(*request, OpRequest::Named(_)) {
        return Product::Operation(request);
    }
    let names: Vec<ValueName> = spec
        .fields
        .iter()
        .filter(|field| field.shown.holds(state))
        .filter_map(|field| {
            let op = field.value.op()?;
            let NameEntry::Typed { text } = &state.entry(&field.key)?.name else { return None };
            let name = Ident::new(text).ok()?;
            let made = match field.naming {
                Naming::Nameable(NameReach::EveryLaid) => NamedValue::Laid(op.value_field()),
                Naming::Nameable(NameReach::Number) | Naming::Plain => {
                    NamedValue::Made(MadeNumber::first(op.value_field()))
                }
            };
            let value = usual::value_key(op, &state.editing, &view.doc).map_or(made, NamedValue::Stored);
            Some(ValueName { at: InputSlot { code: field.key.code().clone() }, value, name })
        })
        .collect();
    let taken: Vec<NameTaken> = spec
        .fields
        .iter()
        .filter(|field| field.shown.holds(state))
        .filter_map(|field| {
            let NameEntry::Cleared { name } = &state.entry(&field.key)?.name else { return None };
            Some(NameTaken { at: InputSlot { code: field.key.code().clone() }, name: name.clone() })
        })
        .collect();
    if names.is_empty() && taken.is_empty() {
        return Product::Operation(request);
    }
    Product::Operation(Box::new(OpRequest::Named(NamedRequest { request, names, taken })))
}

/// A number of a field of the tool's own judged by its spec over the document's names ([`ValueInput::judged`]).
fn judge_own(spec: &ValueSpec, input: &ValueInput, view: &HostView<'_>) -> Result<f64, Refusal> {
    input.judged(spec, view.read().evaluation).map_err(ValueRefusal::whole)
}

/// Hands the draft of the tool in hand to the session: one request, one undo step. A tool whose draft makes no change
/// of the document has nothing to hand.
pub(super) fn apply(held: &mut HeldTool, counter: &Numbers) -> Vec<HostEffect> {
    let request = match &held.product {
        Some(Product::Operation(request)) => ApplyRequest::Operation((**request).clone()),
        Some(Product::Section(request)) => ApplyRequest::Section(request.clone()),
        Some(Product::View(_) | Product::Clip(_) | Product::Nothing) | None => return Vec::new(),
    };
    let ticket = ApplyTicket { number: counter.next().number() };
    held.stage = Stage::Applying { ticket };
    let job = ApplyJob { ticket, request };
    // a draft laid in the document through a gesture is applied by finishing that gesture: one undo step from where
    // it began
    match held.gesturing {
        Gesturing::Open => {
            held.gesturing = Gesturing::Closed;
            vec![HostEffect::Gesture(GestureJob::Finish(job))]
        }
        Gesturing::Closed => vec![HostEffect::Apply(job)],
    }
}
