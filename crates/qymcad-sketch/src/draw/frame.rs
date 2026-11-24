//! What every drawing tool of the group shares: its names checked once, its head, the two switches of its bar
//! (construction, no ties), the auto-constraints switch of the path bar, a point slot, the spec of a drawing tool from
//! its parts, the refusals only drawing tools say, the request of a shape drawn, and the box of the sizes of a shape
//! laid or reopened. The one job owned here: a drawing tool is written as its own slots, fields and shape; everything
//! else is spelled once.
//!
//! A shape lands on the click that completes it, with no Enter ([`Lays::EachShape`]); a tool with a box of sizes then
//! opens it on the shape just laid: a value typed there and Enter sets the size, a click on the sheet leaves the box
//! as it is and starts the next shape, Esc closes it. A double click on a shape reopens the tool that drew it with the
//! same box, and Esc there puts the tool down, until the person leaves that box to draw on: from then on Esc closes a
//! box as in a tool taken from its button.
//!
//! While a new shape is laid, the shape a click at the pointer would lay follows the pointer, drawn on the sheet in
//! the colour of what it will be ([`qymcad_ops::shape_lines`], the geometry the drawing lays), with the badges of the
//! ties the click would lay with it ([`qymcad_ops::draw_ties`]: level, upright, square, parallel, equal, middle, on a
//! curve, touching), none with no ties asked; while the clicks make no shape yet, the line through them and the
//! pointer.
//!
//! [`Lays::EachShape`]: qymcad_tool::Lays::EachShape

use std::collections::BTreeMap;

