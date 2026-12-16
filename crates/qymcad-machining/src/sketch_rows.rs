//! THE SKETCHES OF THE PARTS BROUGHT IN, as the Machining shows them: each standing on the copy of its part in the view
//! while the CAD stands aside, and on a row of the plan under that part, with the tick it has in the tree of the CAD. The
//! one job owned here: which sketches those are, where each is carried, its row, and what a click, a double click and
//! the tick of the row ask. What a sketch is cut by is [`crate::taken`].

use qymcad_cam::{CamSection, PartCopyId};
use qymcad_doc::{AnyId, ComponentRec, FeatureKind, Id, ItemRef, SketchRec, Visibility, display_name};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scene::{Carried, HandShown, ItemLook, LookAsk};
use qymcad_select::Picked;
use qymcad_tool::{
    BenchAsk, BenchView, IconId, IconRef, ItemDelete, ItemExtras, ItemLit, ItemPlace, ItemTick, LaidBy, ListItem,
    ListPicked, RowCode, UiEvent,
};

use crate::taken::{PartWanted, part_drawn_in};

/// The beginning of the code of the row of a sketch: the number of its id follows.
const SKETCH_ROW: &str = "sketch-";

/// A sketch of the document and the component it is drawn in.
#[derive(Clone, Copy)]
pub(crate) struct DrawnIn {
    /// The sketch.
    sketch: Id<SketchRec>,
    /// The component of its node.
    component: Id<ComponentRec>,
}

impl DrawnIn {
    /// The sketch as an item of the view.
    fn item(self) -> ItemRef {
        ItemRef::Record(AnyId::Sketch(self.sketch))
    }
}

/// THE SKETCHES OF THE PARTS BROUGHT IN, in the order of the timeline: those of the components the parts of `section`
/// came from, read in one walk of the timeline.
pub(crate) fn sketches(view: &BenchView<'_>, section: &CamSection) -> Vec<DrawnIn> {
    let nodes = view.doc.timeline().in_order();
    let drawn = nodes.filter_map(|node| {
        if let FeatureKind::Sketch(sketch) = node.kind { Some(DrawnIn { sketch, component: node.part }) } else { None }
    });
    drawn.filter(|one| section.parts().any(|entry| entry.part.source.component == one.component)).collect()
}

/// THE PART A SKETCH STANDS ON, in the view and in the plan: of two brought in from its component, the one the active
/// setup holds, as its curves are taken ([`part_drawn_in`]).
pub(crate) fn stands_on(section: &CamSection, drawn: DrawnIn) -> Option<PartCopyId> {
    let setup = section.active_setup().map(|entry| entry.id);
    part_drawn_in(section, drawn.component, PartWanted { kept: &[], setup }).map(|entry| entry.id)
}

/// THE LOOKS THAT STAND THE SKETCHES ON THE COPIES ([`LookAsk::Beside`]); none while the tool in hand lays its own
/// bodies in their place.
pub(crate) fn looks(view: &BenchView<'_>, section: &CamSection) -> Vec<ItemLook> {
    match view.laid_by {
        LaidBy::Tool => Vec::new(),
        LaidBy::Workbench => {
            let beside = |one: DrawnIn| ItemLook { item: one.item(), ask: LookAsk::Beside };
            sketches(view, section).into_iter().map(beside).collect()
        }
    }
}

/// WHERE THE SKETCHES ARE CARRIED: from where each stands in the CAD now onto the copy of its part, which stays where
/// the part stood as it came in. None while a sketch is open: it is drawn on its plane in the CAD.
pub(crate) fn carried(view: &BenchView<'_>, section: &CamSection) -> Vec<Carried> {
    if view.sketch.is_some() {
        return Vec::new();
    }
    let onto = |one: DrawnIn| {
        let part = section.part(stands_on(section, one)?)?;
        let stands = qymcad_ops::seen_world(view.doc, view.facts, AnyId::Component(one.component)).ok()?;
        Some(Carried { item: one.item(), by: part.placed.then(stands.inverse()) })
    };
    sketches(view, section).into_iter().filter_map(onto).collect()
}

/// THE ROW OF A SKETCH under its part: lit while the sketch is selected, ticked as in the tree of the CAD.
pub(crate) fn row(view: &BenchView<'_>, drawn: DrawnIn) -> Option<ListItem> {
    let record = AnyId::Sketch(drawn.sketch);
    let selected = view.selection.items().contains(&Picked::whole(drawn.item()));
    Some(ListItem {
        id: RowCode::numbered(SKETCH_ROW, drawn.sketch.raw())?,
        text: Phrase::new(key!("cam-plan-sketch-row")).with("name", Arg::from(display_name(&view.doc, record))),
        icon: Some(IconRef::Builtin(IconId::SketchPolygon)),
        about: Some(record),
        delete: ItemDelete::Kept,
        lit: if selected { ItemLit::Lit } else { ItemLit::Plain },
        extras: ItemExtras {
            place: ItemPlace::at(1),
            tick: match view.eyes.ticked(drawn.sketch) {
                Visibility::Shown => ItemTick::On,
                Visibility::Hidden => ItemTick::Off,
            },
            hint: Some(Phrase::new(key!("cam-plan-sketch-hint"))),
            ..ItemExtras::default()
        },
    })
}

/// WHAT `event` ON THE ROW OF A SKETCH ASKS: a click selects the sketch or gives it to the tool in hand, a double click
/// opens it, the tick shows or hides it; `None` for an event of another row.
pub(crate) fn event(event: &UiEvent, view: &BenchView<'_>, section: &CamSection) -> Option<BenchAsk> {
    let of_row = |picked: &ListPicked| {
        let number = picked.item.number(SKETCH_ROW)?;
        sketches(view, section).into_iter().find(|one| one.sketch.raw() == number)
    };
    if let UiEvent::ListPicked(picked) = event {
        return of_row(picked).map(|drawn| BenchAsk::Pick(AnyId::Sketch(drawn.sketch)));
    }
    if let UiEvent::ListOpened(picked) = event {
        return of_row(picked).map(|drawn| BenchAsk::OpenSketch(drawn.sketch));
    }
    let UiEvent::ListTicked(picked) = event else { return None };
    let drawn = of_row(picked)?;
    let visibility = match view.eyes.ticked(drawn.sketch) {
        Visibility::Shown => Visibility::Hidden,
        Visibility::Hidden => Visibility::Shown,
    };
    Some(BenchAsk::HandShow(HandShown { item: drawn.item(), visibility }))
}
