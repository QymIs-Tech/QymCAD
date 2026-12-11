//! THE PROGRAM'S OWN CARDS in the place of the cards: with nothing picked, the title, the hint to pick in the tree and
//! a new sketch on a base plane; a body picked, its name, what it is built on, its colour, its size and its deletion;
//! any other record picked, its name with the way back into the tool that made a node. The workbenches' cards stand
//! beside them through the registry's adapter.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, BasePlane, BodyRef, ComponentRec, Id, ItemRef};
use qymcad_math::Rgb;
use qymcad_ops::{BodyLook, FeatureOp, LookColour, OpRequest};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_rebuild::BodyKey;
use qymcad_shell::{Card, CardKey, CardSpec, Live, PanelView};
use qymcad_tool::Origin;
use qymcad_ui::glyph_words;
use qymcad_ui::{FieldEvent, FieldState, NumberEvent, NumberView, Step, TypedName};
use qymcad_value::ValueSpec;

use super::props_component::{CardOf, CardShows};
use crate::ask::Ask;
use crate::program::Program;

/// The size of the title of the properties, points: larger than a heading, as the old panel's title read.
pub(super) const TITLE_SIZE: f32 = 18.0;

/// The program's cards.
pub(crate) fn cards() -> Vec<CardSpec<Ask>> {
    vec![
        CardSpec { key: CardKey::new("program.nothing"), card: Box::new(NothingCard) },
        CardSpec { key: CardKey::new("program.picked"), card: Box::new(PickedCard::default()) },
    ]
}

/// THE PROPERTIES WITH NOTHING PICKED: the title, the hint, a new sketch on a base plane of the context.
struct NothingCard;

impl Card<Ask> for NothingCard {
    fn wanted(&self, view: &dyn PanelView) -> Live {
        match Program::of(view) {
            Some(program)
                if program.world.in_cad()
                    && program.world.session.read().selection().is_empty()
                    && program.world.sketch().is_none()
                    && worked_in_unpicked(program).is_none() =>
            {
                Live::Wanted
            }
            Some(_) | None => Live::Absent,
        }
    }

    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let read = world.session.read();
        let doc = read.doc();
        let words = &world.words;
        let _title = ui.label(egui::RichText::new(words.say_key(key!("props-title"))).size(TITLE_SIZE).weak());
        let _hint = ui.weak(words.say_key(key!("props-pick-in-tree")));
        ui.separator();
        new_sketch_on(ui, program, qymcad_ops::component_worked_in(doc, read.context()))
    }
}

/// THE PART OR ASSEMBLY WORKED IN, when nothing is picked, no sketch is open and it is not the root: its own card is
/// shown, the name typed in place. Reported behaviour: in a part with nothing selected, the properties were not the
/// part's and its name could not be given at once.
fn worked_in_unpicked(program: &Program) -> Option<Id<ComponentRec>> {
    let read = program.world.session.read();
    if !read.selection().is_empty() || program.world.sketch().is_some() {
        return None;
    }
    let doc = read.doc();
    let worked = qymcad_ops::component_worked_in(doc, read.context());
    (worked != doc.root()).then_some(worked)
}

/// A NEW SKETCH ON A BASE PLANE of `part`: the caption and a button for each plane.
fn new_sketch_on(ui: &mut egui::Ui, program: &Program, part: Id<ComponentRec>) -> Vec<Ask> {
    let words = &program.world.words;
    let mut asks = Vec::new();
    let _head = ui.label(words.say_key(key!("props-new-sketch-on")));
    let _row = ui.horizontal(|ui| {
        for base in BasePlane::ALL {
            let caption = match base {
                BasePlane::Xy => key!("plane-xy-table"),
                BasePlane::Xz => key!("plane-xz-front"),
                BasePlane::Yz => key!("plane-yz-side"),
            };
            if ui.button(words.say_key(caption)).clicked() {
                asks.push(Ask::Operation(qymcad_tree::sketch_on_base_plane(part, base)));
            }
        }
    });
    asks
}

/// WHAT IS PICKED: a body by its own card, any other record by name.
struct PickedCard {
    /// The name being typed into the name field of a body.
    typing: Option<Typing>,
    /// The card of a node of the timeline.
    node: super::props_node::NodeCard,
    /// What the card a workbench declares for a record of its own keeps between frames.
    record: qymcad_ui::DeclaredState,
    /// The card of a body last read and what it was read for.
    body_read: Option<BodyReading>,
    /// The card of a component.
    component: super::props_component::ComponentCardState,
    /// The card of a datum.
    datum: super::props_datum::DatumCardState,
}

