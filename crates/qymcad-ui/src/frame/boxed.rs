//! THE BOX OF THE TOOL IN HAND AT THE GEOMETRY: its fields, each THE value field of the program ([`expr_field`]) with
//! the completion of value names, judged as it is typed; the name row under a field that can be named; the ends of the
//! tool at its foot. A field anchored at a slot or a handle stands in a small box of its own beside that geometry;
//! every other field stands in the one box laid by [`place_box`].
//!
//! A field of words is a plain text box with the list the tool chose its words among ([`super::words`]). A field of one
//! number for each value of a slot has a row under it for each value the slot holds, where that value is given a
//! number of its own.
//!
//! What a person meets: the field that holds the keyboard by the host takes it, its value selected, so typing replaces
//! it; every keystroke is told to the host ([`ToolEvent::Typed`]), which checks the request through the operation's own
//! check, and a refusal standing at the field is written under it through the voice; Tab and Shift+Tab go round the
//! shown fields in the order of the spec; Enter in a field applies; the first Esc gives the keyboard up and leaves the
//! tool in hand.

use egui::{Area, EventFilter, Frame, Id, Key, Modifiers, Order, Rect, TextEdit, Ui};
use qymcad_doc::{DocView, ValueInput};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scheme::Palette;
use qymcad_tool::usual::field_value_spec;
use qymcad_tool::{
    BoxPlace, Ends, FieldAnchor, FieldKey, FieldNamed, FieldSpec, FieldTyped, FieldValue, InputRef, ItemField,
    ItemTyped, Keyboard, NameEntry, SlotKey, TabWay, ToolEvent, ToolView,
};
use qymcad_value::{Quantity, Scope};
use qymcad_words::Words;

use crate::field::Refused;

use super::bar::BarLook;
use super::place::{ByKind, Laying, Side, Spot, StandBy, Stood, place_box, shape_spot, spot_of};
use super::rows::{BoxRows, Whole, fields};
use super::words::{WordsLook, offers_said, words_field};
use super::{BoxPlacing, EndsLook, FIRST_SIZE, PressTips, ToolFrameState, draw_ends};
use crate::field::{Completion, FieldContext, FieldEvent, FieldState, Focus, Judged, expr_field};

/// The width of the text box of a field of a tool, in points: a number of six digits or a short formula.
pub const FIELD_WIDTH: f32 = 74.0;
/// The size a field at the geometry is laid by before it was ever drawn: its caption and its text box.
const AT_FIRST_SIZE: egui::Vec2 = egui::vec2(150.0, 48.0);

/// What the box is drawn with.
#[derive(Clone, Copy)]
pub struct BoxLook<'a> {
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The document read: the spec a field is judged by, and so the quantity its number is written in, comes from the
    /// one place it is declared ([`field_value_spec`]).
    pub doc: DocView<'a>,
    /// The values of the document's names: what a formula typed into a field comes to, written under it.
    pub scope: &'a dyn Scope,
    /// The names offered while a name is typed into a field.
    pub completion: Completion<'a>,
    /// The keys that press the buttons the box lays now.
    pub tips: &'a dyn PressTips,
    /// The bar of the tool laid inside the box, over its values, where the settings put it there; none for a bar on
    /// top of the view.
    pub bar: Option<BarLook<'a>>,
}

/// The fields drawn at one place of the geometry (a slot, a handle), and where it stands.
struct AtGeometry<'v> {
    anchor: &'v FieldAnchor,
    spot: Spot,
    fields: Vec<&'v FieldSpec>,
}

/// Where the fields of a tool stand this frame.
struct Stands<'v> {
    /// Those of the box of the tool.
    in_box: Vec<&'v FieldSpec>,
    /// Those at places of the geometry, a box for each place.
    at_geometry: Vec<AtGeometry<'v>>,
    /// What the box of the tool stands by when its fields are those of a place of the geometry.
    stand: Option<StandBy>,
}

