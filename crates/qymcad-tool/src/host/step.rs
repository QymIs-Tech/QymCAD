//! One event of the tool in hand: the transition of the stage machine. Every row of the contract table
//! (stage x event -> stage + effects) is decided here.

use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone};
use qymcad_threads::{Heard, heard};

use super::{
    ApplyAnswer, ApplyOutcome, Chain, FieldNamed, FieldTyped, HandleClick, HeldTool, HostEffect, HostView, ItemTyped,
    Keyboard, PreviewAnswer, PutDownWhy, Stage, TabWay, ToolEvent, ToolHost, after, cancel, choice, described, follow,
    given, handle, refresh, take, wanted_notice,
};
use crate::said::{self, HostSaid};
use crate::{
    Back, Drawing, FieldEntry, FieldKey, FieldOrigin, FieldValue, Finish, Flow, Gesture, HitAnswer, InputRef,
    ItemField, Lays, NameEntry, PerItemField, Pick, Product, SlotKey, SlotPut, Takes, Wanted, usual,
};

mod click;
mod missed;
mod typed;

use click::{clicked, steps_the_tool};
use missed::{forget_told, missed, missed_beside};
pub(super) use typed::value_spec_of;
use typed::{named_in, tracked_to, typed_at, typed_in};

/// One event.
pub(super) fn step(host: &mut ToolHost, event: ToolEvent, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if let Stage::Applying { .. } = held.stage {
        return applying(host, event, view);
    }
    forget_told(held, &event);
    match event {
        ToolEvent::Pick(pick) => clicked(host, &marked(pick, Gesture::Click), view, Completes::ByFlow),
        ToolEvent::DragBegin(pick) => clicked(host, &marked(pick, Gesture::DragBegin), view, Completes::ByFlow),
        ToolEvent::DragEnd(pick) => clicked(host, &marked(pick, Gesture::DragEnd), view, Completes::Always),
        ToolEvent::DoubleClick(_) => double_click(host, view),
        ToolEvent::Missed => missed(held),
        ToolEvent::MissedBeside(hit) => missed_beside(held, &hit),
        ToolEvent::Hover(pick) => follow::followed(host, &marked(pick, Gesture::Rest), view),
        ToolEvent::DragStep(pick) => follow::followed(host, &marked(pick, Gesture::DragStep), view),
        ToolEvent::Frame(tick) => follow::frame(host, tick, view),
        ToolEvent::OfferSaid(typed) => given::offer_said(host, typed, view),
        ToolEvent::FileChosen(chosen) => given::file_chosen(host, chosen, view),
        ToolEvent::Tracked(tracked) => tracked_to(host, tracked, view),
        ToolEvent::Typed(typed) => typed_in(host, typed, view),
        ToolEvent::TypedAt(typed) => typed_at(host, typed, view),
        ToolEvent::Focused(field) => focused(held, field),
        ToolEvent::LeftField(field) => left_field(held, field),
        ToolEvent::Named(named) => named_in(host, named, view),
        ToolEvent::Chose(mode) => choice::chose(host, &mode, view),
        ToolEvent::Switched(switch) => choice::switched(host, &switch, view),
        ToolEvent::Pressed(press) => choice::pressed(host, &press, view),
        ToolEvent::ResetSlot(slot) => super::items::reset(host, &slot, view),
        ToolEvent::Item(item) => super::items::pressed(host, &item, view),
        ToolEvent::Described(fill) => described::filled(host, fill, view),
        ToolEvent::HandleMoved(moved) => handle::moved(host, &moved, view),
        ToolEvent::HandleClicked(click) => handle_clicked(host, &click, view),
        ToolEvent::HandleReleased(_) => handle_released(host, view),
        ToolEvent::ShelfChanged => refresh::refresh(host, view),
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
        ToolEvent::NewSet(slot) => {
            let values = held.state.values(&slot).to_vec();
            held.state.sets.entry(slot).or_default().open_new(&values);
            Vec::new()
        }
        ToolEvent::SetChosen(at) => {
            let values = held.state.values(&at.slot).to_vec();
            held.state.sets.entry(at.slot).or_default().choose(&values, at.set);
            Vec::new()
        }
        ToolEvent::RowPointed(row) => {
            held.pointed_row = row;
            Vec::new()
        }
        ToolEvent::CancelButton => cancel::pressed(host, view),
        ToolEvent::Undo => take::fresh_again(host, view),
        ToolEvent::CloseButton => take::put_down(host, PutDownWhy::Closed),
        ToolEvent::Previewed(answer) => previewed(held, answer, view),
        ToolEvent::Applied(_) => Vec::new(),
    }
}

