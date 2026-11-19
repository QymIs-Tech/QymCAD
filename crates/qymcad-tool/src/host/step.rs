//! One event of the tool in hand: the transition of the stage machine. Every row of the contract table
//! (stage x event -> stage + effects) is decided here.

use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone};
use qymcad_threads::{Heard, heard};

use super::{
    ApplyAnswer, ApplyOutcome, Chain, FieldNamed, FieldTyped, HeldTool, HostEffect, HostView, ItemTyped, Keyboard,
    PreviewAnswer, PutDownWhy, Stage, TabWay, ToolEvent, ToolHost, after, cancel, choice, described, follow, given,
    handle, refresh, take, wanted_notice,
};
use crate::said::{self, HostSaid};
use crate::{
    Back, Drawing, FieldEntry, FieldOrigin, FieldValue, Finish, Flow, Gesture, HitAnswer, InputRef, ItemField, Lays,
    NameEntry, PerItemField, Pick, Product, SlotKey, SlotPut, Takes, Wanted, usual,
};

mod typed;

use typed::{named_in, typed_at, typed_in};

/// One event.
pub(super) fn step(host: &mut ToolHost, event: ToolEvent, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if let Stage::Applying { .. } = held.stage {
        return applying(host, event, view);
    }
    if !matches!(event, ToolEvent::Hover(_) | ToolEvent::DragStep(_) | ToolEvent::Frame(_) | ToolEvent::OfferSaid(_)) {
        held.told.clear();
    }
    match event {
        ToolEvent::Pick(pick) => clicked(host, &marked(pick, Gesture::Click), view, Completes::ByFlow),
        ToolEvent::DragBegin(pick) => clicked(host, &marked(pick, Gesture::DragBegin), view, Completes::ByFlow),
        ToolEvent::DragEnd(pick) => clicked(host, &marked(pick, Gesture::DragEnd), view, Completes::Always),
        ToolEvent::DoubleClick(_) => double_click(host, view),
        // A click on nothing is no fault: the tool says its own words for it where it has some (the sketch tool asks for
        // a plane), else nothing. Reported behaviour: after a click on the empty view the status line said in red that
        // the tool did not take what was clicked, and kept saying it while the pointer stood still.
        ToolEvent::Missed => {
            let own = held.tool.hooks().and_then(|hooks| hooks.missed(&held.state));
            held.told = own.iter().map(|refusal| Notice::of(refusal)).collect();
            Vec::new()
        }
        ToolEvent::MissedBeside(hit) => {
            let own = held
                .tool
                .hooks()
                .and_then(|hooks| hooks.beside(&held.state, &hit).or_else(|| hooks.missed(&held.state)));
            held.told = own.iter().map(|refusal| Notice::of(refusal)).collect();
            Vec::new()
        }
        ToolEvent::Hover(pick) => follow::followed(host, &marked(pick, Gesture::Rest), view),
        ToolEvent::DragStep(pick) => follow::followed(host, &marked(pick, Gesture::DragStep), view),
        ToolEvent::Frame(tick) => follow::frame(host, tick, view),
        ToolEvent::OfferSaid(typed) => given::offer_said(host, typed, view),
        ToolEvent::FileChosen(chosen) => given::file_chosen(host, chosen, view),
        ToolEvent::Typed(typed) => typed_in(host, typed, view),
        ToolEvent::TypedAt(typed) => typed_at(host, typed, view),
        ToolEvent::Focused(field) => {
            if held.tool.spec().field(&field).is_some() {
                held.keyboard = Keyboard::InField(field);
            }
            Vec::new()
        }
        ToolEvent::LeftField(field) => {
            if held.keyboard == Keyboard::InField(field) {
                held.keyboard = Keyboard::Free;
            }
            Vec::new()
        }
        ToolEvent::Named(named) => named_in(host, named, view),
        ToolEvent::Chose(mode) => choice::chose(host, &mode, view),
        ToolEvent::Switched(switch) => choice::switched(host, &switch, view),
        ToolEvent::Pressed(press) => choice::pressed(host, &press, view),
        ToolEvent::ResetSlot(slot) => super::items::reset(host, &slot, view),
        ToolEvent::Item(item) => super::items::pressed(host, &item, view),
        ToolEvent::Described(fill) => described::filled(host, fill, view),
        ToolEvent::HandleMoved(moved) => handle::moved(host, &moved, view),
        ToolEvent::HandleClicked(handle) => match held.tool.handle_clicked(&held.state, &handle) {
            Some(next) => {
                held.state = next;
                refresh::refresh(host, view)
            }
            None => Vec::new(),
        },
        ToolEvent::HandleReleased(_) => {
            held.dragging = None;
            // handles held at the press come to where the drag put what they move
            if held.tool.spec().flow == Flow::Drag { enter(host, view) } else { refresh::refresh(host, view) }
        }
        ToolEvent::Enter | ToolEvent::ApplyButton => enter(host, view),
        ToolEvent::Esc => esc(host, view),
        ToolEvent::Tab(way) => {
            tab(held, way);
            Vec::new()
        }
        ToolEvent::Folded(fold) => {
            fold_section(held, fold);
            Vec::new()
        }
        ToolEvent::CancelButton => cancel::pressed(host, view),
        ToolEvent::Undo => take::fresh_again(host, view),
        ToolEvent::CloseButton => take::put_down(host, PutDownWhy::Closed),
        ToolEvent::Previewed(answer) => previewed(held, answer),
        ToolEvent::Applied(_) => Vec::new(),
    }
}