use qymcad_doc::{AnyId, EntityUse, Id, Refusal, RefusalCode, RefusalPlace, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{DrawShape, EdgeUnder, OpRequest, Shape, SheetLine, SketchOp, Ties, draw_ties, shape_lines};
use qymcad_phrase::{Arg, Key, MessageKey, Notice, Phrase, Said, Tone, key};
use qymcad_pick::{SketchHit, SketchKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_tool::ChoicesLook;
use qymcad_tool::{
    After, AfterApply, Back, BoxKeyboard, BoxLayout, BoxPlace, BoxUndo, ChoiceKey, Condition, Derived, Draft, Drawing,
    Editing, EditingKind, Ends, FactKey, FieldEntry, FieldKey, FieldOrigin, FieldSpec, Flow, Follow, HitAnswer, Lit,
    Made, ModeChoice, ModeGroup, ModeIs, ModeKey, Need, Origin, Pick, PressAnswer, PressKey, PreviewKind, Product,
    ProductKind, Remember, ReopenTarget, Reopens, Reset, SheetPoint, Shown, SlotKey, SlotSpec, SlotValue, SwitchKey,
    SwitchSpec, Takes, TakesBefore, Tool, ToolHead, ToolId, ToolRead, ToolSpec, ToolStart, ToolState, Wanted,
    WorkbenchId, code, usual,
};

pub(super) use crate::commands::head;
use crate::common::start_in_sketch;
pub(super) use crate::common::{choice, hinted, named, open_sketch, sketch_or_value, tool_id, when_existing};

use super::sizes::{PutHow, left_box, with_put};
use super::snap;
use crate::badge::tie_badges;
use crate::common::{AUTO_CONSTRAINTS, EmptySheet, bench_id, edge_ref, pointer_on_sheet, sheet_wants};
use crate::ghost::{self, Ghost};
use qymcad_tool::FrameHooks;
use qymcad_tool::kit::KitFault;

/// The fact a tool reopened by a double click keeps once the person left its box to draw on: from then on Esc closes a
/// box as it does in a tool taken from its button, and no longer puts the tool down. The host keeps the origin the tool
/// was taken at for as long as it is in hand, so the box's own record of being left is this fact.
const BOX_LEFT: FactKey = FactKey::of(code!("box-left"));

/// The switches every drawing tool's bar holds (draw construction geometry, lay no ties) and the switch of the path
/// bar that lays the automatic ties of every drawing tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DrawKinds {
    /// Construction: what is drawn is a construction aid, dashed and outside every profile.
    construction: SwitchKey,
    /// No ties: what is drawn goes exactly where it is clicked and nothing is tied to what it lands on.
    no_ties: SwitchKey,
    /// The workbench whose path bar holds the auto-constraints switch.
    bench: WorkbenchId,
    /// The auto-constraints switch of the path bar: off, nothing drawn is tied, whatever the bar of the tool says.
    auto: SwitchKey,
}

impl DrawKinds {
    /// The switches, their codes checked.
    pub(super) fn new() -> Result<DrawKinds, KitFault> {
        Ok(DrawKinds {
            construction: named(crate::common::CONSTRUCTION, SwitchKey::new)?,
            no_ties: named("no-ties", SwitchKey::new)?,
            bench: bench_id()?,
            auto: named(AUTO_CONSTRAINTS, SwitchKey::new)?,
        })
    }

    /// The switches of the bar, both off on a fresh take.
    pub(super) fn switches(&self) -> Vec<SwitchSpec> {
        vec![
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: self.construction.clone(),
                word: MessageKey::Builtin(key!("opt-construction-short")),
                default: Lit::Off,
                shown: Shown::Always,
                hint: Some(MessageKey::Builtin(key!("opt-construction-hint"))),
            },
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: self.no_ties.clone(),
                word: MessageKey::Builtin(key!("opt-no-ties-short")),
                default: Lit::Off,
                shown: Shown::Always,
                hint: Some(MessageKey::Builtin(key!("opt-no-ties-hint"))),
            },
        ]
    }

    /// What the tool draws: geometry, or a construction aid.
    pub(super) fn usage(&self, state: &ToolState) -> EntityUse {
        match state.lit(&self.construction) {
            Lit::On => EntityUse::Construction,
            Lit::Off => EntityUse::Geometry,
        }
    }

    /// Whether the tool snaps what it draws.
    pub(super) fn snapping(&self, state: &ToolState) -> Snapping {
        match state.lit(&self.no_ties) {
            Lit::On => Snapping::Free,
            Lit::Off => Snapping::Held,
        }
    }

    /// The ties the operation lays with the shape: none with "no ties" lit on the bar or the auto-constraints switch
    /// of the path bar off. A path bar that does not declare the switch counts as its factory state, on.
    pub(super) fn ties(&self, state: &ToolState, read: &ToolRead<'_>) -> Ties {
        let auto = read.switch(&self.bench, &self.auto).unwrap_or(Lit::On);
        match (self.snapping(state), auto) {
            (Snapping::Held, Lit::On) => Ties::Auto,
            (Snapping::Held, Lit::Off) | (Snapping::Free, Lit::On | Lit::Off) => Ties::None,
        }
    }

    /// The request of a shape drawn into the open sketch, with the usage and ties the switches say, and the edges of
    /// the bodies its clicks landed on, which a drawing that ties takes in.
    pub(super) fn draw(&self, sketch: Id<SketchRec>, shape: Shape, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ties = self.ties(state, read);
        let under = match ties {
            Ties::Auto => edges_under(state),
            Ties::None => Vec::new(),
        };
        let op = DrawShape { sketch, shape, usage: self.usage(state), ties, under };
        Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::Draw(op)))))
    }
}

/// The edges of the bodies under the sketch the clicks a tool holds landed on, each with the place it was clicked.
fn edges_under(state: &ToolState) -> Vec<EdgeUnder> {
    state
        .slots
        .values()
        .flat_map(|fill| fill.values().iter())
        .filter_map(|value| {
            if let SlotValue::Sheet(SheetPoint { on: Some(SketchHit::OnEdge { edge, at }), .. }) = value {
                Some(EdgeUnder { edge: edge_ref(*edge), at: *at })
            } else {
                None
            }
        })
        .collect()
}

/// Whether a click lands where the pointer snapped or exactly where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Snapping {
    /// On what the picker snapped to: a point is the same point, a place on a curve is tied to the curve.
    Held,
    /// Where the pointer is, tied to nothing.
    Free,
}

/// What a point slot of a drawing tool takes: a point, a curve, the middle of a line, a quadrant, a crossing of two
/// curves, a node of the grid, a place on an edge of a reference body, an axis of the sheet, and the empty sheet - the
/// places the shared snap finds.
pub(super) fn point_wants() -> Wants {
    let kinds = [
        SketchKind::Point,
        SketchKind::Curve,
        SketchKind::Midpoint,
        SketchKind::Quadrant,
        SketchKind::Crossing,
        SketchKind::GridNode,
        SketchKind::OnEdge,
        SketchKind::Axis,
    ];
    sheet_wants(&kinds, EmptySheet::Taken)
}

