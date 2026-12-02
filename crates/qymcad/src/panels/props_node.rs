//! THE CARD OF A NODE OF THE TIMELINE in the properties, drawn from what `qymcad_tree::node_card` says of it: the word
//! of its kind as the heading, its name under it, what it is built on and what is built on it, red with the rebuild's
//! reason or yellow with Accept for a reference found by place, whether the rollback bar leaves it unbuilt, the way
//! back into the tool that made it and its deletion, and its numbers under the words the released card wrote them by.
//!
//! What the card says is read once for each revision of the document and of its derived data and kept
//! ([`CardMemory`]): gathering what a node is built on reads the whole timeline, and a frame at rest must not.
//!
//! The card shows; it does not edit the operation. Editing an operation is its tool, reopened by Edit, with the preview,
//! Enter and Esc. The numbers are the one exception the released program kept: each is the program's value field, so
//! a number can be given a formula or a new number here, committed on Enter as one step, judged by the document's own
//! check of that value.

use qymcad_ui::glyph_words;
use std::collections::HashMap;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, DriverRow, FeatureKind, Id, ItemRef, Node};
use qymcad_notice::Notice;
use qymcad_ops::{OpRequest, OpsSettle, SetValue, ValueOp};
use qymcad_phrase::{DisplayName, Phrase, Tone, key};
use qymcad_select::{Picked, SelectionChange, SelectionOp};
use qymcad_tool::{Origin, ReopenTarget, ToolRequest};
use qymcad_tree::{Building, CardNumber, Editing, Mark};
use qymcad_ui::{Completion, Drivers, FieldState, NoticeSize, StoredField, stored_number};

use super::bench::DocValues;
use super::named::named_values;
use crate::ask::{Ask, DeleteAsk, ToolAsk};
use crate::program::Program;

/// The width of a number field of the card, points.
const FIELD_WIDTH: f32 = 140.0;

/// The width of the field of the name of a number of a card, points, as the released card (`dim_expr_field_in`).
const NAME_WIDTH: f32 = 100.0;

/// What a reading of the card is kept by: the revision and the node.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ReadKey {
    seen: super::tree::seen::SeenKey,
    node: Id<Node>,
}

/// What the card says of a node, read once for a revision.
struct Reading {
    /// What `qymcad_tree` says of an operation; `None` for a sketch's node, which is named and deleted alone.
    card: Option<qymcad_tree::NodeCard>,
    /// The name of the node when it has no card of an operation.
    name: DisplayName,
}

/// THE LAST READING OF THE CARD, kept for the frames after it while the document and its derived data stay as they
/// were. Measured on the sketch of the report (973 curves): the dependencies gathered every frame took 0.25 to 0.30 s
/// of a 0.33 s frame at rest.
#[derive(Default)]
struct CardMemory {
    kept: Option<KeptReading>,
}

/// A reading of the card and what it was read for.
struct KeptReading {
    key: ReadKey,
    reading: Reading,
}

impl CardMemory {
    /// The reading for `key`: the kept one, else read by `read` now and kept.
    fn reading(&mut self, key: ReadKey, read: impl FnOnce() -> Reading) -> &Reading {
        let fresh = match self.kept.take() {
            Some(kept) if kept.key == key => kept,
            Some(_) | None => KeptReading { key, reading: read() },
        };
        &self.kept.insert(fresh).reading
    }
}

/// THE CARD OF A NODE: the state of each number field being typed into, and the last reading.
#[derive(Default)]
pub(crate) struct NodeCard {
    fields: HashMap<egui::Id, FieldState>,
    memory: CardMemory,
}