/// An event while the request is with the session: only its answer and the pointer count; anything else is said to
/// wait.
fn applying(host: &mut ToolHost, event: ToolEvent, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    match event {
        ToolEvent::Applied(answer) => applied(host, answer, view),
        ToolEvent::Hover(pick) => {
            follow::ghost_only(held, &marked(pick, Gesture::Rest), view);
            Vec::new()
        }
        ToolEvent::DragStep(pick) => {
            follow::ghost_only(held, &marked(pick, Gesture::DragStep), view);
            Vec::new()
        }
        ToolEvent::Frame(tick) => {
            if let Some(pick) = follow::frame_pick(held, tick) {
                follow::ghost_only(held, &pick, view);
            }
            Vec::new()
        }
        // The frame says an offer again on a later frame: nothing of it is lost by waiting.
        ToolEvent::Previewed(_) | ToolEvent::Focused(_) | ToolEvent::LeftField(_) | ToolEvent::OfferSaid(_) => {
            Vec::new()
        }
        // a fold is of the box alone: the request with the session does not change by it
        ToolEvent::Folded(fold) => {
            fold_section(held, fold);
            Vec::new()
        }
        // The double click of a drawing comes while the step of its second click is with the session: the chain ends
        // when that step lands.
        ToolEvent::DoubleClick(_) if on_double_click(held) == OnDoubleClick::EndsChain => {
            held.chain = Chain::Ends;
            Vec::new()
        }
        ToolEvent::Pick(_)
        | ToolEvent::DoubleClick(_)
        | ToolEvent::Missed
        | ToolEvent::MissedBeside(_)
        | ToolEvent::DragBegin(_)
        | ToolEvent::DragEnd(_)
        | ToolEvent::TypedAt(_)
        | ToolEvent::Typed(_)
        | ToolEvent::Named(_)
        | ToolEvent::FileChosen(_)
        | ToolEvent::Chose(_)
        | ToolEvent::Switched(_)
        | ToolEvent::Pressed(_)
        | ToolEvent::ResetSlot(_)
        | ToolEvent::Item(_)
        | ToolEvent::Described(_)
        | ToolEvent::HandleMoved(_)
        | ToolEvent::HandleReleased(_)
        | ToolEvent::HandleClicked(_)
        | ToolEvent::Enter
        | ToolEvent::Esc
        | ToolEvent::Undo
        | ToolEvent::Tab(_)
        | ToolEvent::ApplyButton
        | ToolEvent::CancelButton
        | ToolEvent::CloseButton => {
            held.told = vec![said::notice(&HostSaid::Applying)];
            Vec::new()
        }
    }
}

/// The pick of an event, marked with the gesture the event is: the host marks it, so the gesture a tool reads always
/// agrees with the event that carried the pick.
fn marked(pick: Pick, gesture: Gesture) -> Pick {
    Pick { gesture, ..pick }
}

/// Says that an event named a key the tool does not declare.
pub(super) fn unknown(held: &mut HeldTool, key: &str) -> Vec<HostEffect> {
    held.told = vec![said::notice(&HostSaid::UnknownKey { key: key.to_owned() })];
    Vec::new()
}

