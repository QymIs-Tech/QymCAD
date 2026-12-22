//! THE CARD OF A PICKED DATUM in the properties - a work plane, a datum axis, a datum point - as the released cards
//! read them: the title, the name typed in place, the operations that take it, how it is placed with its numbers,
//! where it stands, a new sketch on a plane, and its deletion. What it says is `qymcad_tree`'s (`plane_card`,
//! `axis_card`, `point_card`), read once for a revision.
//!
//! A switch of how it is placed, a base plane, a point an axis runs through, the point and normal of a plane given
//! outright and the direction of an axis set along a world axis are each one change of the datum
//! (`qymcad_tree::datum_change`), one step. A number the document keeps as a value - an offset, the turn of a plane,
//! a coordinate of an axis or a point - is the program's value field, a formula allowed. A face for a plane is picked
//! in the view as the released card picked it ([`super::plane_face`]). A new sketch is the Sketch command with the
//! plane picked, which lays the sketch on it at once.

use qymcad_ui::glyph_words;
use std::collections::HashMap;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, Axis3, AxisRec, BasePlane, DatumNumber, DatumRec, Id, ItemRef, PlaneRec, PointRec};
use qymcad_math::{Point3, Vec3};
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, Precision, key};
use qymcad_scheme::Role;
use qymcad_tool::Origin;
use qymcad_tree::{
    AxisCard, AxisChange, AxisFrom, CardNumber, DatumAt, DatumChange, PlaneAt, PlaneCard, PlaneChange, PlaneFrom,
    PointCard, PointChoice, Through,
};
use qymcad_ui::{ChoiceList, FieldState, Labelled, Offer, choice};
use qymcad_value::{Code, code};

use super::props::{Laid, TITLE_SIZE, TypedThree, Typing, name_field, typed_three};
use super::props_node::{Chain, Place, card_number, chain};
use crate::ask::{Ask, DeleteAsk, PlaneFaceAsk};
use crate::program::Program;

/// The width of a number of a datum given outright, points: the released field of a coordinate.
const NUMBER_WIDTH: f32 = 80.0;

/// The Sketch command of the Part, which lays a sketch on the plane picked.
const PART_SKETCH: Code = code!("sketch");

/// THE CARD OF A DATUM: its reading for the revision it was read in, the state of its number fields, and the axis
/// asked to run through two points while fewer than two were there to take.
#[derive(Default)]
pub(super) struct DatumCardState {
    read: Option<DatumReading>,
    fields: HashMap<egui::Id, FieldState>,
    wants_points: Option<Id<AxisRec>>,
}

/// The card of a datum as last read, kept while the document, its derived data and the datum stay as they were.
struct DatumReading {
    key: ReadKey,
    card: DatumCard,
}

/// What a reading of the card was read for: the revision and the datum.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ReadKey {
    seen: super::tree::seen::SeenKey,
    datum: DatumRec,
}

/// What the card of a datum says, by the kind of the datum.
enum DatumCard {
    Plane(PlaneCard),
    Axis(AxisCard),
    Point(PointCard),
}

/// The head of a datum's card: its icon and title, the datum, its name and the operations that take it.
struct Head<'a> {
    icon: &'static str,
    title: Key,
    datum: AnyId,
    name: &'a DisplayName,
    dependents: &'a [DisplayName],
}

impl DatumCardState {
    /// THE CARD OF `datum` (a plane, an axis or a point), drawn and answered: what the person changed, as asks.
    pub(super) fn draw(
        &mut self,
        ui: &mut egui::Ui,
        program: &Program,
        datum: DatumRec,
        typing: &mut Option<Typing>,
    ) -> Vec<Ask> {
        let world = &program.world;
        let mut asks = Vec::new();
        let reading = {
            let read = world.session.read();
            let key = ReadKey { seen: super::tree::seen::SeenKey::of(world), datum };
            match self.read.take() {
                Some(kept) if kept.key == key => Some(kept),
                Some(_) | None => super::tree::seen::with_input(world, |input| {
                    let derived = read.derived();
                    let card = match datum {
                        DatumRec::Plane(plane) => qymcad_tree::plane_card(input, derived, plane).map(DatumCard::Plane),
                        DatumRec::Axis(axis) => qymcad_tree::axis_card(input, derived, axis).map(DatumCard::Axis),
                        DatumRec::Point(point) => qymcad_tree::point_card(input, derived, point).map(DatumCard::Point),
                    };
                    card.map(|card| DatumReading { key, card })
                }),
            }
        };
        let Some(reading) = reading else { return asks };
        let mut drawn = Drawn { program, datum: datum.id(), typing };
        match &reading.card {
            DatumCard::Plane(card) => self.plane(ui, &mut drawn, card, &mut asks),
            DatumCard::Axis(card) => self.axis(ui, &mut drawn, card, &mut asks),
            DatumCard::Point(card) => self.point(ui, &mut drawn, card, &mut asks),
        }
        self.read = Some(reading);
        asks
    }