/// The fields shown of the tool sorted by where they stand: those of one place of the geometry together, the rest in
/// the box of the tool; with none left for the box, it is the box of the place the tool's box stands by, or the first.
fn stands<'v>(view: &'v ToolView<'v>, placing: &BoxPlacing<'_>) -> Stands<'v> {
    let mut in_box: Vec<&FieldSpec> = Vec::new();
    let mut at_geometry: Vec<AtGeometry<'_>> = Vec::new();
    for field in view.shown_fields().into_iter().filter(|field| !qymcad_tool::waits_for_its_slot(field, view.state)) {
        let spot = match &field.anchor {
            FieldAnchor::InBox => None,
            FieldAnchor::AtSlot(slot) => placing.slots.iter().find(|s| s.slot == *slot).map(|s| s.spot),
            FieldAnchor::AtHandle(handle) => {
                placing.handles.iter().find(|h| h.handle == *handle).and_then(|h| shape_spot(&h.shape))
            }
        };
        match spot {
            Some(spot) => match at_geometry.iter_mut().find(|at| *at.anchor == field.anchor) {
                Some(at) => at.fields.push(field),
                None => at_geometry.push(AtGeometry { anchor: &field.anchor, spot, fields: vec![field] }),
            },
            // A field whose geometry is not on the screen stands in the box: a value is never out of reach.
            None => in_box.push(field),
        }
    }
    let mut stand = None;
    if in_box.is_empty() && !at_geometry.is_empty() {
        let main = at_geometry.iter().position(|at| stands_by(at.anchor, &view.spec.box_place)).unwrap_or(0);
        let at = at_geometry.remove(main);
        let by = match at.anchor {
            FieldAnchor::AtHandle(_) => ByKind::Handle,
            FieldAnchor::AtSlot(_) | FieldAnchor::InBox => ByKind::Slot,
        };
        stand = Some(StandBy { spot: at.spot, by, hold: at.spot.at });
        in_box = at.fields;
    }
    Stands { in_box, at_geometry, stand }
}

/// Draws the box of the tool in hand and the fields at its geometry over the view, and answers what the person did.
///
/// The fields standing at one place of the geometry stand in one box there, a row each: the diameter, the depth and
/// the shifts of a hole at its face; laid each in a box of its own, the boxes of one place stood over each other. The
/// box of the tool - the one that ends with Apply and Cancel - holds the fields of no place; where every field has a
/// place, it is the box of the place the tool's box stands by, or the first.
pub fn draw_box(
    ui: &mut Ui,
    view: &ToolView<'_>,
    placing: &BoxPlacing<'_>,
    look: &BoxLook<'_>,
    state: &mut ToolFrameState,
) -> Vec<ToolEvent> {
    state.follow(view.spec);
    let ctx = ui.ctx().clone();
    // the words of the tool in the corner of the view are read while its box stands; a view left on lays no such words
    let plate = state.plate.filter(|_| view.held_as == qymcad_tool::HeldAs::InHand);
    let avoid: Vec<Rect> = placing.avoid.iter().copied().chain(plate).collect();
    let placing = &BoxPlacing { avoid: &avoid, ..*placing };
    let mut kept: Vec<Rect> = placing.kept.to_vec();
    kept.extend(placing.handles.iter().filter_map(|h| shape_spot(&h.shape)).map(|spot| spot.subject));
    let Stands { in_box, at_geometry, stand } = stands(view, placing);
    let mut events = offers_said(view, look.words);
    for at in &at_geometry {
        let id = state.id.with(("at", anchor_name(at.anchor)));
        let size = ctx.memory(|memory| memory.area_rect(id)).map_or(AT_FIRST_SIZE, |rect| rect.size());
        let name = anchor_name(at.anchor).to_owned();
        // where a person put it, else beside its place, following it as the view moves
        let corner = state.moved.get(&name).copied().unwrap_or_else(|| {
            place_box(&Laying {
                spot: at.spot,
                size,
                view: placing.view,
                kept: &kept,
                avoid: placing.avoid,
                model: None,
                clicked: state.clicked(),
                was: None,
            })
            .at
        });
        // the next box is laid clear of this one: the rings of a gizmo turn about one origin, and their boxes, laid
        // by one rule from spots a few pixels apart, stood one over the other: one turn field shown, two under it
        kept.push(Rect::from_min_size(corner, size));
        let shown =
            Area::new(id).current_pos(corner).movable(true).fade_in(false).order(Order::Middle).show(&ctx, |ui| {
                captions_only(ui);
                Frame::popup(ui.style())
                    .show(ui, |ui| {
                        fields(
                            ui,
                            view,
                            &BoxRows { shown: &at.fields, layout: &view.spec.layout, whole: Whole::Place },
                            look,
                            state,
                        )
                    })
                    .inner
            });
        if moved_by_hand(&shown.response) {
            let _was = state.moved.insert(name, shown.response.rect.min);
        }
        events.extend(shown.inner);
    }
    // a box with no value of its own still stands where the bar is laid in it: the options and the ends are there
    if in_box.is_empty() && look.bar.is_none() {
        state.stood = None;
    } else {
        events.extend(main_box(&ctx, &Main { view, placing, look, kept: &kept, stand }, &in_box, state));
    }
    events
}