/// A slot of one click of a drawing tool: required, never filled from the selection, asked with `ask`.
pub(super) fn point_slot(key: SlotKey, ask: Key, shown: Shown) -> SlotSpec {
    SlotSpec {
        key,
        ask: MessageKey::Builtin(ask),
        readout: MessageKey::Builtin(key!("opt-selected-n")),
        wants: point_wants(),
        rows: Vec::new(),
        takes: Takes::One,
        need: Need::Required,
        before: TakesBefore::Never,
        reset: Reset::Never,
        shown,
        picks: Shown::Always,
    }
}

/// The parts of a drawing tool's spec that differ from tool to tool.
pub(super) struct DrawParts {
    /// The tool.
    pub(super) id: ToolId,
    /// Its head.
    pub(super) head: ToolHead,
    /// How it lays.
    pub(super) drawing: Drawing,
    /// Its modes.
    pub(super) modes: Vec<ModeGroup>,
    /// Its slots, in the order of the clicks; each is shown only while a new shape is laid.
    pub(super) slots: Vec<SlotSpec>,
    /// Its fields.
    pub(super) fields: Vec<FieldSpec>,
    /// What follows a shape laid.
    pub(super) after_apply: AfterApply,
    /// What it makes.
    pub(super) product: ProductKind,
    /// What it reopens.
    pub(super) reopens: Vec<Reopens>,
}

/// Shown as `shown` says, and only while the tool makes something new.
fn while_new(shown: Shown) -> Shown {
    let new = Condition::Editing(EditingKind::New);
    match shown {
        Shown::Always => Shown::When(new),
        Shown::When(condition) => Shown::When(Condition::All(vec![new, condition])),
    }
}

/// The spec of a drawing tool: its parts, its slots shown only while a new shape is laid, the two switches of the bar,
/// no handles, ended by its own clicks or Esc, its modes and the fields whose default is kept remembered, its box on
/// the sheet, and a size typed in the box tried in the document itself through a gesture of the session: the shape
/// follows the number before Enter, Enter keeps it as one undo step, Esc gives the shape back as it was drawn, as the
/// released box of a shape tried its sizes on the sketch.
pub(super) fn drawing_spec(parts: DrawParts, kinds: &DrawKinds) -> ToolSpec {
    let slots = parts
        .slots
        .into_iter()
        .map(|slot| {
            let shown = while_new(slot.shown.clone());
            SlotSpec { shown, ..slot }
        })
        .collect();
    ToolSpec {
        id: parts.id,
        head: parts.head,
        flow: Flow::Drawing(parts.drawing),
        modes: parts.modes,
        switches: kinds.switches(),
        presses: Vec::new(),
        slots,
        fields: parts.fields,
        handles: Vec::new(),
        ends: Ends::ByBox,
        after_apply: parts.after_apply,
        product: parts.product,
        reopens: parts.reopens,
        remembers: Remember::ModesAndFields,
        box_place: BoxPlace::OnSheet,
        preview: PreviewKind::Gesture,
        layout: BoxLayout::default(),
    }
}

/// What the drawing tools refuse in their own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DrawSaid {
    /// A circle touching two curves asked for an ordinary click before its curves.
    TouchingCurveFirst,
    /// A tangent arc asked to start where no line or arc ends.
    TangentFromEnd,
    /// A text with no words to draw.
    TextWithoutWords,
    /// A text whose words the face cannot write: the face is named, since the words are not at fault.
    NoLetters {
        /// The family of the face.
        font: String,
    },
    /// A note whose words hold a letter the window's face has no glyph for: a note is drawn in it, not traced.
    NoteNoLetters,
}

impl DrawSaid {
    /// The refusal of this cause, about the tool as a whole.
    pub(super) fn refusal(&self) -> Refusal {
        Refusal { cause: RefusalCode::Said(Notice::of(self)), at: RefusalPlace::Whole }
    }
}