/// A field takes the keyboard, where the tool has it.
fn focused(held: &mut HeldTool, field: FieldKey) -> Vec<HostEffect> {
    if held.tool.spec().field(&field).is_some() {
        held.keyboard = Keyboard::InField(field);
    }
    Vec::new()
}

/// A field gives the keyboard up, where it held it.
fn left_field(held: &mut HeldTool, field: FieldKey) -> Vec<HostEffect> {
    if held.keyboard == Keyboard::InField(field) {
        held.keyboard = Keyboard::Free;
    }
    Vec::new()
}

/// A handle clicked: the state the tool answers it with, the stage worked out again; nothing where it answers none.
fn handle_clicked(host: &mut ToolHost, click: &HandleClick, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    match held.tool.handle_clicked(&held.state, click) {
        Some(next) => {
            held.state = next;
            refresh::refresh(host, view)
        }
        None => Vec::new(),
    }
}

/// A handle let go: the drag ends; a drag tool applies, any other works its stage out again.
fn handle_released(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    held.dragging = None;
    // handles held at the press come to where the drag put what they move
    if held.tool.spec().flow == Flow::Drag { enter(host, view) } else { refresh::refresh(host, view) }
}

/// An event while the request is with the session: only its answer, the pointer and a cancel count; anything else is
/// said to wait. A request answered at once is never met here: one that is waits for a copy being written, and a cancel
/// lets it go with the tool ([`HostEffect::PutDown`]).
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
        // The frame says an offer again on a later frame, and the shelf is read again once the request lands: nothing
        // is lost by waiting.
        ToolEvent::Previewed(_)
        | ToolEvent::Focused(_)
        | ToolEvent::LeftField(_)
        | ToolEvent::OfferSaid(_)
        | ToolEvent::ShelfChanged => Vec::new(),
        // a fold is of the box alone: the request with the session does not change by it
        ToolEvent::Folded(fold) => {
            fold_section(held, fold);
            Vec::new()
        }
        // a row pointed at is of the view alone
        ToolEvent::RowPointed(row) => {
            held.pointed_row = row;
            Vec::new()
        }
        // The double click of a drawing comes while the step of its second click is with the session: the chain ends
        // when that step lands.
        ToolEvent::DoubleClick(_) if on_double_click(held) == OnDoubleClick::EndsChain => {
            held.chain = Chain::Ends;
            Vec::new()
        }
        ToolEvent::Esc | ToolEvent::Undo | ToolEvent::CancelButton => take::put_down(host, PutDownWhy::Cancelled),
        ToolEvent::CloseButton => take::put_down(host, PutDownWhy::Closed),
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
        | ToolEvent::Tracked(_)
        | ToolEvent::HandleReleased(_)
        | ToolEvent::HandleClicked(_)
        | ToolEvent::NewSet(_)
        | ToolEvent::SetChosen(_)
        | ToolEvent::Enter
        | ToolEvent::Tab(_)
        | ToolEvent::ApplyButton => {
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
    // the set the value goes into, or the set of the value let go: only that set's description lets go
    let current = held.state.current_set(&put.slot);
    let its_set = held.state.sets.get(&put.slot).map_or(current, |sets| sets.set_of(&put.value));
    // the values are taken to change only where they change: a value held again or a slot full keeps the description
    let fill = held.state.slots.entry(put.slot).or_default();
    if let Some(at) = fill.values().iter().position(|v| *v == put.value) {
        if how == Put::Toggle {
            fill.values_in_set_mut(its_set).remove(at);
            drop_item(held, &key, Some(at));
        }
        return Ok(());
    }
    let at_most = |most: u32, held: usize| held >= usize::try_from(most).unwrap_or(usize::MAX);
    match takes {
        Takes::One => {
            *fill.values_mut() = vec![put.value];
            drop_item(held, &key, None);
        }
        Takes::Many { max: Some(most) } | Takes::Exactly { count: most } if at_most(most, fill.values().len()) => {
            return Err(HostSaid::SlotFull { count: fill.values().len() });
        }
        Takes::Many { .. } | Takes::Exactly { .. } => fill.values_in_set_mut(current).push(put.value),
    }
    Ok(())
}