/// Whether a box was moved by a person: by the primary button, once the pointer moved. The toolkit holds a box as
/// dragged from the press of a button in it, and a press of Apply taken for a move froze the box where it stood; a drag
/// of the view by another button that begins over the box moves the view, not the box.
fn moved_by_hand(response: &egui::Response) -> bool {
    response.dragged_by(egui::PointerButton::Primary) && response.drag_delta() != egui::Vec2::ZERO
}

/// The names of the fields of a box at the geometry are captions, not text to select, as released: a selectable
/// caption keeps the press, and a box dragged by a caption, or a drag across the names to reach a field, selected the
/// name instead of moving the box.
fn captions_only(ui: &mut Ui) {
    ui.style_mut().interaction.selectable_labels = false;
}

/// Whether fields at `anchor` stand where the box of the tool stands by `place`.
fn stands_by(anchor: &FieldAnchor, place: &BoxPlace) -> bool {
    match (anchor, place) {
        (FieldAnchor::AtSlot(slot), BoxPlace::BySlot(by)) => slot == by,
        (FieldAnchor::AtHandle(handle), BoxPlace::ByHandle(by)) => handle == by,
        _ => false,
    }
}

/// The name a box at the geometry is told apart by.
fn anchor_name(anchor: &FieldAnchor) -> &str {
    match anchor {
        FieldAnchor::InBox => "box",
        FieldAnchor::AtSlot(slot) => slot.as_str(),
        FieldAnchor::AtHandle(handle) => handle.as_str(),
    }
}

/// What the main box is laid and drawn from.
struct Main<'a, 'v> {
    view: &'a ToolView<'v>,
    placing: &'a BoxPlacing<'a>,
    look: &'a BoxLook<'a>,
    kept: &'a [Rect],
    /// What the box stands by when its fields are those of a place of the geometry, not the tool's own place.
    stand: Option<StandBy>,
}

/// The main box: laid by the rule, or where a person put it; its fields, then the ends of the tool.
fn main_box(
    ctx: &egui::Context,
    main: &Main<'_, '_>,
    in_box: &[&FieldSpec],
    state: &mut ToolFrameState,
) -> Vec<ToolEvent> {
    let id = state.id.with("box");
    // a box of the bar alone, no value of its own yet, stands in the corner of the view as the bar stood over it: by
    // the geometry it stood over the place the next click of the tool lands on
    let place = if in_box.is_empty() { &BoxPlace::ViewCorner } else { &main.view.spec.box_place };
    let stand = main.stand.unwrap_or_else(|| spot_of(place, main.placing));
    let frame = ctx.cumulative_frame_nr();
    // A box not drawn the frame before is a box opened anew: where it was put goes with the tool put down.
    let stood = state.stood.filter(|stood| stood.frame + 1 >= frame);
    let mut side = stood.map_or(Side::Right, |stood| stood.side);
    // while the tool plays every frame (a freedom of a joint run over its range) the box stands where it
    // stood when the play began and keeps its side, as the released box of a joint held its place while it ran
    // (`place.held()`): following the anchor it slid over the view under the pointer
    let playing = main.view.derived.animates == qymcad_tool::Animates::EveryFrame;
    // while a handle is dragged the box stands where it stood when the drag began, whatever the drag moves under it:
    // the thing dragged moves every frame, and a box laid beside it each frame would hop from side to side and to the
    // corner. Reported behaviour: the box of the gizmo of a body in a part flew about while its arrow was dragged.
    let dragged = main.view.dragged.is_some();
    let corner = if let Some(moved) = stood.and_then(|stood| stood.moved) {
        moved
    } else if let Some(still) = stood.filter(|_| playing || dragged) {
        still.at
    } else {
        let was = stood.filter(|stood| stood.by == stand.by).map(|stood| stood.side);
        let box_size = ctx.memory(|memory| memory.area_rect(id)).map_or(FIRST_SIZE, |rect| rect.size());
        let laid = place_box(&Laying {
            spot: stand.spot,
            size: box_size,
            view: main.placing.view,
            kept: main.kept,
            avoid: main.placing.avoid,
            model: main.placing.model.filter(|_| keeps_off_model(place)),
            clicked: state.clicked(),
            was,
        });
        side = laid.side;
        laid.at
    };
    let gate = main.view.gate();
    // A box of values always ends with Apply and Cancel, whatever the tool's bar ends with: a size typed into the box
    // of a rectangle is applied or dropped there, with the mouse as with Enter and Esc. Reported behaviour: the box of
    // a sketch tool had fields and no button, so a value typed could not be applied without the keyboard. A view left
    // on after Enter ends in "Close (Esc)" alone, as the released box of a section standing on.
    // A box of the bar alone, no value in it, ends as the bar it stands for: a tool ended by its own clicks or by Esc
    // shows no Apply it never had.
    // A tool that makes nothing (a simulation, whose box holds its time) has nothing to apply: its box ends as its bar.
    let nothing_made = main.view.spec.product == qymcad_tool::ProductKind::Nothing;
    let box_ends = match (main.view.held_as, in_box.is_empty() || nothing_made) {
        (qymcad_tool::HeldAs::InHand, true) | (qymcad_tool::HeldAs::LeftOn, _) => main.view.ends(),
        (qymcad_tool::HeldAs::InHand, false) => Ends::ApplyCancel,
    };
    let ends = EndsLook { ends: box_ends, gate: &gate, words: main.look.words, palette: main.look.palette };
    // Not constrained by the toolkit: a box near the right edge had its rows squeezed to what was left there, the rule
    // laid it anew by that narrow size, and the box stood at four places over its first five frames. Where the box
    // stands inside the view is the rule's.
    // not faded in: a tool of a chain (the lines of a sketch) opens its box anew after each step, and a box fading in
    // each time stood half seen most of the while
    let shown =
        Area::new(id).current_pos(corner).movable(true).constrain(false).fade_in(false).order(Order::Middle).show(
            ctx,
            |ui| {
                captions_only(ui);
                Frame::popup(ui.style())
                    .show(ui, |ui| {
                        let mut events = Vec::new();
                        if let Some(bar) = &main.look.bar {
                            // each item of the bar on a line of its own, the count under them
                            events.extend(super::bar::bar_body(ui, main.view, bar, super::bar::BarRows::OneALine));
                            let _tally = ui.horizontal(|ui| super::bar::tool_tally(ui, main.view, bar));
                            ui.separator();
                        }
                        events.extend(fields(
                            ui,
                            main.view,
                            &BoxRows { shown: in_box, layout: &main.view.spec.layout, whole: Whole::Tool },
                            main.look,
                            state,
                        ));
                        events.extend(centred_ends(ui, &ends, id));
                        events
                    })
                    .inner
            },
        );
    let moved = if moved_by_hand(&shown.response) {
        Some(shown.response.rect.min)
    } else {
        stood.and_then(|stood| stood.moved)
    };
    state.stood = Some(Stood { frame, by: stand.by, side, moved, hold: stand.hold, at: corner });
    shown.inner
}