impl Said for DrawSaid {
    fn phrase(&self) -> Phrase {
        match self {
            DrawSaid::TouchingCurveFirst => Phrase::new(key!("sk-tangent-pick-base")),
            DrawSaid::TangentFromEnd => Phrase::new(key!("sk-tangent-arc-hint")),
            DrawSaid::TextWithoutWords => Phrase::new(key!("sk-text-needs-string")),
            DrawSaid::NoLetters { font } => {
                Phrase::new(key!("sk-text-no-letters")).with("name", Arg::Text(font.clone()))
            }
            DrawSaid::NoteNoLetters => Phrase::new(key!("sk-note-no-letters")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            DrawSaid::TouchingCurveFirst
            | DrawSaid::TangentFromEnd
            | DrawSaid::TextWithoutWords
            | DrawSaid::NoLetters { .. }
            | DrawSaid::NoteNoLetters => Tone::Refusal,
        }
    }
}

/// A group of exclusive modes on the bar, its first choice the default, shown while a new shape is laid: a shape
/// reopened keeps the way it was drawn.
pub(super) fn mode_group(key: ModeKey, caption: Option<Key>, first: ModeChoice, rest: Vec<ModeChoice>) -> ModeGroup {
    let default = first.key.clone();
    let mut choices = vec![first];
    choices.extend(rest);
    ModeGroup {
        key,
        caption: caption.map(MessageKey::Builtin),
        choices,
        default,
        shown: while_new(Shown::Always),
        look: ChoicesLook::ByCount,
    }
}

/// Shown while the mode group `group` is set to `choice`.
pub(super) fn when_mode(group: &ModeKey, choice: &ChoiceKey) -> Condition {
    Condition::Mode(ModeIs { group: group.clone(), choice: choice.clone() })
}

/// Shown while the mode group `group` is set to one of `choices`.
pub(super) fn when_any_mode(group: &ModeKey, choices: &[&ChoiceKey]) -> Shown {
    Shown::When(Condition::Any(choices.iter().map(|c| when_mode(group, c)).collect()))
}

/// Shown while the tool makes something new: the values a new shape is laid with.
pub(super) fn when_new() -> Shown {
    Shown::When(Condition::Editing(EditingKind::New))
}

/// What a drawing tool says beyond the frame it shares with the others: its spec, the shape its clicks make, what it
/// does differently with a click or after a shape is laid, and the box of the sizes of a shape it opens.
pub(super) trait ShapeRule: Send + Sync {
    /// The spec.
    fn spec(&self) -> &ToolSpec;

    /// The switches of the bar.
    fn kinds(&self) -> &DrawKinds;

    /// The lines the ghost shows for the click awaited in place of the shape that click would lay, when the way of
    /// drawing shows its own: none by default - the shape, or the line through the clicks and the pointer.
    fn pending_lines(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Option<Vec<SheetLine>> {
        None
    }

    /// Where the keyboard goes when the box of the shape comes up: into its first field, as the released box of a
    /// rectangle, a circle, an arc, an ellipse, a slot and a polygon took it; a chain of lines and a spline, which had
    /// no box of their size there, leave it free, so the Esc that ends a chain is not spent on a field.
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstField
    }

    /// The request of a new shape once every shown slot and field is filled.
    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft;

    /// What a click does while a new shape is laid: by default it goes into the first point slot that waits.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let value = snap::sheet_value(pick, read, self.kinds().snapping(state));
        snap::fill_point(self.spec(), state, value)
    }