/// Whether a click that completes the draft of the tool in hand applies it, as its flow says: a drawing laid shape by
/// shape (a segment of a chain), or laid on the last click or the placing click of its shape; a drawing laid once at
/// its finish by a double click or Enter (a spline) waits for it, and a tool that does not draw waits for Enter.
fn applies_on_click(held: &HeldTool) -> bool {
    match held.tool.spec().flow {
        Flow::Drawing(Drawing { lays: Lays::EachShape, finish: _ }) => true,
        Flow::Drawing(Drawing { lays: Lays::AtFinish, finish }) => matches!(finish, Finish::LastClick | Finish::Placed),
        Flow::Command | Flow::Action | Flow::Drag => false,
    }
}

/// What a double click does to the tool in hand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnDoubleClick {
    /// It applies the drawing: a drawing laid once, when a double click finishes it (a spline).
    Applies,
    /// It ends the drawing chain: every other drawing (a chain of lines laid segment by segment).
    EndsChain,
    /// Nothing more than its click: the tool does not draw.
    Nothing,
}

/// What a double click does to the tool in hand, as its flow says.
fn on_double_click(held: &HeldTool) -> OnDoubleClick {
    match held.tool.spec().flow {
        Flow::Drawing(Drawing { lays: Lays::AtFinish, finish: Finish::DoubleClick }) => OnDoubleClick::Applies,
        Flow::Drawing(_) => OnDoubleClick::EndsChain,
        Flow::Command | Flow::Action | Flow::Drag => OnDoubleClick::Nothing,
    }
}

/// When a click applies the draft it completes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Completes {
    /// As the flow says: a drawing that lays on its last click applies it; any other tool waits for Enter.
    ByFlow,
    /// Always: the release of a drag, one undo step for the drag.
    Always,
}

/// Whether a pick changed the state of the tool.
#[derive(Clone, PartialEq)]
enum Took {
    /// It did.
    Changed,
    /// It did, and it finishes the tool there ([`HitAnswer::Finish`]).
    Finished,
    /// It was refused or meant nothing to the tool.
    Nothing,
    /// The tool handed it over to the tool that made what it landed on ([`HitAnswer::HandOver`]).
    HandedOver(Box<crate::HandOver>),
    /// It took nothing, and these words of information are said (a [`HitAnswer::Refuse`] in the tone of information).
    Informed(Notice),
}

/// The effects of a hand-over: the record reopened by its own tool, then the words of what to type there. The record
/// is reopened as a double click on it reopens it: the person took the tool that handed it over, not the tool of the
/// record, so Enter or Esc on its box lets that tool go rather than leave it in hand to draw anew.
fn handed_over(over: crate::HandOver) -> Vec<HostEffect> {
    let origin = crate::Origin::DoubleClick;
    vec![HostEffect::Reopen(super::Reopening { target: over.target, origin }), HostEffect::Say(over.said)]
}

/// What a click took, for whether it owes the keyboard to the box: the values of the slots and the entries of the
/// fields.
#[derive(PartialEq)]
struct Taken {
    /// What the slots hold.
    slots: std::collections::BTreeMap<SlotKey, crate::SlotFill>,
    /// What the fields hold.
    fields: std::collections::BTreeMap<crate::FieldKey, FieldEntry>,
}

impl Taken {
    fn of(state: &crate::ToolState) -> Taken {
        Taken { slots: state.slots.clone(), fields: state.fields.clone() }
    }
}