/// The fields of the values of a slot follow their values: the value at `at` taken out takes its own numbers with it
/// and the values after it keep theirs; with no place given every value of the slot gives its own numbers up. A field
/// given per set ([`crate::Grouping::BySet`]) keeps its numbers by set, each value keeping its set
/// ([`crate::SlotSets`]); with no place given the sets go with every number of them.
pub(super) fn drop_item(held: &mut HeldTool, slot: &SlotKey, at: Option<usize>) {
    let mut each: Vec<FieldKey> = Vec::new();
    let mut by_set: Vec<FieldKey> = Vec::new();
    for field in &held.tool.spec().fields {
        if let FieldValue::PerItem(PerItemField { slot: of, value: _, grouping }) = &field.value
            && of == slot
        {
            match grouping {
                crate::Grouping::Each => each.push(field.key.clone()),
                crate::Grouping::BySet => by_set.push(field.key.clone()),
            }
        }
    }
    let gone = at.and_then(|at| u32::try_from(at).ok());
    if gone.is_none() {
        held.state.sets.remove(slot);
    }
    // the value gone is forgotten by its sets: picked again, it goes into the set picked into then
    let values = held.state.values(slot).to_vec();
    if let Some(sets) = held.state.sets.get_mut(slot) {
        sets.forget_gone(&values);
    }
    if gone == Some(0) {
        for field in &each {
            first_moves_into_the_field(&mut held.state, field, values.len());
        }
    }
    let kept = std::mem::take(&mut held.state.per_item);
    for (key, entry) in kept {
        if each.contains(&key.field) {
            match gone {
                Some(gone) if key.item > gone => {
                    held.state.per_item.insert(ItemField { field: key.field, item: key.item - 1 }, entry);
                }
                Some(gone) if key.item < gone => {
                    held.state.per_item.insert(key, entry);
                }
                Some(_) | None => {}
            }
        } else if !by_set.contains(&key.field) || gone.is_some() {
            held.state.per_item.insert(key, entry);
        }
    }
}