/// THE CARD OF A BODY AS LAST READ ([`qymcad_tree::body_card`]: its name, what it is built on and what is built on
/// it, its size and triangles), kept while the document, its derived data and the body stay as they were: a frame at
/// rest walks neither the bodies nor the timeline.
struct BodyReading {
    /// What it was read for.
    key: BodyReadKey,
    /// The card.
    card: qymcad_tree::BodyCard,
}

/// What a reading of the card of a body was read for: the revision and the body.
#[derive(Clone, Copy, PartialEq, Eq)]
struct BodyReadKey {
    seen: super::tree::seen::SeenKey,
    body: BodyRef,
}

impl Default for PickedCard {
    fn default() -> PickedCard {
        PickedCard {
            typing: None,
            node: super::props_node::NodeCard::default(),
            record: qymcad_ui::DeclaredState::new(egui::Id::new("record-card")),
            body_read: None,
            component: super::props_component::ComponentCardState::default(),
            datum: super::props_datum::DatumCardState::default(),
        }
    }
}

/// A name typed into the name field of a card: a body's, a component's.
pub(super) struct Typing {
    /// What is named.
    of: ItemRef,
    /// The name the field was filled with: a name given elsewhere (the row in the tree) fills it again.
    from: String,
    /// What is typed.
    typed: String,
}

/// THE NAME FIELD OF A CARD: the caption and the name of `of` as `shown`, typed in place; what is typed when the field
/// is left (the rename it asks is [`super::tree::typed_rename`]'s), none on Esc.
pub(super) fn name_field(
    ui: &mut egui::Ui,
    words: &qymcad_words::Words,
    typing: &mut Option<Typing>,
    of: ItemRef,
    shown: &str,
) -> Option<String> {
    if typing.as_ref().is_none_or(|typing| typing.of != of || typing.from != shown) {
        *typing = Some(Typing { of, from: shown.to_owned(), typed: shown.to_owned() });
    }
    ui.horizontal(|ui| {
        ui.label(words.say_key(key!("pp-name")));
        let typing = typing.as_mut()?;
        let field = ui.add(egui::TextEdit::singleline(&mut typing.typed).desired_width(f32::INFINITY));
        // Esc gives the name back, as every field of the program cancels: the toolkit lets the focus go on Esc too
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            shown.clone_into(&mut typing.typed);
            return None;
        }
        field.lost_focus().then(|| typing.typed.clone())
    })
    .inner
}

impl Card<Ask> for PickedCard {
    fn wanted(&self, view: &dyn PanelView) -> Live {
        match Program::of(view) {
            Some(program)
                if program.world.in_cad()
                    && ((!program.world.session.read().selection().is_empty()
                        && !a_part_of_a_body(program)
                        && !of_the_sketch_open(program))
                        || worked_in_unpicked(program).is_some()) =>
            {
                Live::Wanted
            }
            Some(_) | None => Live::Absent,
        }
    }

    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        if let Some(part) = worked_in_unpicked(program) {
            let head = CardOf { component: part, part_shown: CardShows::Head };
            let mut asks = self.component.draw(ui, program, head, &mut self.typing);
            ui.separator();
            asks.extend(new_sketch_on(ui, program, part));
            return asks;
        }
        let world = &program.world;
        let read = world.session.read();
        let doc = read.doc();
        let mut asks = Vec::new();
        let items: Vec<ItemRef> = read.selection().items().iter().map(|picked| picked.item).collect();
        if let [ItemRef::Body(body)] = items.as_slice() {
            self.body(ui, program, *body, &mut asks);
            return asks;
        }
        if let [ItemRef::Record(AnyId::Component(component))] = items.as_slice() {
            let whole = CardOf { component: *component, part_shown: CardShows::Whole };
            return self.component.draw(ui, program, whole, &mut self.typing);
        }
        if let [ItemRef::Record(record)] = items.as_slice()
            && let Some(datum) = qymcad_doc::DatumRec::of(*record)
        {
            return self.datum.draw(ui, program, datum, &mut self.typing);
        }
        // a record a workbench shows a card of its own for (a sketch not open, as the released panel of a sketch read)
        if let [ItemRef::Record(record)] = items.as_slice()
            && let Some(card) = world.with_bench(&crate::program::tool::held_records(&program.hand.tools), |view| {
                world.registry.record_card(*record, view)
            })
        {
            let events = super::bench::with_look(program, |look| {
                qymcad_ui::declared_card(ui, &card.item, look, &mut self.record)
            });
            let mut asks = super::bench::asks_of(&card.bench, events);
            // under a sketch's card, what its node's last rebuild said, as the released card of a sketch said it
            if let AnyId::Sketch(sketch) = *record
                && let Some(found) = qymcad_tree::sketch_found(doc, read.derived(), sketch)
            {
                let seen = super::props_node::Found { warned: found.warned.as_ref(), accept: found.accept.as_ref() };
                super::props_node::found_words(ui, program, &seen, &mut asks);
            }
            return asks;
        }
        // any other sketch picked in the tree or the view is shown by the card of the node that lays it: what it is
        // built on, what is built on it, edit and delete
        let node_of_sketch = |sketch| qymcad_doc::node_holding(doc, AnyId::Sketch(sketch)).map(|node| node.id);
        let node = match items.as_slice() {
            [ItemRef::Record(AnyId::Node(node))] => Some(*node),
            [ItemRef::Record(AnyId::Sketch(sketch))] => node_of_sketch(*sketch),
            _ => None,
        };
        if let Some(record) = node.and_then(|node| doc.node(node)) {
            self.node.draw(ui, program, record, &mut asks);
            return asks;
        }
        let _title = ui.label(egui::RichText::new(world.words.say_key(key!("props-title"))).size(TITLE_SIZE));
        for item in items {
            let ItemRef::Record(id) = item else { continue };
            let name = world.words.name(&crate::panels::tree::record_name(world, id));
            let _row = ui.horizontal(|ui| {
                ui.label(name);
                if let AnyId::Node(node) = id
                    && ui.button(glyph_words(ph::PENCIL_SIMPLE, &world.words.say_key(key!("props-edit")))).clicked()
                {
                    asks.extend(crate::panels::tree::reopened(read.doc(), node, Origin::Properties));
                }
            });
        }
        asks
    }
}