    /// THE CARD OF A WORK PLANE: how it is placed - given outright, offset from a base plane, offset from a face - with
    /// its numbers, where it stands, a new sketch on it and its deletion.
    fn plane(&mut self, ui: &mut egui::Ui, drawn: &mut Drawn<'_, '_>, card: &PlaneCard, asks: &mut Vec<Ask>) {
        let program = drawn.program;
        let words = &program.world.words;
        let head = Head {
            icon: ph::PROJECTOR_SCREEN,
            title: key!("pp-title"),
            datum: drawn.datum,
            name: &card.name,
            dependents: &card.dependents,
        };
        head_of(ui, program, &head, drawn.typing, asks);
        let plane = card.plane;
        let change = |to: PlaneChange| DatumChange::Plane { plane, to };
        let _kind = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("pp-kind")));
            let now = match card.from {
                PlaneFrom::Manual { .. } => PlanePlaced::ByHand,
                PlaneFrom::Base { .. } => PlanePlaced::FromPlane,
                PlaneFrom::Face { .. } => PlanePlaced::FromFace,
            };
            let ways = [
                Labelled::of_key(PlanePlaced::ByHand, key!("pp-manual")),
                Labelled::of_key(PlanePlaced::FromPlane, key!("pp-from-plane")),
                Labelled::of_key(PlanePlaced::FromFace, key!("pp-from-face")),
            ];
            let list = ChoiceList { id: plane_id(plane, "placed"), current: &now, items: &ways, words };
            match choice(ui, &list) {
                Some(PlanePlaced::ByHand) => changed(program, &change(PlaneChange::Outright), asks),
                Some(PlanePlaced::FromPlane) => {
                    changed(program, &change(PlaneChange::Base(BasePlane::Xy)), asks);
                }
                Some(PlanePlaced::FromFace) => asks.push(Ask::PlaneFace(PlaneFaceAsk::Wait(plane))),
                None => {}
            }
        });
        match &card.from {
            PlaneFrom::Face { of, offset } => {
                let name = of.as_ref().map(|of| words.name(of)).unwrap_or_default();
                let from = Phrase::new(key!("pp-from-body-face")).with("name", Arg::Text(name));
                ui.label(egui::RichText::new(words.say(&from)).weak().small());
                self.offset(ui, program, offset, asks);
                let other = ui.button(glyph_words(ph::SELECTION_PLUS, &words.say_key(key!("props-pick-other-face"))));
                if other.clicked() {
                    asks.push(Ask::PlaneFace(PlaneFaceAsk::Wait(plane)));
                }
                stands(ui, program, Stands::Plane, card.at);
            }
            PlaneFrom::Base { base, offset } => {
                let _base = ui.horizontal(|ui| {
                    ui.label(words.say_key(key!("pp-from")));
                    let bases = BasePlane::ALL.map(|from| Labelled::of_key(from, from.word()));
                    let list = ChoiceList { id: plane_id(plane, "base"), current: base, items: &bases, words };
                    if let Some(from) = choice(ui, &list) {
                        changed(program, &change(PlaneChange::Base(from)), asks);
                    }
                });
                self.offset(ui, program, offset, asks);
                stands(ui, program, Stands::Plane, card.at);
            }
            PlaneFrom::Manual { origin, normal, turn } => {
                let given = PlaneAt { origin: *origin, normal: *normal };
                self.plane_outright(ui, program, &Outright { plane, given, turn }, asks);
            }
        }
        ui.separator();
        // the Sketch command of the workbench worked in; a workbench with none offers the button greyed
        let sketch = crate::program::route::bench_command(&program.world, PART_SKETCH, Origin::Properties);
        let word = glyph_words(ph::PENCIL, &words.say_key(key!("props-new-sketch-here")));
        if ui.add_enabled(sketch.is_some(), egui::Button::new(word)).clicked() {
            asks.extend(sketch);
        }
        delete_button(ui, program, key!("props-delete-plane"), asks);
    }

    /// The offset of a plane from its base plane or face, under its caption.
    fn offset(&mut self, ui: &mut egui::Ui, program: &Program, offset: &CardNumber, asks: &mut Vec<Ask>) {
        let rows = super::named::named_values(&program.world);
        let _offset = ui.horizontal(|ui| {
            ui.label(program.world.words.say_key(key!("pp-offset-mm")));
            card_number(ui, &mut self.fields, &Place { program, rows: &rows }, offset, asks);
        });
    }

    /// A PLANE GIVEN OUTRIGHT: its point and normal typed, X, Y, Z each, its turn about the normal as the value it is
    /// kept as, and the normals of the three base planes a button each.
    fn plane_outright(&mut self, ui: &mut egui::Ui, program: &Program, outright: &Outright<'_>, asks: &mut Vec<Ask>) {
        let words = &program.world.words;
        let Outright { plane, given, turn } = *outright;
        let change = |to: PlaneAt| DatumChange::Plane { plane, to: PlaneChange::At(to) };
        ui.label(words.say_key(key!("pp-origin-mm")));
        let origin = TypedThree {
            of: plane_id(plane, "origin"),
            now: given.origin.to_vec(),
            spec: |axis| qymcad_ops::datum_spec(DatumNumber::At(axis)),
            words: Axis3::ALL.map(Axis3::word),
            laid: Laid::LineEach,
            width: NUMBER_WIDTH,
            program,
        };
        if let Some(typed) = typed_three(ui, &mut self.fields, &origin) {
            changed(program, &change(PlaneAt { origin: Point3::ORIGIN + typed, ..given }), asks);
        }
        ui.separator();
        ui.label(words.say_key(key!("pp-normal")));
        let normal = TypedThree {
            of: plane_id(plane, "normal"),
            now: given.normal,
            spec: |axis| qymcad_ops::datum_spec(DatumNumber::Direction(axis)),
            words: NORMAL,
            laid: Laid::LineEach,
            width: NUMBER_WIDTH,
            program,
        };
        if let Some(typed) = typed_three(ui, &mut self.fields, &normal) {
            changed(program, &change(PlaneAt { normal: typed, ..given }), asks);
        }
        ui.separator();
        let rows = super::named::named_values(&program.world);
        let _turn = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("pp-rot-about-normal")));
            card_number(ui, &mut self.fields, &Place { program, rows: &rows }, turn, asks);
        });
        ui.add_space(6.0);
        let _normals = ui.horizontal(|ui| {
            // as the released card laid them: the table, then XZ and YZ
            for base in BasePlane::ALL {
                let word = if base == BasePlane::Xy { key!("pp-table-xy") } else { base.word() };
                if ui.button(words.say_key(word)).clicked() {
                    changed(program, &change(PlaneAt { normal: base.across().get(), ..given }), asks);
                }
            }
        });
    }

    /// THE CARD OF A DATUM AXIS: how it is placed - by hand, through two datum points - the points it runs through, its
    /// numbers given by hand with the world axes a button each, where it stands, and its deletion.
    fn axis(&mut self, ui: &mut egui::Ui, drawn: &mut Drawn<'_, '_>, card: &AxisCard, asks: &mut Vec<Ask>) {
        let program = drawn.program;
        let words = &program.world.words;
        let head = Head {
            icon: ph::LINE_SEGMENT,
            title: key!("props-datum-axis"),
            datum: drawn.datum,
            name: &card.name,
            dependents: &card.dependents,
        };
        head_of(ui, program, &head, drawn.typing, asks);
        let axis = card.axis;
        let change = |to: AxisChange| DatumChange::Axis { axis, to };
        let two = matches!(card.from, AxisFrom::TwoPoints { .. });
        let _kind = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("pp-kind")));
            let now = match card.from {
                AxisFrom::Manual { .. } => AxisPlaced::ByHand,
                AxisFrom::TwoPoints { .. } => AxisPlaced::TwoPoints,
                AxisFrom::OnBody => AxisPlaced::OnBody,
            };
            let ways = axis_ways(now, card.at);
            let id = egui::Id::new("datum-axis").with(axis).with("placed");
            match choice(ui, &ChoiceList { id, current: &now, items: &ways, words }) {
                Some(AxisPlaced::ByHand) => {
                    changed(program, &change(AxisChange::ByHand), asks);
                    self.wants_points = None;
                }
                Some(AxisPlaced::TwoPoints) => {
                    changed(program, &change(AxisChange::TwoPoints), asks);
                    self.wants_points = Some(axis);
                }
                Some(AxisPlaced::OnBody) | None => {}
            }
        });
        if two {
            self.wants_points = None;
        }
        let asked_two = two || self.wants_points == Some(axis);
        if asked_two && card.points.len() < 2 {
            // the released card said so in the colour of a hint to act, and offered no list
            let tint = qymcad_ui::colour(program.world.looks.palette.colour(Role::HintAction));
            ui.label(egui::RichText::new(words.say_key(key!("dax-need-points"))).color(tint).small());
        }
        match &card.from {
            AxisFrom::TwoPoints { from, to } => {
                if card.points.len() >= 2 {
                    let ends = Ends { axis, from, to, points: &card.points };
                    if let Some(through) = through_picked(ui, program, &ends) {
                        changed(program, &change(AxisChange::Through(through)), asks);
                    }
                }
                stands(ui, program, Stands::Axis, card.at);
            }
            AxisFrom::Manual { origin, direction } => {
                let rows = super::named::named_values(&program.world);
                let place = Place { program, rows: &rows };
                ui.label(words.say_key(key!("pp-origin-mm")));
                self.numbers(ui, &place, &Numbers { numbers: origin, words: Axis3::ALL.map(Axis3::word) }, asks);
                ui.separator();
                ui.label(words.say_key(key!("dax-direction")));
                self.numbers(ui, &place, &Numbers { numbers: direction, words: DIRECTION }, asks);
                along_buttons(ui, program, axis, asks);
            }
            AxisFrom::OnBody => {
                stands(ui, program, Stands::Axis, card.at);
                along_buttons(ui, program, axis, asks);
            }
        }
        ui.separator();
        delete_button(ui, program, key!("props-delete-axis"), asks);
    }

    /// THE CARD OF A DATUM POINT: its coordinates as the values they are kept as (a point at a vertex: where it
    /// stands), and its deletion.
    fn point(&mut self, ui: &mut egui::Ui, drawn: &mut Drawn<'_, '_>, card: &PointCard, asks: &mut Vec<Ask>) {
        let program = drawn.program;
        let words = &program.world.words;
        let head = Head {
            icon: ph::DOT,
            title: key!("datum-point-title"),
            datum: drawn.datum,
            name: &card.name,
            dependents: &card.dependents,
        };
        head_of(ui, program, &head, drawn.typing, asks);
        ui.label(words.say_key(key!("datum-point-coords")));
        let rows = super::named::named_values(&program.world);
        let coordinates = Numbers { numbers: &card.coordinates, words: Axis3::ALL.map(Axis3::word) };
        self.numbers(ui, &Place { program, rows: &rows }, &coordinates, asks);
        if card.coordinates.is_empty()
            && let Some(at) = card.at
        {
            ui.label(egui::RichText::new(released_row(at.to_vec(), Precision::Tenths)).weak().small());
        }
        ui.separator();
        delete_button(ui, program, key!("datum-point-delete"), asks);
    }

    /// Numbers kept as values, X, Y, Z, each in its value field under its word.
    fn numbers(&mut self, ui: &mut egui::Ui, place: &Place<'_>, numbers: &Numbers<'_>, asks: &mut Vec<Ask>) {
        let words = &place.program.world.words;
        for (number, label) in numbers.numbers.iter().zip(&numbers.words) {
            let _row = ui.horizontal(|ui| {
                ui.label(words.say_key(*label));
                card_number(ui, &mut self.fields, place, number, asks);
            });
        }
    }
}

