//! Taking a tool and putting it down: the one door each, whatever the origin (a button, a key, the search, a menu, a
//! double click), so a key and a button leave the hand in the same state; and the tool started again after an Apply.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_notice::Notice;
use qymcad_phrase::Tone;
use qymcad_select::{SelectionChange, SelectionOp, ToolStart as Handed};

use super::{
    Chain, GestureJob, HeldTool, HostEffect, HostView, Keyboard, PutDownWhy, ShownBy, Stage, StartKind, TakeAnswer,
    TakeRequest, ToolHost, ToolSettings, refresh, step,
};
use crate::said::{self, HostSaid};
use crate::{
    EditingKind, FieldDefault, FieldKey, Flow, Follow, Gesture, GrabBy, GrabHands, ModeKey, Origin, Pick, Remember,
    Remembered, SettingNumber, ToolSpec, ToolStart, ViewRequest, usual,
};

/// Whether the box of a tool owes the keyboard to its first field once, as `keyboard` says. A tool a press of the view
/// took (`origin`) stands on the selection and leaves the keyboard where it was: what is typed next - Ctrl+V, the key
/// of a command - is the window's, as with nothing in hand.
fn owed_at_box(keyboard: crate::BoxKeyboard, origin: &Origin) -> super::KeyboardOwed {
    if matches!(origin, Origin::Grab(_)) {
        return super::KeyboardOwed::Paid;
    }
    match keyboard {
        crate::BoxKeyboard::FirstFieldOnce => super::KeyboardOwed::Owed,
        crate::BoxKeyboard::Stays | crate::BoxKeyboard::FirstField => super::KeyboardOwed::Paid,
    }
}

/// Takes a tool.
pub(super) fn take(host: &mut ToolHost, request: TakeRequest, view: &HostView<'_>) -> TakeAnswer {
    // The press a grab starts on is the gesture its origin names: a drag of a body begins a drag.
    let pressed =
        if matches!(request.origin, Origin::Grab(GrabBy::Drag)) { Gesture::DragBegin } else { Gesture::Click };
    let mut effects = put_down(host, PutDownWhy::Replaced);
    let Some(tool) = host.tools.get(&request.tool).cloned() else {
        let refusal = said::refusal(&HostSaid::NotRegistered);
        effects.push(HostEffect::Say(Notice::of(&refusal)));
        return TakeAnswer { effects, refused: Some(refusal) };
    };
    let spec = tool.spec();
    // a second view of its kind taken replaces the one left on, which stands no longer: its cut is taken off the view,
    // so a section of another tool left on does not stay drawn under the new one
    if spec.product == crate::ProductKind::View && host.standing.take().is_some() {
        effects.push(HostEffect::View(ViewRequest::Restore));
    }
    let mut told = Vec::new();
    let fresh = |picks, left, places| ToolStart {
        picks,
        left,
        places,
        preset: request.preset.clone(),
        kept: kept(spec, view.settings),
        settings: settings_of(spec, view.settings),
        origin: request.origin.clone(),
    };
    let started = match &request.start {
        StartKind::Fresh => {
            let handed = view.selection.for_tool(&usual::slots_accept(spec));
            let sorted = usual::sort_into_slots(spec, &handed);
            let left = Handed { taken: Vec::new(), left: sorted.left.clone(), places: Vec::new() };
            told.extend(left.left_said().map(|phrase| Notice { tone: Tone::Info, phrase }));
            tool.start(&fresh(sorted.picks, sorted.left, handed.places), &view.read())
        }
        StartKind::Grabbed(grab) => match grab.hands {
            GrabHands::Nothing => tool.start(&fresh(BTreeMap::new(), Vec::new(), Vec::new()), &view.read()),
            // what the slots do not take stays selected and is not said: the press, not the selection, took the tool
            GrabHands::Selection => {
                let handed = view.selection.for_tool(&usual::slots_accept(spec));
                let sorted = usual::sort_into_slots(spec, &handed);
                tool.start(&fresh(sorted.picks, Vec::new(), handed.places), &view.read())
            }
        },
        StartKind::Reopen(target) => tool.reopen(target, &view.read()),
        StartKind::Again(target) => {
            told.push(Notice {
                tone: Tone::Info,
                phrase: qymcad_phrase::Phrase::new(qymcad_phrase::key!("g-paste-feature")),
            });
            tool.reopen(target, &view.read()).map(|state| again(state, *target, &view.read()))
        }
    };
    let mut state = match started {
        Ok(state) => state,
        Err(refusal) => {
            effects.push(HostEffect::Say(Notice::of(&refusal)));
            return TakeAnswer { effects, refused: Some(refusal) };
        }
    };
    state.origin = request.origin.clone();
    let drops_selection = matches!(spec.flow, Flow::Drawing(_))
        && matches!(request.start, StartKind::Fresh)
        && !view.selection.is_empty();
    let first_field = owed_at_box(tool.keyboard_at_box(), &request.origin);
    host.held = Some(HeldTool {
        tool,
        preset: request.preset,
        origin: request.origin,
        state,
        stage: Stage::Ready { preview: None },
        keyboard: Keyboard::Free,
        first_field,
        derived: crate::Derived::default(),
        follow: Follow::Nothing,
        told,
        preview: None,
        ghost: None,
        legs: None,
        pointed_row: None,
        product: None,
        previewed: None,
        shown_view: None,
        chain: Chain::Goes,
        dragging: None,
        gesturing: super::gesture::Gesturing::Closed,
        in_drag: super::gesture::InDrag::No,
        boxed: super::Boxed::Closed,
        own_step: refresh::OwnStep::None,
        laid_for: refresh::LaidFor::default(),
    });
    // A drawing tool makes new shapes, it does not work on what was selected: what was selected is let go when it is
    // taken, whatever the door, so a shape drawn next does not stand beside a selection the person forgot about.
    // Reported behaviour: a line selected, the circle taken and drawn, and the line stood selected the whole time.
    if drops_selection {
        effects.push(HostEffect::Select(SelectionChange::of(SelectionOp::Clear, Vec::new())));
    }
    effects.extend(refresh::refresh(host, view));
    // AN ACTION REFUSED BY THE SELECTION IT WAS TAKEN WITH IS SAID, once, on the line: it applies the moment it is
    // ready, so it has no Enter to say a refusal by. Reported behaviour: Horizontal taken on a line made Vertical stood
    // refused in hand and said nothing; the released sketch said "it would shrink a line or a circle to a point"
    // (`try_constraint_inner`).
    if let (StartKind::Fresh, Some(held)) = (&request.start, host.held.as_ref())
        && held.tool.spec().flow == Flow::Action
        && let Stage::Refused { refusal, .. } = &held.stage
    {
        effects.push(HostEffect::Say(Notice::of(refusal)));
    }
    if let StartKind::Grabbed(grab) = &request.start {
        let pick = Pick { gesture: pressed, ..grab.pick };
        effects.extend(step::picked(host, &pick, view));
    }
    TakeAnswer { effects, refused: None }
}