/// WHETHER A FACE, AN EDGE OR A VERTEX OF A BODY IS PICKED ALONE: the card of the Part for it stands alone then, as the
/// released panel showed the face, the edge or the vertex without the card of its body above it.
fn a_part_of_a_body(program: &Program) -> bool {
    matches!(
        program.world.session.read().selection().items(),
        [qymcad_select::Picked { item: ItemRef::Body(_), sub: Some(_) }]
    )
}

/// Whether every record picked is of the sketch open: the panel is then the sketch's card alone, as the released panel
/// kept it while the curves were picked (their count is said by the bar). Read under a selection that is not empty.
fn of_the_sketch_open(program: &Program) -> bool {
    let Some(open) = program.world.sketch() else { return false };
    let read = program.world.session.read();
    let doc = read.doc();
    read.selection().items().iter().all(|picked| match picked.item {
        ItemRef::Record(record) => doc.sketch_of(record) == Some(open),
        ItemRef::Body(_) | ItemRef::Laid(_) => false,
    })
}

impl PickedCard {
    /// THE CARD OF A BODY: the title, its name, what it is built on, its colour with the way back to the scheme's, its
    /// size and triangles, and its deletion with the chain that builds it.
    fn body(&mut self, ui: &mut egui::Ui, program: &Program, body: BodyRef, asks: &mut Vec<Ask>) {
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let doc = read.doc();
        let Some(derived) = read.derived().body(BodyKey::from(body)) else { return };
        let part = derived.owner;
        let _title = ui.label(
            egui::RichText::new(glyph_words(ph::CUBE, &words.say_key(key!("mesh-props-title")))).size(TITLE_SIZE),
        );
        let key = BodyReadKey { seen: super::tree::seen::SeenKey::of(world), body };
        let reading = match self.body_read.take() {
            Some(kept) if kept.key == key => Some(kept),
            Some(_) | None => super::tree::seen::with_input(world, |input| {
                qymcad_tree::body_card(input, read.derived(), body).map(|card| BodyReading { key, card })
            }),
        };
        let Some(reading) = reading else { return };
        let shown = words.name(&reading.card.name);
        if let Some(typed) = name_field(ui, words, &mut self.typing, ItemRef::Body(body), &shown) {
            // the one rename of a body, as the rename of its row in the tree
            let named = super::tree::Typed {
                item: ItemRef::Body(body),
                name: TypedName { text: &typed, shown: &shown },
                names: &|name| words.name(name),
            };
            asks.extend(super::tree::typed_rename(doc, &named).map(Ask::Operation));
        }
        super::props_node::chain(
            ui,
            program,
            super::props_node::Chain { caption: key!("fp-built-on"), items: &reading.card.built_on },
        );
        super::props_node::chain(
            ui,
            program,
            super::props_node::Chain { caption: key!("fp-dependents"), items: &reading.card.dependents },
        );
        ui.separator();
        // the colour the view paints the part in: kept for it, else the colour of its turn
        let colour = doc.colours().of_part(part, doc.components());
        let _colour = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("mesh-colour")));
            let mut picked = [colour.r, colour.g, colour.b];
            if ui.color_edit_button_srgb(&mut picked).changed() {
                let [r, g, b] = picked;
                asks.push(look(BodyLook { body, colour: LookColour::Set(Rgb { r, g, b }), visibility: None }));
            }
            let reset = ui.button(words.say_key(key!("mesh-colour-reset")));
            if reset.on_hover_text(words.say_key(key!("mesh-colour-reset-hint"))).clicked() {
                asks.push(look(BodyLook { body, colour: LookColour::Palette, visibility: None }));
            }
        });
        match reading.card.size {
            Some(size) => {
                let sides = words.sides(&[size.x, size.y, size.z]);
                let _size = ui.label(words.say(&Phrase::new(key!("mesh-size")).with("v", Arg::Text(sides))));
            }
            // a body with no triangles, as the released card said it
            None => {
                let _empty = ui.weak(words.say_key(key!("mesh-empty")));
            }
        }
        let _tris = ui.weak(words.say(&Phrase::new(key!("mesh-tris-n")).with("n", Arg::count(reading.card.triangles))));
        ui.separator();
        if ui.button(glyph_words(ph::TRASH, &words.say_key(key!("mesh-delete")))).clicked() {
            // the one question before a delete, about the body selected, as every door of a delete asks it
            asks.push(Ask::Delete(crate::ask::DeleteAsk::Ask));
        }
        self.body_read = Some(reading);
    }
}