/// How a work plane is placed, as the list of its card names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlanePlaced {
    ByHand,
    FromPlane,
    FromFace,
}

/// How a datum axis is placed, as the list of its card names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisPlaced {
    ByHand,
    TwoPoints,
    OnBody,
}

/// The ways the list of the card of an axis placed as `now` offers. An axis whose body is gone, standing nowhere
/// (`at`), has no place to be given by hand at; an axis on a body is laid by its tool, so the list names that way only
/// while it is the one in force.
fn axis_ways(now: AxisPlaced, at: Option<DatumAt>) -> Vec<Labelled<AxisPlaced>> {
    let by_hand = if at.is_some() { Offer::Open } else { Offer::Dimmed };
    let mut ways = vec![
        Labelled::of_key(AxisPlaced::ByHand, key!("pp-manual")).offered(by_hand),
        Labelled::of_key(AxisPlaced::TwoPoints, key!("dax-two-points")),
    ];
    if now == AxisPlaced::OnBody {
        ways.push(Labelled::of_key(AxisPlaced::OnBody, key!("pp-on-body")));
    }
    ways
}

/// What the card of one datum is drawn for: the program, the datum, and the name being typed on a card.
struct Drawn<'p, 't> {
    program: &'p Program,
    datum: AnyId,
    typing: &'t mut Option<Typing>,
}