impl NodeCard {
    /// The card of `node`, drawn; what the person did is asked.
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui, program: &Program, node: &Node, asks: &mut Vec<Ask>) {
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let key = ReadKey { seen: super::tree::seen::SeenKey::of(world), node: node.id };
        let fields = &mut self.fields;
        let reading = self.memory.reading(key, || {
            crate::panels::tree::seen::with_input(world, |input| {
                let card = qymcad_tree::node_card(input, read.derived(), node.id);
                let name = qymcad_tree::node_words(input.doc, node);
                Reading { card, name }
            })
        });
        let heading = reading.card.as_ref().map_or_else(
            || words.say(&qymcad_doc::feature_kind_name(node.kind.code())),
            |card| words.say_key(card.kind),
        );
        let _heading = ui.label(egui::RichText::new(format!("{} {heading}", ph::STACK)).size(super::props::TITLE_SIZE));
        let name = reading.card.as_ref().map_or(&reading.name, |card| &card.name);
        ui.label(egui::RichText::new(words.name(name)).weak().small());
        let Some(card) = reading.card.as_ref() else {
            buttons(ui, program, node, Editing::Command, asks);
            return;
        };
        chain(ui, program, Chain { caption: key!("fp-built-on"), items: &card.built_on });
        chain(ui, program, Chain { caption: key!("fp-dependents"), items: &card.dependents });
        let palette = &world.looks.palette;
        if let Some(Mark::Failed(reason)) = &card.mark {
            ui.separator();
            let notice = Notice { tone: Tone::Error, phrase: reason.clone() };
            let _said = qymcad_ui::say(ui, &notice, NoticeSize::Small, palette, words);
        }
        if card.building == Building::PastBar {
            ui.label(egui::RichText::new(words.say_key(key!("fp-below-rollback"))).weak().small());
        }
        let warned = if let Some(Mark::Warned(said)) = &card.mark { Some(said) } else { None };
        found_words(ui, program, &Found { warned, accept: card.accept.as_ref() }, asks);
        ui.separator();
        buttons(ui, program, node, card.editing, asks);
        if card.numbers.is_empty() {
            return;
        }
        ui.separator();
        ui.strong(words.say_key(key!("fp-params")));
        let rows = named_values(world);
        for number in &card.numbers {
            ui.label(egui::RichText::new(number.label).weak());
            let place = Place { program, rows: &rows };
            card_number(ui, fields, &place, number, asks);
        }
    }
}

/// What a number field of a card stands in: the program and the named values a formula is offered.
pub(super) struct Place<'a> {
    pub(super) program: &'a Program,
    pub(super) rows: &'a [DriverRow],
}

/// The value field of one number of a card (an operation, a datum): its formula or number as typed, judged by the
/// document's own check ([`qymcad_ui::stored_number`]).
pub(super) fn card_number(
    ui: &mut egui::Ui,
    fields: &mut HashMap<egui::Id, FieldState>,
    place: &Place<'_>,
    number: &CardNumber,
    asks: &mut Vec<Ask>,
) {
    let Place { program, rows } = *place;
    let Some(key) = number.key.clone() else { return };
    let world = &program.world;
    let read = world.session.read();
    let doc = read.doc();
    let specs = OpsSettle::new(world.pool.budget());
    let values = DocValues { doc, specs: &specs };
    let value = StoredField {
        key: &key,
        values: &values,
        completion: Completion::Offered(Drivers { rows, view: doc }),
        width: FIELD_WIDTH,
        words: &world.words,
        palette: &world.looks.palette,
    };
    let field_id = egui::Id::new("node-card-field").with(format!("{key:?}"));
    let name_id = field_id.with("name");
    // the value, and under it the name of the number after its caption, judged by the document's check of a name, as
    // the released driver name (`dim_expr_field_in`); the released card laid the field and the name on a line of their
    // own, here the caption of a datum's number stands beside the field, and the caption, the field (140), the caption
    // of the name and the name (100) on one line pass the panel (290); under the field, at 1280 x 800, the name of the
    // offset of a datum plane spans x 1115-1215 of a panel ending at 1272
    let _column = ui.vertical(|ui| {
        let state = fields.entry(field_id).or_insert_with(|| FieldState::new(field_id));
        if let Some(input) = stored_number(ui, state, &value) {
            asks.push(Ask::Operation(OpRequest::Value(ValueOp::SetValue(SetValue { key: key.clone(), input }))));
        }
        let _name = ui.horizontal(|ui| {
            let _driver = ui
                .label(program.world.words.say_key(key!("sk-driver-label")))
                .on_hover_text(program.world.words.say_key(key!("sk-driver-name-hint")));
            let named = fields.entry(name_id).or_insert_with(|| FieldState::new(name_id));
            if let Some(request) = qymcad_ui::stored_name(ui, named, &StoredField { width: NAME_WIDTH, ..value }) {
                asks.push(Ask::Operation(request));
            }
        });
    });
}