/// What a tool kept from its last use: every tool its choices of the bar (a rectangle from its centre stays from its
/// centre at the next take, as the released tools kept the way chosen); a tool that remembers its fields its switches
/// and the values of its kept fields too. Reported behaviour: no tool of the Sketch or the Part kept the choice of its
/// bar.
fn kept(spec: &ToolSpec, settings: &ToolSettings) -> Option<Remembered> {
    let kept = settings.kept.get(&spec.id)?;
    match spec.remembers {
        Remember::ModesAndFields => Some(kept.clone()),
        Remember::Nothing => {
            Some(Remembered { modes: kept.modes.clone(), switches: Vec::new(), fields: Vec::new(), ..kept.clone() })
        }
    }
}

/// The numbers of the settings the defaults of the tool's fields read.
pub(super) fn settings_of(spec: &ToolSpec, settings: &ToolSettings) -> Vec<SettingNumber> {
    spec.fields
        .iter()
        .filter_map(|field| match &field.default {
            FieldDefault::Setting(setting) => {
                settings.setting_number(setting).map(|number| SettingNumber { setting: setting.clone(), number })
            }
            FieldDefault::Number(_) | FieldDefault::Derived | FieldDefault::Kept { .. } => None,
        })
        .collect()
}

/// The fields of a tool whose values it keeps.
pub(super) fn kept_fields(spec: &ToolSpec) -> Vec<FieldKey> {
    spec.fields.iter().filter(|f| matches!(f.default, FieldDefault::Kept { .. })).map(|f| f.key.clone()).collect()
}