    /// What a one-shot button of the bar does: by default nothing (a drawing tool has none but the text's file of a
    /// font).
    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    /// What the tool works out for drawing: by default nothing.
    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// What follows a shape laid, before its box opens: by default a fresh shape with the same switches.
    fn laid(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> ToolState {
        let mut next = state.clone();
        next.slots.clear();
        next
    }

    /// The item of what an Apply laid whose sizes open in the box at once: by default none.
    fn opens(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> Option<AnyId> {
        None
    }

    /// The record the box edits for an item laid or picked: the item, the figure it is a curve of, or the dimension
    /// that keeps its size; `None` for an item the tool has no box for.
    fn edits(&self, _item: AnyId, _read: &ToolRead<'_>) -> Option<AnyId> {
        None
    }

    /// Writes into `state` the sizes of `record` as its geometry stands: a size the record keeps as a value is read
    /// back by the frame over it, its formula and its name with it.
    fn read_sizes(&self, _record: AnyId, _read: &ToolRead<'_>, _state: &mut ToolState) {}

    /// The request of the box: the sizes changed set on `record`. By default it waits for the first slot.
    fn resize(&self, _state: &ToolState, _read: &ToolRead<'_>, _record: AnyId) -> Draft {
        waiting_on_first(self.spec())
    }

    /// What Esc steps back while a new shape is laid: by default the last click.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(self.spec(), state)
    }

    /// The state of a fresh take, a reopen or a box left, filled with what the rule reads of the program (the face a
    /// text is written with): by default as it is.
    fn started(&self, state: ToolState, _read: &ToolRead<'_>) -> ToolState {
        state
    }

    /// The fields the tool keeps of the box it leaves to go on drawing, beyond what every drawing tool keeps (the
    /// words of a text, so the next click places them): by default none.
    fn left(&self, _was: &ToolState) -> BTreeMap<FieldKey, FieldEntry> {
        BTreeMap::new()
    }

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        None
    }
}

/// A drawing tool: the hooks every drawing tool shares around its [`ShapeRule`].
pub(super) struct Drawer<R: ShapeRule> {
    rule: R,
}

impl<R: ShapeRule> Drawer<R> {
    /// The tool of a rule.
    pub(super) fn new(rule: R) -> Drawer<R> {
        Drawer { rule }
    }

    /// The box opened on `item` over `base`: editing the record the rule edits for it, its sizes as the geometry
    /// stands, then every size the record keeps as a value read back with its formula and name.
    fn boxed(&self, base: ToolState, item: AnyId, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let spec = self.rule.spec();
        let record = self.rule.edits(item, read).ok_or_else(|| Refusal::gone(item))?;
        let mut state = base;
        state.editing = Editing::SketchItem(record);
        self.rule.read_sizes(record, read, &mut state);
        let stored = usual::reopen_from_values(spec, &ReopenTarget::SketchItem(record), &read.doc)?;
        let shown: Vec<&FieldKey> =
            spec.fields.iter().filter(|field| field.shown.holds(&state)).map(|field| &field.key).collect();
        for key in shown {
            if let Some(entry) = stored.fields.get(key).filter(|entry| entry.origin == FieldOrigin::Reopened) {
                state.fields.insert(key.clone(), entry.clone());
            }
        }
        Ok(state)
    }

    /// The state once the person leaves the box to go on drawing: making something new again, what the rule keeps of
    /// the box kept, the box marked as left.
    fn leave(&self, state: &ToolState) -> ToolState {
        let mut next = left_box(self.rule.spec(), state);
        next.fields.extend(self.rule.left(state));
        next.facts.insert(BOX_LEFT);
        next
    }