/// A plane given outright: the plane, its point and normal, and its turn as kept.
#[derive(Clone, Copy)]
struct Outright<'a> {
    plane: Id<PlaneRec>,
    given: PlaneAt,
    turn: &'a CardNumber,
}

/// Numbers kept as values, X, Y, Z, and the words over them.
struct Numbers<'a> {
    numbers: &'a [CardNumber],
    words: [Key; 3],
}

/// The words of the numbers of a normal.
const NORMAL: [Key; 3] = [key!("pp-normal-x"), key!("pp-normal-y"), key!("pp-normal-z")];
/// The words of the numbers of a direction.
const DIRECTION: [Key; 3] = [key!("dax-dir-x"), key!("dax-dir-y"), key!("dax-dir-z")];

/// The id of the fields of a plane's numbers of one kind.
fn plane_id(plane: Id<PlaneRec>, kind: &'static str) -> egui::Id {
    egui::Id::new("datum-plane").with(plane).with(kind)
}

/// THE HEAD OF A DATUM'S CARD: the title with its icon, the name typed in place (the datum is named by the node that
/// places it, as its row in the tree), and the operations that take it.
fn head_of(ui: &mut egui::Ui, program: &Program, head: &Head<'_>, typing: &mut Option<Typing>, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let words = &world.words;
    let title = words.say_key(head.title);
    let _title = ui.label(egui::RichText::new(format!("{} {title}", head.icon)).size(TITLE_SIZE));
    let read = world.session.read();
    let shown = words.name(head.name);
    if let Some(node) = qymcad_doc::node_holding(read.doc(), head.datum) {
        let item = ItemRef::Record(AnyId::Node(node.id));
        if let Some(typed) = name_field(ui, words, typing, item, &shown) {
            let named = super::tree::Typed {
                item,
                name: qymcad_ui::TypedName { text: &typed, shown: &shown },
                names: &|name| words.name(name),
            };
            asks.extend(super::tree::typed_rename(read.doc(), &named).map(Ask::Operation));
        }
    }
    chain(ui, program, Chain { caption: key!("fp-dependents"), items: head.dependents });
    ui.separator();
}