/// Puts the tool in hand down. Nothing in hand: nothing happens.
pub(super) fn put_down(host: &mut ToolHost, why: PutDownWhy) -> Vec<HostEffect> {
    let Some(held) = host.held.take() else {
        return Vec::new();
    };
    let spec = held.tool.spec();
    let mut effects = Vec::new();
    // A draft laid in the document through a gesture and never applied is taken back: the document is as it was.
    if held.gesturing == super::gesture::Gesturing::Open {
        effects.push(HostEffect::Gesture(GestureJob::Cancel));
    }
    // a step the take made is taken back when the tool is let go, not applied
    let let_go = matches!(why, PutDownWhy::Cancelled | PutDownWhy::Closed | PutDownWhy::Dismissed);
    if let_go && held.derived.takes_back == crate::TakesBack::MadeStep {
        effects.push(HostEffect::TakeBack(held.state.editing.record().into_iter().collect()));
    }
    // a view borrowed is given back, a section left on by another tool standing; a view of the product is taken off
    let returned = match held.shown_view.map(|shown| shown.by) {
        Some(ShownBy::Borrowed) => Some(ViewRequest::GiveBack),
        Some(ShownBy::Product) if why != PutDownWhy::Applied => Some(ViewRequest::Restore),
        Some(ShownBy::Product) | None => None,
    };
    if let Some(returned) = returned {
        effects.push(HostEffect::View(returned));
    }
    // a record reopened is no choice for the next take; the groups a preset of the take set are the preset's
    if held.state.editing.kind() == EditingKind::New {
        let mut remembered = held.state.remembered(&spec.id, &kept_fields(spec));
        let preset: Vec<&ModeKey> =
            held.preset.iter().flat_map(|preset| preset.modes.iter().map(|set| &set.group)).collect();
        remembered.modes.retain(|set| !preset.contains(&&set.group));
        if spec.remembers == Remember::Nothing {
            remembered.switches.clear();
            remembered.fields.clear();
        }
        effects.push(HostEffect::Remember(remembered));
    }
    // what Esc or the button of the bar let go, said once on the status line
    let said = match why {
        PutDownWhy::Cancelled => held.derived.said_cancelled.clone(),
        PutDownWhy::Closed => held.derived.said_closed.clone().or_else(|| held.derived.said_cancelled.clone()),
        PutDownWhy::PressedAgain => held.derived.said_pressed_again.clone(),
        PutDownWhy::Applied
        | PutDownWhy::Replaced
        | PutDownWhy::WorkbenchLeft
        | PutDownWhy::PluginFaulted
        | PutDownWhy::Withdrawn
        | PutDownWhy::RecordGone
        | PutDownWhy::Dismissed => None,
    };
    effects.extend(said.map(HostEffect::Say));
    effects.push(HostEffect::PutDown(why));
    effects
}

/// The view a tool of the view made, applied by Enter, left on: the tool goes out of hand and stands, its bar and box
/// shown while nothing is in hand, as the released section stayed on after Enter with its Flip, its numbers and its
/// Close (`PlaneTools::put_down`, `plane_tool_described`); it says what the step came to ([`crate::Derived::said_done`]:
/// "The section is on", `vp-section-on`).
pub(super) fn park(host: &mut ToolHost) -> Vec<HostEffect> {
    let Some(held) = host.held.take() else {
        return Vec::new();
    };
    let mut effects: Vec<HostEffect> = held.derived.said_done.clone().into_iter().map(HostEffect::Say).collect();
    host.standing = Some(held);
    effects.push(HostEffect::PutDown(PutDownWhy::Applied));
    effects
}

/// The tool starts again, empty, with the modes it was taken with and what it keeps: after an Apply of a tool that
/// starts fresh, and at the end of a drawing chain.
pub(super) fn fresh_again(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    let start = ToolStart {
        picks: BTreeMap::new(),
        left: Vec::new(),
        places: Vec::new(),
        preset: held.preset.clone(),
        kept: Some(held.state.remembered(&spec.id, &kept_fields(spec))),
        settings: settings_of(spec, view.settings),
        origin: held.origin.clone(),
    };
    match tool.start(&start, &view.read()) {
        Ok(state) => restart(host, state, view),
        Err(refusal) => {
            let mut effects = put_down(host, PutDownWhy::Applied);
            effects.push(HostEffect::Say(Notice::of(&refusal)));
            effects
        }
    }
}

