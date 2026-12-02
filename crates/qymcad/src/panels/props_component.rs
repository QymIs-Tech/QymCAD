//! THE CARD OF A COMPONENT in the properties, as the released card read it: its name (typed for a part or an assembly,
//! the document's own for the root), whether it is the one worked in with the way inside or one level up, what it
//! holds, where it stands in its parent as seen - a coordinate along each of the parent's axes typed, a turn by an
//! angle about one of them through the parent's origin, the way back to the origin - and whether it is fixed there,
//! the faces of other parts its sketches stand on with the way to break each, and its removal. What it says is
//! `qymcad_tree::component_card`'s, read once for a revision; each change is one request of the session, one step.

use qymcad_ui::glyph_words;
use std::collections::HashMap;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, Axis3, ComponentRec, Grounding, Id, ItemRef, Placements};
use qymcad_math::{Angle, AxisLine, Placement, Point3};
use qymcad_notice::Notice;
use qymcad_ops::{AssemblyOp, ContextPath, OpRequest, PlaceComponent, PlacementField, placement_spec};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_session::ContextChange;
use qymcad_tree::{ComponentCard, Naming, Placed, Standing};
use qymcad_ui::{FieldState, TypedName};

use super::props::{Laid, NumberLook, TITLE_SIZE, TypedThree, Typing, name_field, typed_number, typed_three};
use crate::ask::{Ask, DeleteAsk};
use crate::program::Program;

/// The width of a number field of the place, points: three of them stand on one line of the panel.
const PLACE_WIDTH: f32 = 60.0;

/// THE CARD OF A COMPONENT: its reading for the revision it was read in, the angle the turn buttons turn by, and the
/// state of its number fields.
#[derive(Default)]
pub(super) struct ComponentCardState {
    read: Option<CardReading>,
    /// The angle the turn buttons turn by, deg: kept while the program runs, 0 at its start, as the released field.
    turn: f64,
    fields: HashMap<egui::Id, FieldState>,
}

/// The card of a component as last read, kept while the document, its derived data and the component stay as they
/// were: a frame at rest walks neither the bodies nor the timeline.
struct CardReading {
    key: ReadKey,
    card: ComponentCard,
}

/// What a reading of the card was read for: the revision, the context worked in with it (stepping in changes where
/// the component stands), and the component.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ReadKey {
    seen: super::tree::seen::SeenKey,
    component: Id<ComponentRec>,
}

/// How much of the card of a component is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardShows {
    /// The whole card: a component selected.
    Whole,
    /// Its head alone, the name and the way up: the component worked in with nothing selected, whose place in its
    /// parent is not what is worked on there.
    Head,
}

/// The card asked for: of which component, and how much of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct CardOf {
    /// The component.
    pub(super) component: Id<ComponentRec>,
    /// How much of its card.
    pub(super) part_shown: CardShows,
}