/// A click, a press or a release: the pick taken, then the draft applied when the click completes it - a drawing
/// that lays on its last click (no Enter), a pick the tool says finishes it, the release of a drag whatever the
/// release took (one step for the drag).
fn clicked(host: &mut ToolHost, pick: &Pick, view: &HostView<'_>, completes: Completes) -> Vec<HostEffect> {
    if let Some(held) = host.held.as_mut() {
        held.in_drag = held.in_drag.after(pick.gesture);
    }
    let picks_before = host.held.as_ref().map(|held| Taken::of(&held.state));
    let took = take_pick(host, pick, view);
    // A PICK TAKEN GIVES THE KEYBOARD BACK TO THE BOX: the click in the view took it from the field, and the next number
    // is typed there. Reported behaviour: an extrusion's contour picked, the size could not be typed - no caret in the
    // field.
    // a drawing is left out: its box comes up when its shape is laid, and each click of it is a corner, not a pick; a
    // click that changes neither a pick nor a field (a tool marking itself clicked) leaves the keyboard where it is
    // typing, one that fills the fields (a datum point at a vertex) brings it
    let picks_changed = host.held.as_ref().map(|held| Taken::of(&held.state)) != picks_before;
    if took == Took::Changed
        && picks_changed
        && let Some(held) = host.held.as_mut()
        && held.tool.keyboard_at_box() != crate::BoxKeyboard::Stays
        && !matches!(held.tool.spec().flow, Flow::Drawing(_))
    {
        held.first_field = super::KeyboardOwed::Owed;
    }
    let mut effects = match &took {
        Took::Changed | Took::Finished => refresh::refresh(host, view),
        Took::Nothing => Vec::new(),
        Took::HandedOver(over) => return handed_over((**over).clone()),
        Took::Informed(notice) => return vec![HostEffect::Say(notice.clone())],
    };
    let counter = &host.numbers;
    let Some(held) = host.held.as_mut() else {
        return effects;
    };
    let finishes = completes == Completes::Always || took == Took::Finished;
    // a pick that finishes a box of a shape left untouched closes it as Enter does, nothing laid
    if took == Took::Finished && box_left_untouched(held) {
        effects.extend(leave_box(host, view));
        return effects;
    }
    let applies = finishes || (took == Took::Changed && applies_on_click(held));
    let ready = lets_apply(held);
    let applying = effects.iter().any(steps_the_tool);
    if applies && ready && !applying {
        // A draft that changes no document (a view, a copy put on the clipboard) is done as Enter does it.
        if matches!(held.product, Some(Product::View(_) | Product::Clip(_))) {
            effects.extend(enter(host, view));
        } else {
            effects.extend(refresh::apply(held, counter));
        }
    } else if finishes {
        // A drag let go, or a finishing pick, on a draft that cannot apply says why, as Enter does: it is never
        // silently lost.
        if held.told.is_empty() {
            match &held.stage {
                Stage::Waiting { wanted } => {
                    held.told = vec![wanted_notice(wanted, held.tool.spec(), &held.state, &held.derived)];
                }
                Stage::Refused { refusal, at } => {
                    held.told = vec![refusal_told(held.tool.spec(), &held.derived, refusal, at)];
                }
                Stage::Checking { .. } | Stage::Ready { .. } | Stage::Applying { .. } => {}
            }
        }
        // A drag tool has nothing to wait for once its drag is let go: it is put down, and why it laid nothing is said
        // on the board, so the next press of the view is not taken by a tool the person never chose.
        if completes == Completes::Always && held.tool.spec().flow == Flow::Drag {
            let told = std::mem::take(&mut held.told);
            effects.extend(told.into_iter().map(HostEffect::Say));
            effects.extend(take::put_down(host, PutDownWhy::Cancelled));
        }
    }
    effects
}

/// Whether an effect hands a request to the session as the step of the tool: an Apply, or the finish of the gesture a
/// draft was laid in.
fn steps_the_tool(effect: &HostEffect) -> bool {
    matches!(effect, HostEffect::Apply(_) | HostEffect::Gesture(super::GestureJob::Finish(_)))
}

/// The second click of a double click: a drawing laid once when a double click finishes it applies; any other
/// drawing ends its chain and starts again, fresh; a tool that does not draw takes nothing more.
fn double_click(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_ref() else {
        return Vec::new();
    };
    match on_double_click(held) {
        OnDoubleClick::Applies => enter(host, view),
        OnDoubleClick::EndsChain => take::fresh_again(host, view),
        OnDoubleClick::Nothing => Vec::new(),
    }
}

/// A click: the tool's answer put into its state, the stage worked out again when it changed.
pub(super) fn picked(host: &mut ToolHost, pick: &Pick, view: &HostView<'_>) -> Vec<HostEffect> {
    match take_pick(host, pick, view) {
        Took::Changed | Took::Finished => refresh::refresh(host, view),
        Took::Nothing => Vec::new(),
        Took::HandedOver(over) => handed_over(*over),
        Took::Informed(notice) => vec![HostEffect::Say(notice)],
    }
}