/// Edit and delete: the tool that made the node taken again, and the delete asked first. The words of the released
/// cards: what goes is named where the card is of a sketch.
fn buttons(ui: &mut egui::Ui, program: &Program, node: &Node, editing: Editing, asks: &mut Vec<Ask>) {
    let words = &program.world.words;
    let _buttons = ui.horizontal(|ui| {
        let hint = match editing {
            Editing::Command => key!("fp-edit-hint"),
            Editing::Units => key!("fp-import-edit-hint"),
        };
        let edit = ui.button(glyph_words(ph::PENCIL_SIMPLE, &words.say_key(key!("props-edit"))));
        if edit.on_hover_text(words.say_key(hint)).clicked() {
            asks.push(Ask::Tool(ToolAsk::Request {
                request: ToolRequest::Reopen(ReopenTarget::Node(node.id)),
                origin: Origin::Properties,
            }));
        }
        let (goes, delete) = if let FeatureKind::Sketch(sketch) = node.kind {
            (AnyId::Sketch(sketch), key!("act-delete-sketch"))
        } else {
            (AnyId::Node(node.id), key!("props-delete"))
        };
        if ui.button(glyph_words(ph::TRASH, &words.say_key(delete))).clicked() {
            // a sketch goes as the sketch the tree and the view pick, what is built on it named by the question
            let picked = Picked::whole(ItemRef::Record(goes));
            asks.push(Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![picked])));
            asks.push(Ask::Delete(DeleteAsk::Ask));
        }
    });
}

/// What the last rebuild said of a node: its yellow words and the request that accepts what it found by place.
pub(super) struct Found<'a> {
    pub(super) warned: Option<&'a Phrase>,
    pub(super) accept: Option<&'a OpRequest>,
}

/// THE YELLOW WORDS OF A NODE'S LAST REBUILD AND ACCEPT, as the released card of an operation and of a sketch said
/// them under their facts (`node_warning_props`): the words in the voice's warning, the button that accepts the
/// references found by place as they stand.
pub(super) fn found_words(ui: &mut egui::Ui, program: &Program, found: &Found<'_>, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let words = &world.words;
    if let Some(said) = found.warned {
        ui.separator();
        let notice = Notice { tone: Tone::Warning, phrase: said.clone() };
        let _said = qymcad_ui::say(ui, &notice, NoticeSize::Small, &world.looks.palette, words);
    }
    if let Some(accept) = found.accept {
        let button = ui
            .button(glyph_words(ph::CHECK, &words.say_key(key!("props-accept-place"))))
            .on_hover_text(words.say_key(key!("props-accept-place-hint")));
        if button.clicked() {
            asks.push(Ask::Operation(accept.clone()));
        }
    }
}

/// A list of records under its caption.
#[derive(Clone, Copy)]
pub(super) struct Chain<'a> {
    pub(super) caption: qymcad_phrase::Key,
    pub(super) items: &'a [DisplayName],
}

/// The caption of a list of records and the records by name, one a line; nothing for an empty list.
pub(super) fn chain(ui: &mut egui::Ui, program: &Program, chain: Chain<'_>) {
    if chain.items.is_empty() {
        return;
    }
    let words = &program.world.words;
    ui.label(egui::RichText::new(words.say_key(chain.caption)).small().weak());
    for item in chain.items {
        ui.label(format!("  {} {}", ph::DOT, words.name(item)));
    }
}