/// A change of a body's look as an operation.
fn look(look: BodyLook) -> Ask {
    Ask::Operation(OpRequest::Feature(FeatureOp::SetBodyLook(look)))
}

/// What a number typed on a card is drawn with: the number shown, what it may be, the width of its field.
pub(super) struct NumberLook<'a> {
    pub(super) value: f64,
    pub(super) spec: ValueSpec,
    pub(super) width: f32,
    pub(super) program: &'a Program,
}

/// A NUMBER TYPED ON A CARD through the one value field (the place of a component, a datum given outright): the number
/// set, if any, and the field's state followed as the field asks (a commit or Esc ends the edit, so what the document
/// holds shows again).
pub(super) fn typed_number(ui: &mut egui::Ui, state: &mut FieldState, look: &NumberLook<'_>) -> Option<f64> {
    let world = &look.program.world;
    let view = NumberView {
        field: state,
        value: look.value,
        spec: look.spec,
        step: Step::None,
        width: look.width,
        words: &world.words,
        palette: &world.looks.palette,
    };
    match qymcad_ui::number_field(ui, &view) {
        NumberEvent::Typing(next) => {
            *state = next;
            None
        }
        NumberEvent::Set(value) => {
            state.follow(&FieldEvent::Cancel);
            Some(value)
        }
        NumberEvent::Cancel => {
            state.follow(&FieldEvent::Cancel);
            None
        }
        NumberEvent::None => None,
    }
}

/// Three numbers typed along X, Y, Z through the one value field: the id their fields hang on, the numbers as they
/// stand, what each may be, the words before them, how they are laid, the width of a field.
pub(super) struct TypedThree<'a> {
    pub(super) of: egui::Id,
    pub(super) now: qymcad_math::Vec3,
    pub(super) spec: fn(qymcad_doc::Axis3) -> ValueSpec,
    pub(super) words: [qymcad_phrase::Key; 3],
    pub(super) laid: Laid,
    pub(super) width: f32,
    pub(super) program: &'a Program,
}

/// How three numbers are laid: on one line, or a line each.
#[derive(Clone, Copy)]
pub(super) enum Laid {
    OneLine,
    LineEach,
}

/// THREE NUMBERS TYPED ON A CARD along X, Y, Z (the shift of a component, the point and normal of a datum given
/// outright), each its word and its field: the three as they stand once one of them is set.
pub(super) fn typed_three(
    ui: &mut egui::Ui,
    fields: &mut std::collections::HashMap<egui::Id, FieldState>,
    three: &TypedThree<'_>,
) -> Option<qymcad_math::Vec3> {
    let words = &three.program.world.words;
    let mut typed = None;
    let mut one = |ui: &mut egui::Ui, axis: qymcad_doc::Axis3, word: qymcad_phrase::Key| {
        ui.label(words.say_key(word));
        let id = three.of.with(axis);
        let state = fields.entry(id).or_insert_with(|| FieldState::new(id));
        let look = NumberLook {
            value: axis.of(three.now),
            spec: (three.spec)(axis),
            width: three.width,
            program: three.program,
        };
        if let Some(value) = typed_number(ui, state, &look) {
            typed = Some(axis.with(three.now, value));
        }
    };
    match three.laid {
        Laid::OneLine => {
            let _line = ui.horizontal(|ui| {
                for (axis, word) in qymcad_doc::Axis3::ALL.into_iter().zip(three.words) {
                    one(ui, axis, word);
                }
            });
        }
        Laid::LineEach => {
            for (axis, word) in qymcad_doc::Axis3::ALL.into_iter().zip(three.words) {
                let _line = ui.horizontal(|ui| one(ui, axis, word));
            }
        }
    }
    typed
}