/// The tool's answer to a pick put into its state.
fn take_pick(host: &mut ToolHost, pick: &Pick, view: &HostView<'_>) -> Took {
    let Some(held) = host.held.as_mut() else {
        return Took::Nothing;
    };
    if let Stage::Refused { at: InputRef::Field(_), .. } = held.stage
        && super::boxed(held.tool.spec(), &held.state, &held.derived) == super::Boxed::Open
        && let Some(refusal) = held.tool.click_over_refused_box()
    {
        held.told = vec![Notice::of(&refusal)];
        return Took::Nothing;
    }
    let put = match held.tool.hit(&held.state, pick, &view.read()) {
        HitAnswer::Fill(put) => put_value(held, put, Put::Fill),
        HitAnswer::Toggle(put) => put_value(held, put, Put::Toggle),
        HitAnswer::Replace(state) => {
            held.state = *state;
            Ok(())
        }
        HitAnswer::Finish(state) => {
            held.state = *state;
            return Took::Finished;
        }
        // a refusal in the tone of information takes nothing and is said on the status line
        HitAnswer::Refuse(refusal) if Notice::of(&refusal).tone == Tone::Info => {
            return Took::Informed(Notice::of(&refusal));
        }
        HitAnswer::Refuse(refusal) => {
            held.told = vec![Notice::of(&refusal)];
            return Took::Nothing;
        }
        HitAnswer::HandOver(over) => return Took::HandedOver(over),
        HitAnswer::Pass => return Took::Nothing,
    };
    match put {
        Ok(()) => Took::Changed,
        Err(cause) => {
            held.told = vec![said::notice(&cause)];
            Took::Nothing
        }
    }
}

/// How a value goes into a slot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Put {
    /// Into the slot: replacing for a slot of one, added for a slot of more.
    Fill,
    /// Out when held, in when not.
    Toggle,
}

/// Puts a value into a slot by the slot's count.
fn put_value(held: &mut HeldTool, put: SlotPut, how: Put) -> Result<(), HostSaid> {
    let Some(slot) = held.tool.spec().slot(&put.slot) else {
        return Err(HostSaid::UnknownKey { key: put.slot.as_str().to_owned() });
    };
    let takes = slot.takes;
    let key = put.slot.clone();
    let values = &mut held.state.slots.entry(put.slot).or_default().values;
    if let Some(at) = values.iter().position(|v| *v == put.value) {
        if how == Put::Toggle {
            values.remove(at);
            drop_item(held, &key, Some(at));
        }
        return Ok(());
    }
    let full = |most: u32, held: usize| held >= usize::try_from(most).unwrap_or(usize::MAX);
    match takes {
        Takes::One => {
            *values = vec![put.value];
            drop_item(held, &key, None);
        }
        Takes::Many { max: Some(most) } | Takes::Exactly { count: most } if full(most, values.len()) => {
            return Err(HostSaid::SlotFull { count: values.len() });
        }
        Takes::Many { .. } | Takes::Exactly { .. } => values.push(put.value),
    }
    Ok(())
}

/// The fields of the values of a slot follow their values: the value at `at` taken out takes its own numbers with it
/// and the values after it keep theirs; with no place given every value of the slot gives its own numbers up.
pub(super) fn drop_item(held: &mut HeldTool, slot: &SlotKey, at: Option<usize>) {
    let fields: Vec<_> = held
        .tool
        .spec()
        .fields
        .iter()
        .filter(|f| matches!(&f.value, FieldValue::PerItem(PerItemField { slot: of, value: _ }) if of == slot))
        .map(|f| f.key.clone())
        .collect();
    let gone = at.and_then(|at| u32::try_from(at).ok());
    let kept = std::mem::take(&mut held.state.per_item);
    for (key, entry) in kept {
        if !fields.contains(&key.field) {
            held.state.per_item.insert(key, entry);
            continue;
        }
        match gone {
            Some(gone) if key.item > gone => {
                held.state.per_item.insert(ItemField { field: key.field, item: key.item - 1 }, entry);
            }
            Some(gone) if key.item < gone => {
                held.state.per_item.insert(key, entry);
            }
            Some(_) | None => {}
        }
    }
}