/// Whether the box keeps off the model: a box in the corner of the view stands there over the model where it must,
/// as the released box laid in the corner close by (`Place::close_by`, `Off::Nothing`); every other box keeps the
/// model clear. On a sheet the model is the drawing the next clicks land on: a box by the pointer laid over it stood
/// where the next node of a chain of lines was clicked, and the chain lost a line.
fn keeps_off_model(place: &BoxPlace) -> bool {
    match place {
        BoxPlace::ViewCorner => false,
        BoxPlace::OnSheet | BoxPlace::BySlot(_) | BoxPlace::ByHandle(_) | BoxPlace::ByPicks => true,
    }
}

/// THE ENDS OF A BOX, under a line of their own and centred across it: Apply and Cancel standing left read as two more
/// fields of the box. The width of the two is the widest they were laid at: a row is laid from the left, and how wide
/// it comes out is known once it is laid; a width kept as last measured swung by two points every frame against the
/// edge of the view, asking for a frame each time.
fn centred_ends(ui: &mut Ui, ends: &EndsLook<'_>, id: Id) -> Vec<ToolEvent> {
    ui.add_space(ENDS_SPACE);
    // the line as wide as the rows over it: a separator takes the width the box was last laid at, so a box once
    // widened (a refusal under a row) never came back narrower and stood with an empty band at its right
    let across = ui.min_rect().width();
    let (line, _shown) = ui.allocate_exact_size(egui::vec2(across, 1.0), egui::Sense::hover());
    let _line = ui.painter().hline(line.x_range(), line.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
    ui.add_space(ENDS_SPACE);
    let width_id = id.with("ends-width");
    let was = super::kept::kept(ui, width_id);
    ui.horizontal(|ui| {
        ui.add_space(((across - was.unwrap_or(across)) / 2.0).max(0.0));
        let laid = ui.horizontal(|ui| draw_ends(ui, ends));
        super::kept::keep(ui, width_id, laid.response.rect.width(), super::kept::Keep::Widest);
        laid.inner
    })
    .inner
}

/// The room over and under the line over the ends of a box, points.
const ENDS_SPACE: f32 = 4.0;

/// The width of the field of the name of a driver, points: a name of a dozen letters.
const NAME_WIDTH: f32 = 80.0;

/// A field of one number for each value of a slot, and the slot.
pub(super) struct Items<'f> {
    pub(super) field: &'f FieldSpec,
    pub(super) slot: &'f SlotKey,
    /// Where the values of the box start, from its left: the rows of the values line up with them.
    pub(super) value_at: f32,
}