    /// The shape a click at the pointer would lay, drawn over the view: the shape the draft of the next click makes once
    /// it holds every input a click lays it with, as the drawing lays it ([`shape_lines`]), and the badges of the ties
    /// the click would lay with it, as the drawing judges them ([`draw_ties`] over the read's trials); the lines a way of
    /// drawing shows of its own for the click awaited ([`ShapeRule::pending_lines`]); while the clicks make no shape
    /// yet, the line through the clicks given and the pointer. Nothing while a box is open.
    fn ghost(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Option<OverlayList> {
        if state.editing.kind() != EditingKind::New {
            return None;
        }
        let id = read.sketch?;
        let sketch = read.doc.sketch(id)?;
        let spec = self.rule.spec();
        let mut next = match self.rule.hit(state, at, read) {
            HitAnswer::Fill(put) => with_put(spec, state.clone(), put, PutHow::Fill),
            HitAnswer::Toggle(put) => with_put(spec, state.clone(), put, PutHow::Toggle),
            HitAnswer::Replace(next) | HitAnswer::Finish(next) => *next,
            HitAnswer::Refuse(_) | HitAnswer::HandOver(_) | HitAnswer::Pass => state.clone(),
        };
        // the sizes the click would give (the width of a slot by its third click), as the host puts them in
        let derived = self.rule.derive(&next, read);
        usual::put_derived_defaults(spec, &mut next, &derived);
        let complete = usual::inputs(spec, &next).is_ok();
        let mut note = None;
        let mut ties = Vec::new();
        let drawn = match self.rule.draft(&next, read, id) {
            Draft::Ready(Product::Operation(request)) if complete => {
                if let OpRequest::Sketch(SketchOp::Draw(drawn)) = *request {
                    if let Shape::Note(by) = &drawn.shape {
                        note = Some(by.clone());
                    }
                    ties = draw_ties(&read.checking(), &drawn);
                    shape_lines(read.doc, sketch, &drawn.shape)
                } else {
                    Vec::new()
                }
            }
            Draft::Ready(_) | Draft::Waiting(_) | Draft::Refused(_) | Draft::Settled(_) => Vec::new(),
        };
        let lines = match self.rule.pending_lines(state, at, read) {
            Some(own) => own,
            None if drawn.is_empty() => vec![clicked_line(spec, state, at)],
            None => drawn,
        };
        let look = Ghost::Shape(self.rule.kinds().usage(state));
        let mut list = ghost::lines(id, &lines, look);
        // a note is words and no line: its words follow the pointer where the click would lay them
        if let Some(by) = note {
            list = list.with(ghost::words(id, by.at, &by.content, look));
        }
        list.items.extend(tie_badges(id, &ties).items);
        Some(list)
    }
}

/// The line through the places the shown slots of a drawing hold, in the order of the clicks, and the pointer: what
/// follows the pointer while the clicks make no shape yet (the first side of a slot, the axis of an ellipse).
fn clicked_line(spec: &ToolSpec, state: &ToolState, at: &Pick) -> SheetLine {
    let mut points: Vec<Point2> = spec
        .slots
        .iter()
        .filter(|slot| slot.shown.holds(state))
        .flat_map(|slot| state.values(&slot.key))
        .filter_map(|value| match value {
            SlotValue::Sheet(point) => Some(point.at),
            SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => None,
        })
        .collect();
    points.extend(pointer_on_sheet(at.at));
    SheetLine { points }
}

impl<R: ShapeRule> Tool for Drawer<R> {
    fn spec(&self) -> &ToolSpec {
        self.rule.spec()
    }

    /// A drawing tool takes construction as the sketch holds it ([`crate::common::CONSTRUCTION`]), the mode the bar with
    /// nothing in hand and every drawing tool set together.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = self.rule.started(start_in_sketch(self.rule.spec(), start, read)?, read);
        let spec = self.rule.spec();
        if let Some(mode) = spec.switches.iter().find(|s| s.key.as_str() == crate::common::CONSTRUCTION)
            && let Some(lit) = read.switch(&spec.id.bench, &mode.key)
        {
            state.switches.insert(mode.key.clone(), lit);
        }
        Ok(state)
    }

    /// The box of a shape just drawn or reopened takes the keyboard, its first value selected, where its rule says so.
    fn keyboard_at_box(&self) -> BoxKeyboard {
        self.rule.keyboard_at_box()
    }

    /// A click while the box holds a value it cannot take draws nothing and says to fix the value first, as released:
    /// the shape would be made with the last value the field held, not with what is written in it.
    fn click_over_refused_box(&self) -> Option<Refusal> {
        Some(crate::common::said(Phrase::new(key!("sk-fix-bar-field"))))
    }