/// THE WORDS OF A REFUSAL STANDING AT `at` as Enter or a finishing pick says them: at a field, with the caption of
/// the field before them, as the released frame said every refusal of a field before the apply ("Caption: why"), the
/// checks of the operation tried before Enter included; a name refused (taken, no name), with the caption of the name
/// row ("Driver: why"), as the released name row said it. A refusal of the whole draft, a pick or a mode says itself.
fn refusal_told(
    spec: &crate::ToolSpec,
    derived: &crate::Derived,
    refusal: &qymcad_doc::Refusal,
    at: &InputRef,
) -> Notice {
    let said = Notice::of(refusal);
    let of_name = refusal.of_name();
    let caption = match at {
        InputRef::Field(_) if of_name => Some(Phrase::new(qymcad_phrase::key!("sk-driver-label"))),
        InputRef::Field(field) => spec.field(field).map(|field| derived.field_words(field)),
        InputRef::Slot(_) | InputRef::Mode(_) | InputRef::Whole => None,
    };
    match caption {
        Some(caption) => Notice {
            tone: said.tone,
            phrase: Phrase::new(qymcad_phrase::key!("frame-field-refused"))
                .with("field", Arg::Phrase(Box::new(caption)))
                .with("why", Arg::Phrase(Box::new(said.phrase))),
        },
        None => said,
    }
}

/// Enter, or the Apply button: a tool whose Enter is a step of its own moves on ([`crate::Tool::forward`]); a waiting
/// draft says what it waits for in tone Refusal and keeps the tool; a refused one says its refusal again, with the
/// caption of the field it stands at ([`refusal_told`]); a ready one is applied once.
fn enter(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    if host.held.as_ref().is_some_and(box_left_untouched) {
        return leave_box(host, view);
    }
    if let Some(held) = host.held.as_mut()
        && let Some(next) = held.tool.hooks().and_then(|hooks| hooks.forward(&held.state))
    {
        held.state = next;
        return refresh::refresh(host, view);
    }
    let counter = &host.numbers;
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    match &held.stage {
        Stage::Waiting { wanted } => {
            held.told = vec![held.tool.hooks().and_then(|hooks| hooks.short(&held.state, wanted)).map_or_else(
                || wanted_notice(wanted, held.tool.spec(), &held.state, &held.derived),
                |refusal| Notice::of(&refusal),
            )];
            Vec::new()
        }
        Stage::Refused { refusal, at } => {
            held.told = vec![refusal_told(held.tool.spec(), &held.derived, refusal, at)];
            Vec::new()
        }
        Stage::Applying { .. } => Vec::new(),
        Stage::Checking { .. } if !lets_apply(held) => {
            held.told = vec![said::notice(&HostSaid::Checking)];
            Vec::new()
        }
        Stage::Checking { .. } | Stage::Ready { .. } => match &held.product {
            Some(Product::Operation(_) | Product::Section(_)) => refresh::apply(held, counter),
            Some(Product::View(_)) => take::park(host),
            Some(Product::Clip(request)) => {
                let mut effects = vec![HostEffect::Clip(request.clone())];
                effects.extend(take::put_down(host, PutDownWhy::Applied));
                effects
            }
            Some(Product::Nothing) | None => {
                held.told = vec![said::notice(&HostSaid::NothingToApply)];
                Vec::new()
            }
        },
    }
}

/// Whether the draft held may be applied now: it is ready, or its light preview is still being worked out. A tool
/// whose preview is a trial build waits for the body's answer.
///
/// Reported behaviour: a fillet typed past the thickness of the block and entered at once was laid and went red; the
/// released Part answered "checking" until the trial of the value came back.
fn lets_apply(held: &HeldTool) -> bool {
    match held.stage {
        Stage::Ready { .. } => true,
        Stage::Checking { .. } => held.tool.spec().preview != crate::PreviewKind::Trial,
        Stage::Waiting { .. } | Stage::Refused { .. } | Stage::Applying { .. } => false,
    }
}

/// Whether Enter closes the box of a shape a drawing tool laid or reopened with nothing typed in it: the shape is left
/// as it stands, free, and the tool goes on. A size is laid only when it was typed, switched or named; Enter in a box
/// left alone is no refusal and lays no dimension, so a circle drawn does not come with a diameter that over-defines
/// the sketch. A tool of the Part has a standing value in each field instead and applies it.
///
/// So too a record of any other tool reopened for editing whose box waits for a field still holding the value read
/// from the record (a reference dimension reopens with its measured value, which it does not take as a value to lay),
/// where the tool has no pick to step back through: the record is left as it stands, as the released box of a
/// dimension closed at Enter. A field typed in still asks for its value; a reopened feature of the Part, whose picks
/// and modes can change with no field typed, says what it waits for.
/// Reported behaviour: after a dimension was edited, the tool stayed in hand.
fn box_left_untouched(held: &HeldTool) -> bool {
    let spec = held.tool.spec();
    let Stage::Waiting { wanted: Wanted::Field(field) } = &held.stage else {
        return false;
    };
    match spec.flow {
        Flow::Drawing(_) => super::boxed(spec, &held.state, &held.derived) == super::Boxed::Open,
        Flow::Command | Flow::Action | Flow::Drag => {
            held.state.editing.kind() == crate::EditingKind::Existing
                && held.state.entry(field).is_some_and(|entry| entry.origin == FieldOrigin::Reopened)
                && matches!(held.tool.back(&held.state), Back::Nothing)
        }
    }
}