impl ComponentCardState {
    /// THE CARD OF A COMPONENT, drawn as `of` asks and answered: what the person changed, as requests.
    pub(super) fn draw(
        &mut self,
        ui: &mut egui::Ui,
        program: &Program,
        of: CardOf,
        typing: &mut Option<Typing>,
    ) -> Vec<Ask> {
        let CardOf { component, part_shown } = of;
        let world = &program.world;
        let words = &world.words;
        let mut asks = Vec::new();
        let card = {
            let key = ReadKey { seen: super::tree::seen::SeenKey::of(world), component };
            match self.read.take() {
                Some(kept) if kept.key == key => Some(kept),
                Some(_) | None => super::tree::seen::with_input(world, |input| {
                    qymcad_tree::component_card(input, component).map(|card| CardReading { key, card })
                }),
            }
        };
        let Some(reading) = card else { return asks };
        let card = &reading.card;
        let _title = ui.label(
            egui::RichText::new(glyph_words(ph::CUBE_TRANSPARENT, &words.say_key(key!("props-component"))))
                .size(TITLE_SIZE),
        );
        let shown = words.name(&card.name);
        match card.naming {
            // the root is the document's frame: its name is the document's own, shown small and not typed
            Naming::Fixed => {
                ui.label(egui::RichText::new(shown.as_str()).weak().small());
            }
            Naming::Typed => {
                let item = ItemRef::Record(AnyId::Component(component));
                if let Some(typed) = name_field(ui, words, typing, item, &shown) {
                    let named = super::tree::Typed {
                        item,
                        name: TypedName { text: &typed, shown: &shown },
                        names: &|name| words.name(name),
                    };
                    asks.extend(super::tree::typed_rename(world.session.read().doc(), &named).map(Ask::Operation));
                }
            }
        }
        match card.standing {
            Standing::Worked => {
                ui.label(egui::RichText::new(words.say_key(key!("comp-active-context"))).weak());
                if card.placed.is_some() && ui.button(words.say_key(key!("comp-go-up"))).clicked() {
                    asks.push(Ask::Navigate(ContextChange::Leave));
                }
            }
            Standing::Aside => {
                ui.label(egui::RichText::new(words.say_key(key!("comp-not-active"))).weak());
                if ui.button(glyph_words(ph::CUBE, &words.say_key(key!("props-enter-component")))).clicked() {
                    let path = ContextPath::to_component(world.session.read().doc(), component);
                    asks.push(Ask::Navigate(ContextChange::To(path)));
                }
            }
        }
        if part_shown == CardShows::Head {
            self.read = Some(reading);
            return asks;
        }
        let counts = Phrase::new(key!("comp-counts"))
            .with("sk", Arg::count(card.sketches))
            .with("ft", Arg::count(card.operations));
        ui.label(words.say(&counts));
        if let Some(placed) = card.placed {
            self.place(ui, program, &Placing { component, placed }, &mut asks);
        }
        if !card.refs.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(words.say_key(key!("comp-external-refs"))).strong());
            for on in &card.refs {
                let _ref = ui.horizontal(|ui| {
                    let what = match on.what {
                        qymcad_tree::RefKind::Face => key!("comp-on-face-of"),
                        qymcad_tree::RefKind::Edge => key!("comp-on-edge-of"),
                        qymcad_tree::RefKind::Vertex => key!("comp-on-vertex-of"),
                        qymcad_tree::RefKind::Body => key!("comp-on-body-of"),
                        qymcad_tree::RefKind::Sketch => key!("comp-on-sketch-of"),
                    };
                    let face = Phrase::new(what).with("name", Arg::from(on.on.clone()));
                    ui.label(egui::RichText::new(words.say(&face)).small());
                    // not a deletion, which would leave a sketch on another part's face: the sketches reading the face
                    // are seated on a plane frozen where it was, and the line says how many
                    let broken = ui.small_button(ph::X).on_hover_text(words.say_key(key!("comp-break-ref-hint")));
                    if broken.clicked() {
                        asks.push(Ask::Operation(OpRequest::Assembly(AssemblyOp::BreakExternalRef(on.reference))));
                        let said = Phrase::new(key!("comp-ref-broken")).with("n", Arg::count(on.sketches));
                        asks.push(Ask::Say(Notice { tone: Tone::Warning, phrase: said }));
                    }
                });
            }
        }
        ui.separator();
        // removing a part from an assembly takes it whole, with everything in it, after the one question; the root is
        // the document itself and is not removed
        if card.placed.is_some()
            && ui.button(glyph_words(ph::TRASH, &words.say_key(key!("props-delete-component")))).clicked()
        {
            asks.push(Ask::Delete(DeleteAsk::Ask));
        }
        self.read = Some(reading);
        asks
    }

    /// WHERE THE COMPONENT STANDS in its parent as seen (where the joints solved it, else where it was placed): a
    /// coordinate along each axis typed, a turn by the angle typed about an axis through the parent's origin, the way
    /// back to the origin, and whether it is fixed there. Each is one step.
    fn place(&mut self, ui: &mut egui::Ui, program: &Program, placing: &Placing, asks: &mut Vec<Ask>) {
        let Placing { component, placed } = *placing;
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let Some(record) = read.doc().component(component) else { return };
        let placement = read.derived().assembly().placement_of(record);
        let place = |placement: Placement| {
            Ask::Operation(OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component, placement })))
        };
        ui.separator();
        ui.label(egui::RichText::new(words.say_key(key!("comp-placement"))).strong());
        let shift = TypedThree {
            of: egui::Id::new("component-shift").with(component),
            now: placement.shift,
            spec: |axis| placement_spec(PlacementField::Shift(axis)),
            words: Axis3::ALL.map(Axis3::word),
            laid: Laid::OneLine,
            width: PLACE_WIDTH,
            program,
        };
        if let Some(shift) = typed_three(ui, &mut self.fields, &shift) {
            asks.push(place(Placement { shift, ..placement }));
        }
        let _turn = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("comp-rotation")));
            let id = egui::Id::new("component-turn");
            let state = self.fields.entry(id).or_insert_with(|| FieldState::new(id));
            // the spec of a turn is the same about every axis
            let spec = placement_spec(PlacementField::Turn(Axis3::X));
            if let Some(value) =
                typed_number(ui, state, &NumberLook { value: self.turn, spec, width: PLACE_WIDTH, program })
            {
                self.turn = value;
            }
            for axis in Axis3::ALL {
                if ui.button(format!("{}{}", ph::ARROW_CLOCKWISE, words.say_key(axis.word()))).clicked() {
                    // about the parent's axis through its origin, the whole placement turned, as the released turn
                    let line = AxisLine { origin: Point3::ORIGIN, direction: axis.unit() };
                    asks.push(place(placement.then(Placement::about_line(line, Angle::degrees(self.turn)))));
                }
            }
        });
        let _fixed = ui.horizontal(|ui| {
            if ui.button(words.say_key(key!("comp-reset-placement"))).clicked() {
                asks.push(place(Placement::IDENTITY));
            }
            let mut grounded = placed.grounding == Grounding::Grounded;
            let ticked = ui
                .checkbox(&mut grounded, words.say_key(key!("comp-grounded")))
                .on_hover_text(words.say_key(key!("comp-grounded-hint")));
            // the one door of grounding, its words said as the ground tool and the list of grounding say them
            if ticked.changed()
                && let Some(turned) = qymcad_assembly::grounding_turned(read.doc(), component)
            {
                asks.push(Ask::Operation(turned.request));
                asks.push(Ask::Say(turned.said));
            }
        });
    }
}

/// A component placed in a parent, as its card read it.
#[derive(Clone, Copy)]
struct Placing {
    component: Id<ComponentRec>,
    placed: Placed,
}