/// The tool goes on in `state` after an Apply: its last request and preview forgotten, its stage worked out again.
pub(super) fn restart(host: &mut ToolHost, state: crate::ToolState, view: &HostView<'_>) -> Vec<HostEffect> {
    if let Some(held) = host.held.as_mut() {
        held.state = state;
        held.previewed = None;
        held.preview = None;
        held.ghost = None;
        held.legs = None;
        held.product = None;
        held.stage = Stage::Ready { preview: None };
    }
    refresh::refresh(host, view)
}

impl ToolHost {
    /// Whether `tool` changes only the view (a section): what its command pressed again puts away even when the tool
    /// is no longer in hand, its view standing.
    pub(crate) fn makes_view(&self, tool: &crate::ToolId) -> bool {
        self.tools.get(tool).is_some_and(|tool| tool.spec().product == crate::ProductKind::View)
    }
}

/// A STATE REOPENED MADE A NEW OPERATION, on the part worked in: nothing edited; the body it works on, and its faces,
/// edges, vertices and the axes on them, taken again on the body that part ends in now, an element by its name where
/// that body holds it; one it does not hold is let go and the tool waits for a click there, as the released paste
/// found the face again on the current body or waited (`paste_feature`, `current_body`).
fn again(mut state: crate::ToolState, target: crate::ReopenTarget, read: &crate::ToolRead<'_>) -> crate::ToolState {
    state.editing = crate::Editing::New;
    let crate::ReopenTarget::Node(node) = target else { return state };
    let part = read.path.active().or_else(|| read.doc.node(node).map(|record| record.part));
    let now = part.and_then(|part| read.facts.part_body(part));
    let anew = |sub: &qymcad_select::SubRef| -> Option<qymcad_select::SubRef> {
        let body = now?;
        read.facts.seen_place(body, sub.name())?;
        Some(match sub.kind() {
            qymcad_doc::TopoKind::Face => qymcad_select::SubRef::face(body, sub.name()),
            qymcad_doc::TopoKind::Edge => qymcad_select::SubRef::edge(body, sub.name()),
            qymcad_doc::TopoKind::Vertex => qymcad_select::SubRef::vertex(body, sub.name()),
        })
    };
    for fill in state.slots.values_mut() {
        let values = fill
            .values()
            .iter()
            .filter_map(|value| match value {
                crate::SlotValue::Item(qymcad_select::Picked { item: _, sub: Some(sub) }) => {
                    anew(sub).map(|sub| crate::SlotValue::Item(qymcad_select::Picked::element(sub)))
                }
                crate::SlotValue::Item(qymcad_select::Picked { item: qymcad_doc::ItemRef::Body(_), sub: None }) => now
                    .map(|body| crate::SlotValue::Item(qymcad_select::Picked::whole(qymcad_doc::ItemRef::Body(body)))),
                crate::SlotValue::Axis(qymcad_pick::AxisRef::Edge(sub)) => {
                    anew(sub).map(|sub| crate::SlotValue::Axis(qymcad_pick::AxisRef::Edge(sub)))
                }
                crate::SlotValue::Axis(qymcad_pick::AxisRef::FaceAxis(sub)) => {
                    anew(sub).map(|sub| crate::SlotValue::Axis(qymcad_pick::AxisRef::FaceAxis(sub)))
                }
                other @ (crate::SlotValue::Item(_)
                | crate::SlotValue::Plane(_)
                | crate::SlotValue::Axis(qymcad_pick::AxisRef::Datum(_))
                | crate::SlotValue::Space(_)
                | crate::SlotValue::Sheet(_)) => Some(*other),
            })
            .collect::<Vec<_>>();
        // the values follow the names the body took; the description stands only where every value it gave stands on
        // the body now, as the description names faces by their names too
        let followed = values.len() == fill.values().len();
        let described = fill.sets_described().to_vec();
        let mut again = match fill.query() {
            Some(query) if followed => crate::SlotFill::described(values, query.clone()),
            Some(_) | None => crate::SlotFill::of(values),
        };
        // the description of a set stays: it names its edges again as the body stands
        for one in described {
            again.describe_set(one.set, one.query);
        }
        *fill = again;
    }
    state
}

/// The start of a tool taken by a press of the view.
#[derive(Clone, Debug, PartialEq)]
pub struct GrabStart {
    /// The press, given to the tool as its first pick.
    pub pick: Pick,
    /// What of the selection the tool starts with.
    pub hands: GrabHands,
}