/// The rows of a field of one number for each value of its slot: one row for each value the slot holds, captioned by
/// the field's caption and the value's place in the slot ("Radius (2)"), holding the number given to that value alone
/// or nothing while it takes the field's number. A text typed is told to the host as the text of that value
/// ([`ToolEvent::TypedAt`]), an empty text giving the value back the field's number; Enter in the row applies.
pub(super) fn item_rows(
    ui: &mut Ui,
    view: &ToolView<'_>,
    items: &Items<'_>,
    look: &BoxLook<'_>,
    state: &ToolFrameState,
) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let mut pointed = PointedRows::none();
    let caption = look.words.say(&view.derived.field_words(items.field));
    let shared = view.state.entry(&items.field.key).map_or("", |entry| entry.text.as_str()).to_owned();
    let count = qymcad_value::count32(view.state.values(items.slot).len());
    for item in 0..count {
        let at = ItemField { field: items.field.key.clone(), item };
        let held = view.state.per_item.get(&at).map_or(String::new(), |entry| entry.text.clone());
        let numbered =
            Phrase::new(key!("name-numbered")).with("name", Arg::Text(caption.clone())).with("n", Arg::place(item));
        let row = ui.horizontal(|ui| {
            let left = ui.cursor().left();
            let _caption = ui.label(look.words.say(&numbered));
            super::rows::up_to(ui, left + items.value_at);
            item_field(
                ui,
                &ItemAt {
                    to: Writes::Item(at.clone()),
                    held,
                    shared: &shared,
                    id: state.field_id(&items.field.key).with(("item", item)),
                },
            )
        });
        events.extend(row.inner);
        pointed.row(ui, row.response.rect, at);
    }
    events.extend(pointed.told(view, &items.field.key));
    events
}

/// Which row of a field given per item or per set the pointer stands on, found row by row as the rows are drawn.
struct PointedRows {
    /// The row under the pointer, where one is.
    on: Option<ItemField>,
}

impl PointedRows {
    /// No row found yet.
    fn none() -> PointedRows {
        PointedRows { on: None }
    }

    /// The row `at`, drawn over `rect`: the one pointed at when the pointer stands in it.
    fn row(&mut self, ui: &Ui, rect: Rect, at: ItemField) {
        if self.on.is_none() && ui.rect_contains_pointer(rect) {
            self.on = Some(at);
        }
    }

    /// What the host is told once the rows of `field` are drawn: the row now pointed at where it is not the one the
    /// view holds, or that the pointer left the rows of this field ([`ToolEvent::RowPointed`]); nothing while it stays.
    fn told(self, view: &ToolView<'_>, field: &FieldKey) -> Option<ToolEvent> {
        let held = view.pointed_row;
        match self.on {
            Some(on) => (held != Some(&on)).then_some(ToolEvent::RowPointed(Some(on))),
            None => held.is_some_and(|row| row.field == *field).then_some(ToolEvent::RowPointed(None)),
        }
    }
}