    /// A click beside the box of a shape just drawn leaves the box as it is and is taken as the first click of the next
    /// shape. A click beside the box of a shape reopened by a double click closes it with what it holds, and the tool is
    /// put down: the released window reopened a shape with the arrow in hand, and a click elsewhere drew nothing.
    /// Reported behaviour: a shape reopened by a double click, a click anywhere began drawing a new shape.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if state.editing.kind() == EditingKind::New {
            return self.rule.hit(state, pick, read);
        }
        if state.origin == Origin::DoubleClick && !state.facts.contains(&BOX_LEFT) {
            return HitAnswer::Finish(Box::new(state.clone()));
        }
        let spec = self.rule.spec();
        let base = self.rule.started(self.leave(state), read);
        match self.rule.hit(&base, pick, read) {
            HitAnswer::Fill(put) => HitAnswer::Replace(Box::new(with_put(spec, base, put, PutHow::Fill))),
            HitAnswer::Toggle(put) => HitAnswer::Replace(Box::new(with_put(spec, base, put, PutHow::Toggle))),
            answer @ (HitAnswer::Replace(_)
            | HitAnswer::Finish(_)
            | HitAnswer::Refuse(_)
            | HitAnswer::HandOver(_)
            | HitAnswer::Pass) => answer,
        }
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        self.rule.pressed(state, press, read)
    }

    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        self.ghost(state, at, read).map_or(Follow::Nothing, Follow::Ghost)
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut derived = self.rule.derive(state, read);
        derived.said_cancelled = Some(crate::common::tool_put_down());
        // Undo with the box of a shape up is meant for the shape drawn, not the text of its field
        derived.box_undo = BoxUndo::TakesTheBox;
        // the last point laid of the shape: the curve drawn on from it is snapped to where it would touch a curve
        derived.drawing_from =
            self.rule.spec().slots.iter().rev().find_map(|slot| match state.values(&slot.key).last() {
                Some(SlotValue::Sheet(point)) => Some(point.at),
                Some(SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_)) | None => {
                    None
                }
            });
        derived.ties = match self.rule.kinds().snapping(state) {
            Snapping::Held => qymcad_pick::Ties::Held,
            Snapping::Free => qymcad_pick::Ties::Free,
        };
        derived
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Err(wanted) = usual::inputs(self.rule.spec(), state) {
            return Draft::Waiting(wanted);
        }
        let Ok(sketch) = open_sketch(read) else { return waiting_on_first(self.rule.spec()) };
        match state.editing.record() {
            Some(record) => self.rule.resize(state, read, record),
            None => self.rule.draft(state, read, sketch),
        }
    }

    /// Esc in the box closes it, and ends a chain with it: the tool stays for the next shape, or is put down when it
    /// was taken by the double click that opened the box and the person has not left that box to draw on.
    fn back(&self, state: &ToolState) -> Back {
        if state.editing.kind() == EditingKind::New {
            return self.rule.back(state);
        }
        if state.origin == Origin::DoubleClick && !state.facts.contains(&BOX_LEFT) {
            return Back::Nothing;
        }
        let mut next = self.leave(state);
        next.slots.clear();
        Back::Replace(Box::new(next))
    }

    /// A shape laid goes on as the rule says and opens its box; a box applied goes on drawing, or is put down when a
    /// double click opened it and the person has not left it to draw on: the released window reopened a shape's box with
    /// the arrow in hand and left the arrow there after Enter, so the next double click reopens a shape instead of being
    /// taken as the clicks of a drawing tool (stand `a_box_reopened_by_a_double_click_and_its_enter`).
    fn after(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> After {
        if state.editing.kind() == EditingKind::Existing
            && state.origin == Origin::DoubleClick
            && !state.facts.contains(&BOX_LEFT)
        {
            return After::PutDown;
        }
        if state.editing.kind() == EditingKind::Existing {
            return After::Continue(Box::new(self.rule.started(self.leave(state), read)));
        }
        let next = self.rule.laid(state, applied, read);
        let boxed = self.rule.opens(state, applied, read).and_then(|item| self.boxed(next.clone(), item, read).ok());
        After::Continue(Box::new(boxed.unwrap_or(next)))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let base = usual::start_from_selection(self.rule.spec(), &ToolStart::nothing(Origin::DoubleClick));
        self.boxed(self.rule.started(base, read), target.record(), read)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        self.rule.frame()
    }
}

/// A draft waiting for the first slot of the spec: what a tool answers when what its slots hold makes no shape.
pub(super) fn waiting_on_first(spec: &ToolSpec) -> Draft {
    match spec.slots.first() {
        Some(slot) => Draft::Waiting(Wanted::Slot(slot.key.clone())),
        None => Draft::Ready(Product::Nothing),
    }
}

/// The first record an Apply made that passes `is`: the curve or the figure a shape just laid opens its box on.
pub(super) fn made_where(applied: &Made, is: impl Fn(AnyId) -> bool) -> Option<AnyId> {
    applied.made.iter().copied().find(|id| is(*id))
}
