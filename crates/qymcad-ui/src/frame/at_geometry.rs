//! THE BOXES OF THE FIELDS AT THE GEOMETRY: which fields of the tool in hand stand at a place of it - a slot, a handle -
//! and which in the box of the tool; where the box of each place stands, clear of the handles, of one another and of
//! the box of the tool; and each drawn there.

use egui::{Area, Context, Frame, Id, Order, Rect, Vec2};
use qymcad_tool::{BoxPlace, FieldAnchor, FieldSpec, ToolEvent, ToolView};

use super::boxed::{BoxLook, captions_only, moved_by_hand};
use super::place::{ByKind, Laying, Spot, StandBy, place_box, shape_spot};
use super::rows::{BoxRows, Whole, fields};
use super::{BoxPlacing, ToolFrameState};

/// The size a field at the geometry is laid by before it was ever drawn: its caption and its text box.
const AT_FIRST_SIZE: Vec2 = egui::vec2(150.0, 48.0);

/// The fields drawn at one place of the geometry (a slot, a handle), and where it stands.
pub(super) struct AtGeometry<'v> {
    anchor: &'v FieldAnchor,
    spot: Spot,
    fields: Vec<&'v FieldSpec>,
}

/// Where the fields of a tool stand this frame.
pub(super) struct Stands<'v> {
    /// Those of the box of the tool.
    pub(super) in_box: Vec<&'v FieldSpec>,
    /// Those at places of the geometry, a box for each place.
    pub(super) at_geometry: Vec<AtGeometry<'v>>,
    /// What the box of the tool stands by when its fields are those of a place of the geometry.
    pub(super) stand: Option<StandBy>,
}

/// The fields shown of the tool sorted by where they stand: those of one place of the geometry together, the rest in
/// the box of the tool; with none left for the box, it is the box of the place the tool's box stands by, or the first.
pub(super) fn stands<'v>(view: &'v ToolView<'v>, placing: &BoxPlacing<'_>) -> Stands<'v> {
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

/// What the boxes of a frame are laid on.
#[derive(Clone, Copy)]
pub(super) struct Ground<'a> {
    pub(super) ctx: &'a Context,
    pub(super) placing: &'a BoxPlacing<'a>,
    /// What a box keeps clear of: the gizmos and the handles.
    pub(super) kept: &'a [Rect],
}

/// The box of the fields of one place, and where it stands.
pub(super) struct FieldBox<'v> {
    at: AtGeometry<'v>,
    id: Id,
    /// Its place, of the size it was last drawn at.
    pub(super) rect: Rect,
}

/// THE BOXES OF THE PLACES `at_geometry`, each where a person put it, else beside its place, following it as the view
/// moves, clear of those laid before it: the rings of a gizmo turn about one origin, and their boxes, laid by one rule
/// from spots a few pixels apart, stood one over the other: one turn field shown, two under it.
pub(super) fn laid<'v>(
    ground: &Ground<'_>,
    at_geometry: Vec<AtGeometry<'v>>,
    state: &ToolFrameState,
) -> Vec<FieldBox<'v>> {
    let mut kept = ground.kept.to_vec();
    let mut boxes = Vec::new();
    for at in at_geometry {
        let id = state.id.with(("at", anchor_name(at.anchor)));
        let size = ground.ctx.memory(|memory| memory.area_rect(id)).map_or(AT_FIRST_SIZE, |rect| rect.size());
        let rect = place_of(&Ground { kept: &kept, ..*ground }, &at, size, state);
        kept.push(rect);
        boxes.push(FieldBox { at, id, rect });
    }
    boxes
}

/// The place on `ground` of the box of `size` of the fields `at`: where a person put it, else beside the place of its
/// fields.
fn place_of(ground: &Ground<'_>, at: &AtGeometry<'_>, size: Vec2, state: &ToolFrameState) -> Rect {
    let put = state.moved.get(anchor_name(at.anchor)).copied();
    let corner = put.unwrap_or_else(|| {
        place_box(&Laying {
            spot: at.spot,
            size,
            view: ground.placing.view,
            kept: ground.kept,
            avoid: ground.placing.avoid,
            model: None,
            clicked: state.clicked(),
            was: None,
        })
        .at
    });
    Rect::from_min_size(corner, size)
}

/// THE BOXES UNDER THE BOX OF THE TOOL STEP ASIDE: each of `boxes` that `main` came over is laid again, clear of `main`
/// and of the others; one a person put there stays where it was put.
pub(super) fn step_aside(ground: &Ground<'_>, boxes: &mut [FieldBox<'_>], main: Rect, state: &ToolFrameState) {
    for at in 0..boxes.len() {
        let others = boxes.iter().enumerate().filter(|(other, _)| *other != at).map(|(_, one)| one.rect);
        let kept: Vec<Rect> = ground.kept.iter().copied().chain([main]).chain(others).collect();
        if let Some(one) = boxes.get_mut(at).filter(|one| one.rect.intersects(main)) {
            one.rect = place_of(&Ground { kept: &kept, ..*ground }, &one.at, one.rect.size(), state);
        }
    }
}

/// What the fields of a place are drawn from.
pub(super) struct FieldsLook<'a, 'v> {
    pub(super) view: &'a ToolView<'v>,
    pub(super) look: &'a BoxLook<'a>,
}

/// THE BOX `one` DRAWN where it is laid, a row for each of its fields; dragged by a person, it stands where it is put.
pub(super) fn drawn(
    ctx: &Context,
    one: &FieldBox<'_>,
    from: &FieldsLook<'_, '_>,
    state: &mut ToolFrameState,
) -> Vec<ToolEvent> {
    let FieldsLook { view, look } = from;
    let area = Area::new(one.id).current_pos(one.rect.min).movable(true).fade_in(false).order(Order::Middle);
    let shown = area.show(ctx, |ui| {
        captions_only(ui);
        let rows = BoxRows { shown: &one.at.fields, layout: &view.spec.layout, whole: Whole::Place };
        Frame::popup(ui.style()).show(ui, |ui| fields(ui, view, &rows, look, state)).inner
    });
    if moved_by_hand(&shown.response) {
        let _was = state.moved.insert(anchor_name(one.at.anchor).to_owned(), shown.response.rect.min);
    }
    shown.inner
}