/// THE ROWS OF A FIELD OF ONE NUMBER FOR EACH SET OF THE VALUES OF ITS SLOT ([`qymcad_tool::SlotSets`]): one row a set
/// standing, in the order of their numbers, captioned by the field's caption, the set's place and how many values it
/// holds ("Radius of the edge: set 2 (3)"), the set picked into now lit; a press on the caption picks into that set
/// ([`ToolEvent::SetChosen`]). The first set's row is the field itself, so the bar, the arrows and the row drive one
/// number; every other set's row holds the set's own number, or nothing while it takes the field's. Under the rows of
/// the first such field of the slot, "Add a set" opens a new set ([`ToolEvent::NewSet`]) - offered while the set
/// picked into holds a value, a set with none being new already.
pub(super) fn set_rows(
    ui: &mut Ui,
    view: &ToolView<'_>,
    items: &Items<'_>,
    look: &BoxLook<'_>,
    state: &ToolFrameState,
) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let mut pointed = PointedRows::none();
    let caption = look.words.say(&view.derived.field_words(items.field));
    let shared = view.state.entry(&items.field.key).map_or("", |entry| entry.text.as_str()).to_owned();
    let values = view.state.values(items.slot);
    let sets = view.state.sets.get(items.slot).cloned().unwrap_or_default();
    for (place, set) in (0u32..).zip(sets.standing(values)) {
        let numbered = Phrase::new(key!("name-set-numbered"))
            .with("name", Arg::Text(caption.clone()))
            .with("n", Arg::place(place))
            .with("count", Arg::count(sets.held_by(values, set)));
        let row = ui.horizontal(|ui| {
            let left = ui.cursor().left();
            let mut row_events = Vec::new();
            if ui.selectable_label(set == sets.current(), look.words.say(&numbered)).clicked() {
                row_events.push(ToolEvent::SetChosen(qymcad_tool::SetAt { slot: items.slot.clone(), set }));
            }
            super::rows::up_to(ui, left + items.value_at);
            let at = ItemField { field: items.field.key.clone(), item: set };
            let id = state.field_id(&items.field.key).with(("set", set));
            // the first set is the field: its text, typed as the field's
            let typed = if set == 0 {
                let to = Writes::Field(items.field.key.clone());
                item_field(ui, &ItemAt { to, held: shared.clone(), shared: "", id })
            } else {
                let held = view.state.per_item.get(&at).map_or(String::new(), |entry| entry.text.clone());
                item_field(ui, &ItemAt { to: Writes::Item(at), held, shared: &shared, id })
            };
            row_events.extend(typed);
            row_events
        });
        events.extend(row.inner);
        pointed.row(ui, row.response.rect, ItemField { field: items.field.key.clone(), item: set });
    }
    events.extend(pointed.told(view, &items.field.key));
    let by_set_of_slot = |field: &&FieldSpec| match &field.value {
        FieldValue::PerItem(per) => per.slot == *items.slot && per.grouping == qymcad_tool::Grouping::BySet,
        FieldValue::Op(_) | FieldValue::Own(_) | FieldValue::Words => false,
    };
    let first_of_slot = view.spec.fields.iter().find(by_set_of_slot);
    if first_of_slot.is_some_and(|field| field.key == items.field.key) {
        let add = ui.add_enabled(
            sets.current_holds(values),
            egui::Button::new(look.words.say(&Phrase::new(key!("cmd-new-set")))),
        );
        if add.clicked() {
            events.push(ToolEvent::NewSet(items.slot.clone()));
        }
    }
    events
}

/// What a row of a value or a set writes as it is typed: the number of that value or set, or the field itself.
enum Writes {
    /// The number of a value or of a set.
    Item(ItemField),
    /// The field.
    Field(FieldKey),
}

/// One value of a field given to each value of a slot apart: where it stands, what it holds, what the field holds.
struct ItemAt<'a> {
    to: Writes,
    held: String,
    shared: &'a str,
    id: Id,
}

/// The field of one value of a slot, its text told as typed, Enter in it told.
fn item_field(ui: &mut Ui, item: &ItemAt<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let mut text = item.held.clone();
    let height = ui.spacing().interact_size.y;
    let edit = TextEdit::singleline(&mut text).id(item.id).hint_text(item.shared);
    let typed = ui.add_sized(egui::vec2(FIELD_WIDTH, height), edit);
    if text != item.held {
        events.push(match &item.to {
            Writes::Item(at) => ToolEvent::TypedAt(ItemTyped { at: at.clone(), text }),
            Writes::Field(field) => ToolEvent::Typed(FieldTyped { field: field.clone(), text }),
        });
    }
    if entered(ui, &typed) {
        events.push(ToolEvent::Enter);
    }
    events
}

/// One field: drawn from what the host holds, its events told as the host's events.
pub(super) fn one_field(
    ui: &mut Ui,
    view: &ToolView<'_>,
    field: &FieldSpec,
    look: &BoxLook<'_>,
    state: &mut ToolFrameState,
) -> Vec<ToolEvent> {
    if field.value == FieldValue::Words {
        return words_field(ui, view, field, &WordsLook { words: look.words }, state);
    }
    let key = &field.key;
    let id = state.field_id(key);
    let stored = view.state.entry(key).map_or("", |entry| entry.text.as_str());
    let refusal = value_refusal(view, key);
    let quantity = quantity_of(field, view, look.doc);
    let judging = Judging { stored, refusal: refusal.as_ref(), scope: look.scope, quantity };
    let judge = |text: &str| judging.judge(text);
    let focus = focus_of(view, key);
    let hint = Phrase::new(key!("f-number-or-expr"));
    let context = FieldContext {
        stored,
        judge: &judge,
        completion: look.completion,
        focus,
        width: FIELD_WIDTH,
        hint: &hint,
        quantity,
        words: look.words,
        palette: look.palette,
        // the row says the words under itself: the column of the field is too narrow for them
        said: crate::field::SaidAt::UnderRow(id.with(SAID)),
    };
    let before = state.fields.get(key).cloned().unwrap_or_else(|| FieldState::new(id));
    let had_focus = ui.memory(|memory| memory.has_focus(id));
    let event = expr_field(ui, &before, &context);
    // How a value is typed, said over every field of every box: Enter applies, a formula is taken. A line of it under
    // the fields wrapped and pushed past the box of an extrusion.
    if let Some(response) = ui.ctx().read_response(id) {
        let _said = response.on_hover_text(look.words.say_key(key!("sk-enter-apply-expr")));
    }
    let mut events = told(&event, &before, key, stored, view);
    let mut after = before;
    after.follow(&event);
    let _kept = state.fields.insert(key.clone(), after);
    lock_tab(ui, id);
    if had_focus {
        events.extend(keys_after(ui));
    }
    events
}