/// THE FIELD OF A VALUE TAKEN OUT AT THE FIRST PLACE goes to the value after it: the first value's number lives in
/// the field itself, so the second's own entry (old item 1) moves into the field; every later value of the `left`
/// that read the field, having no entry of its own, is given the field's old entry first, so it keeps its number; the
/// field keeps its name.
/// The shift of the entries after the place taken out is the caller's.
fn first_moves_into_the_field(state: &mut crate::ToolState, field: &FieldKey, left: usize) {
    let Some(second) = state.per_item.remove(&ItemField { field: field.clone(), item: 1 }) else { return };
    let old = state.fields.get(field).cloned();
    if let Some(old) = &old {
        for item in (2_u32..).take(left.saturating_sub(1)) {
            state.per_item.entry(ItemField { field: field.clone(), item }).or_insert_with(|| old.clone());
        }
    }
    // the name of a field is the field's, whichever value it holds
    let name = old.map_or(NameEntry::None, |old| old.name);
    state.fields.insert(field.clone(), second.named(name));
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
        && let Some(next) = held.tool.hooks().and_then(|hooks| hooks.forward(&held.state, &view.read()))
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
            let read = view.read();
            held.told = vec![held.tool.hooks().and_then(|hooks| hooks.short(&held.state, wanted, &read)).map_or_else(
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
            // nothing to apply: said; a tool that declares it may make nothing and is put down after Apply (a move of
            // nothing) is put down as Enter finished it, one that stays after Apply (a measure) stays
            Some(Product::Nothing) | None
                if held.tool.spec().after_apply == crate::AfterApply::PutDown
                    && held.tool.spec().product.each().contains(&crate::ProductKind::Nothing) =>
            {
                let mut effects = vec![HostEffect::Say(said::notice(&HostSaid::NothingToApply))];
                effects.extend(take::put_down(host, PutDownWhy::NothingToApply));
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
        // a record the click on the selection reopened (a Move node under the gizmo) goes with the selection too
        if held.origin.taken_by_click() {
            return after::put_down_clearing(host, PutDownWhy::Cancelled);
        }
        return take::put_down(host, PutDownWhy::Cancelled);
    }
    // the gizmo a click on a body took stands on the selection, as the released gizmo was drawn on the thing selected:
    // Esc lets both go at once. Reported behaviour: a part clicked in an assembly, the first Esc put the gizmo down and
    // left the part selected, and Esc had to be pressed again.
    if held.origin.taken_by_click() && !matches!(held.keyboard, Keyboard::InField(_)) {
        return after::put_down_clearing(host, PutDownWhy::Cancelled);
    }
    if let Keyboard::InField(_) = held.keyboard {
        held.keyboard = Keyboard::Free;
        return Vec::new();
    }
    match held.tool.back(&held.state) {
        Back::Released(slot) => {
            let last_set = held.state.set_at(&slot, crate::ValueAt::Last);
            if let Some(fill) = held.state.slots.get_mut(&slot) {
                fill.values_in_set_mut(last_set).pop();
                let last = fill.values().len();
                if fill.values().is_empty() {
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

/// A section of the box folded or opened by its title: a field that held the keyboard and is no longer in the round of
/// the box ([`crate::box_order`]) gives it up.
fn fold_section(held: &mut HeldTool, fold: crate::FoldIs) {
    held.state.folds.insert(fold.section, fold.fold);
    if let Keyboard::InField(field) = &held.keyboard {
        let reached = crate::box_order(held.tool.spec(), &held.state, &held.derived).iter().any(|f| f.key == *field);
        if !reached {
            held.keyboard = Keyboard::Free;
        }
    }
}

/// Tab and Shift+Tab: the keyboard goes round the fields of the box drawn, in the order a person meets them
/// ([`crate::box_order`]); with none drawn it stays where it is.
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
fn previewed(held: &mut HeldTool, answer: PreviewAnswer, view: &HostView<'_>) -> Vec<HostEffect> {
    let awaited = if let Stage::Checking { ticket } = held.stage { Some(ticket) } else { None };
    if heard(awaited.as_ref(), &answer.ticket) == Heard::Stale {
        return Vec::new();
    }
    match answer.preview {
        qymcad_ops::Preview::Refused(refused) => {
            let refusal = refresh::restated(&*held.tool, refused.refusal);
            let draft = held.previewed.as_ref();
            let tool = usual::RefusedTool { spec: held.tool.spec(), state: &held.state, draft, doc: &view.doc };
            let at = usual::refusal_place(&tool, &refusal);
            // the preview of a result let go; the ghost of a rounding the kernel refused stands while the refusal does
            held.preview = None;
            held.ghost = refused.ghost;
            // the arrows of the first legs stand at the refusal: the person flips an edge by them still
            held.legs = refused.legs;
            held.stage = Stage::Refused { refusal, at };
        }
        qymcad_ops::Preview::Pending => {}
        shown @ (qymcad_ops::Preview::Body(_) | qymcad_ops::Preview::Shown | qymcad_ops::Preview::Nothing) => {
            held.legs = match &shown {
                qymcad_ops::Preview::Body(body) if !body.legs.is_empty() => {
                    Some(qymcad_ops::LegArrows { legs: body.legs.clone(), world: body.world })
                }
                qymcad_ops::Preview::Body(_)
                | qymcad_ops::Preview::Shown
                | qymcad_ops::Preview::Nothing
                | qymcad_ops::Preview::Refused(_)
                | qymcad_ops::Preview::Pending => None,
            };
            held.preview = Some(shown);
            held.ghost = None;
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
            let draft = held.product.as_ref().and_then(Product::request);
            let tool = usual::RefusedTool { spec: held.tool.spec(), state: &held.state, draft, doc: &view.doc };
            let at = usual::refusal_place(&tool, &refusal);
            held.stage = Stage::Refused { refusal, at };
            Vec::new()
        }
        stopped @ (ApplyOutcome::Busy | ApplyOutcome::Overtaken) => {
            let mut effects = refresh::refresh(host, view);
            if let Some(held) = host.held.as_mut()
                && matches!(stopped, ApplyOutcome::Busy)
            {
                held.told = vec![said::notice(&HostSaid::SessionBusy)];
            }
            effects.retain(|effect| !steps_the_tool(effect));
            effects
        }
    }
}