/// The box of the shape closed as the tool's own step back closes it, nothing laid: the tool goes on drawing, or, on a
/// box a double click opened, is put down as an Apply puts it down.
fn leave_box(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    match held.tool.back(&held.state) {
        Back::Replace(state) | Back::Finish(state) => {
            held.state = *state;
            held.keyboard = Keyboard::Free;
            refresh::refresh(host, view)
        }
        Back::Released(_) | Back::Nothing => take::put_down(host, PutDownWhy::Applied),
    }
}

/// Esc: a field holding the keyboard gives it up; else the tool steps back one pick, or finishes where it says Esc
/// finishes it (applied as Enter applies); with nothing left it is put down and the document is as it was when the
/// tool was taken.
pub(super) fn esc(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    // a record reopened for editing is let go at the first Esc, its change not applied: no field to give up first, no
    // picks to step back through one by one. Reported behaviour: Esc had to be pressed many times to get the plain
    // pointer back after a change was opened.
    if held.lets_go_at_esc() {
        return take::put_down(host, PutDownWhy::Cancelled);
    }
    // the gizmo a click on a body took stands on the selection, as the released gizmo was drawn on the thing selected:
    // Esc lets both go at once. Reported behaviour: a part clicked in an assembly, the first Esc put the gizmo down and
    // left the part selected, and Esc had to be pressed again.
    if held.origin == crate::Origin::Grab(crate::GrabBy::Click) && !matches!(held.keyboard, Keyboard::InField(_)) {
        return after::put_down_clearing(host, PutDownWhy::Cancelled);
    }
    if let Keyboard::InField(_) = held.keyboard {
        held.keyboard = Keyboard::Free;
        return Vec::new();
    }
    match held.tool.back(&held.state) {
        Back::Released(slot) => {
            if let Some(fill) = held.state.slots.get_mut(&slot) {
                fill.values.pop();
                let last = fill.values.len();
                if fill.values.is_empty() {
                    held.state.slots.remove(&slot);
                }
                drop_item(held, &slot, Some(last));
            }
        }
        Back::Replace(state) => held.state = *state,
        Back::Finish(state) => {
            held.state = *state;
            let mut effects = refresh::refresh(host, view);
            if !effects.iter().any(steps_the_tool) {
                effects.extend(enter(host, view));
            }
            return effects;
        }
        Back::Nothing => return take::put_down(host, PutDownWhy::Cancelled),
    }
    refresh::refresh(host, view)
}

/// A section of the box folded or opened by its title: a field of it that held the keyboard gives it up, as its field
/// is no longer drawn.
fn fold_section(held: &mut HeldTool, fold: crate::FoldIs) {
    held.state.folds.insert(fold.section, fold.fold);
    if let Keyboard::InField(field) = &held.keyboard {
        let reached = crate::box_order(held.tool.spec(), &held.state, &held.derived).iter().any(|f| f.key == *field);
        if !reached {
            held.keyboard = Keyboard::Free;
        }
    }
}

/// Tab and Shift+Tab: the keyboard goes round the fields of the box in the order a person meets them, the fields of a
/// folded section left out ([`crate::box_order`]).
fn tab(held: &mut HeldTool, way: TabWay) {
    let shown: Vec<_> =
        crate::box_order(held.tool.spec(), &held.state, &held.derived).into_iter().map(|f| f.key.clone()).collect();
    let count = shown.len();
    if count == 0 {
        return;
    }
    let at = match &held.keyboard {
        Keyboard::InField(field) => shown.iter().position(|key| key == field),
        Keyboard::Free => None,
    };
    let next = match (way, at) {
        (TabWay::Forward, Some(at)) => (at + 1) % count,
        (TabWay::Forward, None) => 0,
        (TabWay::Back, Some(at)) => (at + count - 1) % count,
        (TabWay::Back, None) => count - 1,
    };
    if let Some(key) = shown.into_iter().nth(next) {
        held.keyboard = Keyboard::InField(key);
    }
}