/// The change of a datum asked, when it changes anything.
fn changed(program: &Program, change: &DatumChange, asks: &mut Vec<Ask>) {
    let read = program.world.session.read();
    asks.extend(qymcad_tree::datum_change(read.doc(), read.derived(), change).map(Ask::Operation));
}

/// The deletion of the datum picked, asked first as every deletion is.
fn delete_button(ui: &mut egui::Ui, program: &Program, word: Key, asks: &mut Vec<Ask>) {
    if ui.button(glyph_words(ph::TRASH, &program.world.words.say_key(word))).clicked() {
        asks.push(Ask::Delete(DeleteAsk::Ask));
    }
}

/// The world axes an axis given by hand is set along, a button each.
fn along_buttons(ui: &mut egui::Ui, program: &Program, axis: Id<AxisRec>, asks: &mut Vec<Ask>) {
    ui.add_space(4.0);
    let _along = ui.horizontal(|ui| {
        for along in Axis3::ALL {
            if ui.button(program.world.words.say_key(along.word())).clicked() {
                changed(program, &DatumChange::Axis { axis, to: AxisChange::Along(along) }, asks);
            }
        }
    });
}

/// The two points an axis runs through and the points it may take.
struct Ends<'a> {
    axis: Id<AxisRec>,
    from: &'a PointChoice,
    to: &'a PointChoice,
    points: &'a [PointChoice],
}