/// The refusal standing at the value of a field; one of the name given with the value stands on the name row.
fn value_refusal(view: &ToolView<'_>, key: &FieldKey) -> Option<Notice> {
    view.refusal_at(&InputRef::Field(key.clone()))
        .filter(|refusal| !refusal.of_name())
        .map(|refusal| Notice::of(refusal))
}

/// Whether the field takes the keyboard: the host's keyboard stands in it.
fn focus_of(view: &ToolView<'_>, key: &FieldKey) -> Focus {
    if *view.keyboard == Keyboard::InField(key.clone()) { Focus::Takes } else { Focus::Waits }
}

/// The text a field being edited tells the host it holds: what a commit would store, for the preview. The text the host
/// holds, met again, is no change when the person gave it - but a value the person did not give (a default, a value
/// read back from the record reopened, one kept from the last use) typed over is given, though the text is the same:
/// "0" typed over the "0" of a default is the person's value as "0.0" is, and "2" typed over the "2" of a shape
/// reopened lays its dimension. Reported behaviour: "0" did nothing where "0.0" worked; a size of 2 typed again over 2
/// laid no dimension.
fn typed_now<'a>(next: &'a FieldState, key: &FieldKey, stored: &str, view: &ToolView<'_>) -> Option<&'a str> {
    let over_given = view.state.entry(key).is_some_and(|entry| !entry.origin.given_by_person());
    let changed = next.editing().filter(|typed| typed.trim() != stored.trim());
    changed.or_else(|| next.typed().filter(|_| over_given))
}

/// The host's events a field's event tells: focused, typed, left, and Esc for a record opened for editing.
fn told(event: &FieldEvent, before: &FieldState, key: &FieldKey, stored: &str, view: &ToolView<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    match event {
        FieldEvent::None => {}
        FieldEvent::Typing(next) => {
            if before.editing().is_none() && next.editing().is_some() {
                events.push(ToolEvent::Focused(key.clone()));
            }
            if let Some(typed) = typed_now(next, key, stored, view) {
                events.push(ToolEvent::Typed(FieldTyped { field: key.clone(), text: typed.to_owned() }));
            }
        }
        FieldEvent::Commit(text) => {
            if text != stored {
                events.push(ToolEvent::Typed(FieldTyped { field: key.clone(), text: text.clone() }));
            }
            events.push(ToolEvent::LeftField(key.clone()));
        }
        FieldEvent::Cancel => events.push(ToolEvent::LeftField(key.clone())),
        FieldEvent::Escaped => {
            events.push(ToolEvent::LeftField(key.clone()));
            // a record opened for editing is let go by the same Esc that leaves its field, as the released box of a
            // dimension closed at the first Esc; a field left for another (a click, Tab) leaves the tool in hand.
            // Reported behaviour: after a dimension was opened by a double click, Esc had to be pressed twice, the
            // first only leaving the field.
            if view.lets_go_at_esc() {
                events.push(ToolEvent::Esc);
            }
        }
    }
    events
}

/// Tab stays with a field holding the keyboard: the host takes the keyboard round the fields in the order of the spec,
/// not the toolkit in the order the widgets happen to be drawn.
fn lock_tab(ui: &mut Ui, id: Id) {
    if ui.memory(|memory| memory.has_focus(id)) {
        let filter = EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
    }
}

/// Tab, Shift+Tab and Enter pressed in a field that held the keyboard this frame.
fn keys_after(ui: &mut Ui) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let back = ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab));
    let forward = !back && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Tab));
    if back {
        events.push(ToolEvent::Tab(TabWay::Back));
    } else if forward {
        events.push(ToolEvent::Tab(TabWay::Forward));
    }
    // Enter in a field applies, as Enter anywhere does; a list of names that took the Enter consumed it.
    if ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.command) {
        events.push(ToolEvent::Enter);
    }
    events
}