/// A preview answered: an answer to an older job is dropped.
fn previewed(held: &mut HeldTool, answer: PreviewAnswer) -> Vec<HostEffect> {
    let awaited = if let Stage::Checking { ticket } = held.stage { Some(ticket) } else { None };
    if heard(awaited.as_ref(), &answer.ticket) == Heard::Stale {
        return Vec::new();
    }
    match answer.preview {
        qymcad_ops::Preview::Refused(refusal) => {
            let refusal = refresh::restated(&*held.tool, refusal);
            let at = usual::refusal_place(held.tool.spec(), &held.state, held.previewed.as_ref(), &refusal);
            held.stage = Stage::Refused { refusal, at };
            held.preview = None;
        }
        qymcad_ops::Preview::Pending => {}
        shown @ (qymcad_ops::Preview::Body(_) | qymcad_ops::Preview::Shown | qymcad_ops::Preview::Nothing) => {
            held.preview = Some(shown);
            held.stage = Stage::Ready { preview: Some(answer.ticket) };
        }
    }
    Vec::new()
}

/// An Apply answered: an answer to another Apply is dropped; a step made says what it came to, the record it made
/// named by the name it took in the step when the tool asks so ([`crate::Derived::said_made`]).
fn applied(host: &mut ToolHost, answer: ApplyAnswer, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let awaited = if let Stage::Applying { ticket } = held.stage { Some(ticket) } else { None };
    if heard(awaited.as_ref(), &answer.ticket) == Heard::Stale {
        return Vec::new();
    }
    // a step its constraints held says so in place of what it came to, judged against the document after the step
    let held_said = held.derived.said_held.as_ref().filter(|h| h.carried.held(&view.doc)).map(|h| h.said.clone());
    match answer.outcome {
        ApplyOutcome::Made(made) => {
            // what the step came to, said once on the status line before the tool goes on or is put down: what it held,
            // else the record it made by the name it took in the step, else the tool's own words
            let named = held.derived.said_made.and_then(|said| {
                let record = made.made.first().copied()?;
                let name = qymcad_doc::display_name(&view.doc, record);
                Some(Notice { tone: Tone::Info, phrase: Phrase::new(said).with("what", Arg::from(name)) })
            });
            let done = held_said.or(named).or_else(|| held.derived.said_done.clone());
            let mut effects: Vec<HostEffect> = done.into_iter().map(HostEffect::SayStep).collect();
            effects.extend(after::after_apply(host, Some(&made), view));
            if let Some(held) = host.held.as_mut() {
                held.own_step = refresh::OwnStep::Laid;
            }
            effects
        }
        ApplyOutcome::Unchanged => {
            // a step held all the way changes nothing: it says it was held, as the released sketch did
            let said = held_said
                .or_else(|| held.derived.said_unchanged.clone())
                .unwrap_or_else(|| said::notice(&HostSaid::NothingChanged));
            let mut effects = vec![HostEffect::Say(said)];
            // Enter keeps what the take made: a joint made at its second click and edited on is applied, and put
            // down, though the editing changed nothing
            if held.derived.takes_back == crate::TakesBack::MadeStep {
                let made: Vec<_> = held.state.editing.record().into_iter().collect();
                effects.extend(after::put_down_selecting(host, made));
                return effects;
            }
            effects.extend(after::after_apply(host, None, view));
            effects
        }
        ApplyOutcome::Refused(refusal) => {
            let refusal = refresh::restated(&*held.tool, refusal);
            // The place of the refusal is read off the request applied, the draft: a request shown in its place is
            // never applied.
            let applied = held.product.as_ref().and_then(Product::request);
            let at = usual::refusal_place(held.tool.spec(), &held.state, applied, &refusal);
            held.stage = Stage::Refused { refusal, at };
            Vec::new()
        }
        ApplyOutcome::Busy => {
            let mut effects = refresh::refresh(host, view);
            if let Some(held) = host.held.as_mut() {
                held.told = vec![said::notice(&HostSaid::SessionBusy)];
            }
            effects.retain(|effect| !steps_the_tool(effect));
            effects
        }
    }
}