/// THE POINTS AN AXIS RUNS THROUGH, A and B, each a list of the points it may take: the two it runs through once one
/// of them is picked.
fn through_picked(ui: &mut egui::Ui, program: &Program, ends: &Ends<'_>) -> Option<Through> {
    let words = &program.world.words;
    let mut through = None;
    let _ends = ui.horizontal(|ui| {
        ui.label(words.say_key(key!("dax-point-a")));
        if let Some(from) = point_list(ui, program, &List { salt: "datum-axis-a", ends, shown: ends.from }) {
            through = Some(Through { from, to: ends.to.point });
        }
        ui.label(words.say_key(key!("dax-point-b")));
        if let Some(to) = point_list(ui, program, &List { salt: "datum-axis-b", ends, shown: ends.to }) {
            through = Some(Through { from: ends.from.point, to });
        }
    });
    through
}

/// One list of the points of an axis: its id, the ends, and the point it shows.
struct List<'a> {
    salt: &'static str,
    ends: &'a Ends<'a>,
    shown: &'a PointChoice,
}

/// A list of the points an axis may run through, showing one; the point picked in it, if another was.
fn point_list(ui: &mut egui::Ui, program: &Program, list: &List<'_>) -> Option<Id<PointRec>> {
    let words = &program.world.words;
    let points: Vec<Labelled<Id<PointRec>>> =
        list.ends.points.iter().map(|point| Labelled::new(point.point, point.name.clone())).collect();
    let id = egui::Id::new(list.salt).with(list.ends.axis);
    choice(ui, &ChoiceList { id, current: &list.shown.point, items: &points, words })
}

/// Which datum stands where: a plane says its normal, an axis its direction.
#[derive(Clone, Copy)]
enum Stands {
    Plane,
    Axis,
}

/// WHERE A PLANE OR AN AXIS STANDS, in words: its origin and its normal or direction, small, under its numbers.
fn stands(ui: &mut egui::Ui, program: &Program, which: Stands, at: Option<DatumAt>) {
    let Some(at) = at else { return };
    let words = &program.world.words;
    let origin = Arg::Text(released_row(at.origin.to_vec(), Precision::Tenths));
    let along = Arg::Text(released_row(at.direction, Precision::Hundredths));
    let phrase = match which {
        Stands::Plane => Phrase::new(key!("pp-origin-normal")).with("o", origin).with("n", along),
        Stands::Axis => Phrase::new(key!("dax-origin-dir")).with("o", origin).with("d", along),
    };
    ui.label(egui::RichText::new(words.say(&phrase)).weak().small());
}

/// Three numbers where a datum stands, `[x, y, z]`: a point to a tenth and a direction to a hundredth, the precisions
/// the released cards wrote them with, whatever the decimals of the settings; trailing zeros left out, as every number
/// of the program is shown.
fn released_row(v: Vec3, precision: Precision) -> String {
    let digits: Vec<String> =
        Axis3::ALL.into_iter().map(|axis| qymcad_value::plain_digits(axis.of(v), precision)).collect();
    format!("[{}]", digits.join(", "))
}