/// The name row of a field: the name given with its value, typed in a plain field with no list (a name is not a
/// formula, and a list would take the Enter the name is given with).
pub(super) fn name_row(
    ui: &mut Ui,
    view: &ToolView<'_>,
    field: &FieldSpec,
    look: &BoxLook<'_>,
    state: &ToolFrameState,
) -> Vec<ToolEvent> {
    let held = match view.state.entry(&field.key).map(|entry| &entry.name) {
        Some(NameEntry::Typed { text }) => text.clone(),
        Some(NameEntry::Kept { name }) => name.as_str().to_owned(),
        Some(NameEntry::None | NameEntry::Cleared { .. }) | None => String::new(),
    };
    let mut text = held.clone();
    let id: Id = state.field_id(&field.key).with("name");
    let hint = look.words.say_key(key!("sk-name-placeholder"));
    let height = ui.spacing().interact_size.y;
    let typed = ui.add_sized(egui::vec2(NAME_WIDTH, height), TextEdit::singleline(&mut text).id(id).hint_text(hint));
    // a name refused (taken, or no name) is framed in the colour of its tone, as the released name row was; its words
    // stand on a line of their own under the row ([`name_refused`])
    if let Some(refused) = name_refused(view, field) {
        let marked = crate::field::Marked {
            notice: &refused.notice,
            hint: refused.hint.as_ref(),
            palette: look.palette,
            words: look.words,
        };
        crate::field::frame_refused(ui, typed.rect, &marked);
    }
    let mut events = Vec::new();
    if text != held {
        events.push(ToolEvent::Named(FieldNamed { field: field.key.clone(), text }));
    }
    // Enter in the name applies, as Enter in the value does: the name is given with the value, and the keys of the
    // frame are not read while a field holds the keyboard.
    if entered(ui, &typed) {
        events.push(ToolEvent::Enter);
    }
    events
}

/// The refusal of the name given with the value of `field` standing at it (taken, or no name), when there is one: the
/// name row is framed by it, and its words stand under the row of the value, from the value's column, saying under
/// the pointer what the refusal says past them ([`qymcad_doc::Refusal::hint`]).
pub(super) fn name_refused(view: &ToolView<'_>, field: &FieldSpec) -> Option<Refused> {
    let refusal = view.refusal_at(&InputRef::Field(field.key.clone())).filter(|refusal| refusal.of_name())?;
    Some(Refused { notice: Notice::of(refusal), hint: refusal.hint() })
}

/// What a field's text is judged against: the text the host holds, the refusal standing at the field, the names, and
/// what the field's number measures.
struct Judging<'a> {
    stored: &'a str,
    refusal: Option<&'a Notice>,
    scope: &'a dyn Scope,
    quantity: Quantity,
}

impl Judging<'_> {
    /// The judgement of a text: the refusal the operation's check placed at the field, for the text it was checked
    /// with; else what the text reads as, and the number a formula comes to over the document's names. An empty text
    /// is taken: the draft waits for it, and the plate says so on Enter.
    fn judge(&self, text: &str) -> Judged {
        if let Some(refusal) = self.refusal
            && text.trim() == self.stored.trim()
        {
            return Judged::refused(refusal.clone());
        }
        if text.trim().is_empty() {
            return Judged::Taken;
        }
        match ValueInput::of_shown_text(text, self.quantity)
            .and_then(|input| input.number_for(self.quantity, self.scope))
        {
            Ok(number) => Judged::Number(number),
            Err(error) => Judged::refused(Notice::of(&error)),
        }
    }
}

/// What a field's number measures: the quantity of the spec the field is judged by, read from the one place it is
/// declared ([`field_value_spec`]: the stored value's spec of a record edited, the kind's field table of the draft,
/// the tool's own spec). A field whose spec nothing decides yet is a plain number.
pub(super) fn quantity_of(field: &FieldSpec, view: &ToolView<'_>, doc: DocView<'_>) -> Quantity {
    field_value_spec(field, view.draft, &view.state.editing, &doc).map_or(Quantity::Plain, |spec| spec.quantity)
}

/// Under what the field of a box keeps its refusal for its row to say, salted with the field's id.
pub(crate) const SAID: &str = "said-under-the-row";

/// Whether Enter was pressed in the field `typed` as it let the keyboard go: Enter in a field applies, as Enter
/// anywhere does (Ctrl+Enter is the window's).
pub(super) fn entered(ui: &Ui, typed: &egui::Response) -> bool {
    typed.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.command)
}
