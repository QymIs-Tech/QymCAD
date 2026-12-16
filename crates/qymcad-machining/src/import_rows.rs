//! WHAT OF THE PROJECT MAY BE BROUGHT INTO THE MACHINING: every assembly, part and body of the document as a row under
//! what it stands in - and, of a part with no body, every sketch that cuts a sheet - and how each stands to the
//! machining: fresh, brought in already, with no exact shape, not built. The one job owned here: that reading, for the
//! window the parts are chosen in and for what is selected before the command alike ([`crate::import_window`]).

use std::collections::{BTreeMap, BTreeSet};

use qymcad_cam::{CamSection, PartCopyId, ShapeSource, SourceOf};
use qymcad_doc::{
    AnyId, BodyRef, ComponentKind, ComponentRec, DocView, Id, ItemRef, SketchRec, body_display_name, display_name,
};
use qymcad_kernel_port::BodyKind;
use qymcad_ops::{BodyMade, DerivedFacts, ShownBody};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_select::Picked;
use qymcad_tool::{BenchView, RowCode, SlotValue};

use crate::sheet::cuts_sheet;
use crate::sketch_rows::drawn;

/// The beginning of the code of the row of a component: the number of its id follows.
const COMPONENT_ROW: &str = "import-component-";
/// The beginning of the code of the row of a body of a part of several: its place among the bodies of its node and
/// the number of that node follow.
const BODY_ROW: &str = "import-body-";
/// The beginning of the code of the row of a sketch that cuts a sheet: the number of its id follows.
const SHEET_ROW: &str = "import-sheet-";

/// How a body or a sheet stands to the machining.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportState {
    /// It may be brought in.
    Fresh,
    /// The part of the section it was brought in as.
    BroughtIn(PartCopyId),
    /// A mesh with no exact shape to machine.
    Mesh,
    /// An open sheet: it has no volume to machine.
    Sheet,
}

/// What a row brings in and how it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImportShape {
    /// The body, or the sketch that cuts a sheet.
    pub(crate) of: SourceOf,
    /// How it stands.
    pub(crate) state: ImportState,
}

/// What a row stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportSort {
    /// An assembly.
    Assembly,
    /// A part with nothing built.
    Unbuilt,
    /// A part of several bodies, or of sketches that cut sheets, each on a row under it.
    Several,
    /// A body, the one of its part or one of several on a row of its own; or a sheet.
    Shape(ImportShape),
}

/// A row of the project.
#[derive(Clone, Debug)]
pub(crate) struct ImportRow {
    /// The row, as its events name it.
    pub(crate) id: RowCode,
    /// Its name.
    pub(crate) name: Phrase,
    /// How many rows it stands under.
    pub(crate) depth: u8,
    /// What it stands for.
    pub(crate) sort: ImportSort,
}

impl ImportRow {
    /// What the row brings in, when it may.
    pub(crate) fn fresh(&self) -> Option<SourceOf> {
        self.shape().filter(|shape| shape.state == ImportState::Fresh).map(|shape| shape.of)
    }

    /// The body or the sheet of the row.
    pub(crate) fn shape(&self) -> Option<ImportShape> {
        match self.sort {
            ImportSort::Shape(shape) => Some(shape),
            ImportSort::Assembly | ImportSort::Unbuilt | ImportSort::Several => None,
        }
    }
}

/// A part brought in as a copy of a body: what it was copied from.
#[derive(Clone, Copy)]
struct OfBody {
    part: PartCopyId,
    component: Id<ComponentRec>,
    body: BodyRef,
}

/// WHAT STANDS NOW for the parts of `section`: the body of each copied from one ([`bodies_now`]), the sheet of each cut
/// by a sketch the document still holds - by that sketch alone, never by another or by a body. A part of neither is
/// left out.
pub(crate) fn sources_now(
    doc: DocView<'_>,
    facts: &dyn DerivedFacts,
    section: &CamSection,
) -> BTreeMap<PartCopyId, ShapeSource> {
    let bodies = bodies_now(facts, &facts.shown_bodies(), section);
    let sheets = section.parts().filter_map(|entry| {
        let sheet = entry.part.source.shape.sheet()?;
        doc.sketch(sheet.sketch()).map(|_| (entry.id, ShapeSource::Sheet(sheet)))
    });
    bodies.into_iter().map(|(part, body)| (part, ShapeSource::Body(body))).chain(sheets).collect()
}

/// THE BODIES THAT STAND NOW for the parts of `section` copied from bodies, each in the part it was copied from: that
/// very body, or what the steps after it made of it ([`DerivedFacts::standing_body`]): one of several bodies is
/// followed itself, never taken for its neighbour. A body no longer built, the step that made it deleted or drawn anew,
/// is the one solid of its part no other part brought in stands for, where there is one and no other body of the part
/// is sought so. A part with no such body is left out. `shown` is what the parts show ([`DerivedFacts::shown_bodies`]).
fn bodies_now(facts: &dyn DerivedFacts, shown: &[ShownBody], section: &CamSection) -> BTreeMap<PartCopyId, BodyRef> {
    let mut now: BTreeMap<PartCopyId, BodyRef> = BTreeMap::new();
    let mut lost: Vec<OfBody> = Vec::new();
    let copied = section.parts().filter_map(|entry| match entry.part.source.shape {
        ShapeSource::Body(body) => Some(OfBody { part: entry.id, component: entry.part.source.component, body }),
        ShapeSource::Sheet(_) => None,
    });
    for of in copied {
        let OfBody { part, component, body } = of;
        let stands = |body: &BodyRef| shown.contains(&ShownBody { body: *body, part: component });
        match facts.standing_body(body).filter(stands) {
            Some(body) => {
                let _first = now.insert(part, body);
            }
            None => lost.push(of),
        }
    }
    let taken: BTreeSet<BodyRef> = now.values().copied().collect();
    let sheet = |body| facts.body_facts(body).is_some_and(|facts| facts.made == BodyMade::Exact(BodyKind::Sheet));
    for of in &lost {
        let OfBody { part, component, body } = *of;
        let alone = lost.iter().all(|other| other.component != component || other.body == body);
        let of_part = shown.iter().filter(|one| one.part == component).map(|one| one.body);
        let mut free = of_part.filter(|body| !taken.contains(body) && !sheet(*body));
        if let (true, Some(body), None) = (alone, free.next(), free.next()) {
            let _first = now.insert(part, body);
        }
    }
    now
}

/// How the bodies and the sketches of the project stand to the machining.
struct Standing<'a> {
    facts: &'a dyn DerivedFacts,
    /// What stands for the parts brought in, each with its part.
    held: BTreeMap<SourceOf, PartCopyId>,
}

impl<'a> Standing<'a> {
    /// The standing to the parts of `section` of what the project of `view` holds.
    fn of(view: &BenchView<'a>, section: &CamSection) -> Standing<'a> {
        let mut held = BTreeMap::new();
        for (part, source) in sources_now(view.doc, view.facts, section) {
            held.entry(source.of()).or_insert(part);
        }
        Standing { facts: view.facts, held }
    }

    /// How `body` stands.
    fn body(&self, body: BodyRef) -> ImportShape {
        let made = || self.facts.body_facts(body).map(|facts| facts.made);
        let of = SourceOf::Body(body);
        let state = match self.held.get(&of) {
            Some(part) => ImportState::BroughtIn(*part),
            None => match made() {
                Some(BodyMade::Mesh) => ImportState::Mesh,
                Some(BodyMade::Exact(BodyKind::Sheet)) => ImportState::Sheet,
                Some(BodyMade::Exact(BodyKind::Solid)) | None => ImportState::Fresh,
            },
        };
        ImportShape { of, state }
    }

    /// How the sheet of `sketch` stands, if the machining holds it.
    fn sheet_held(&self, sketch: Id<SketchRec>) -> Option<ImportShape> {
        let of = SourceOf::Sketch(sketch);
        self.held.get(&of).map(|part| ImportShape { of, state: ImportState::BroughtIn(*part) })
    }
}

/// The sheets of every part, in the order of the timeline: each one held, and, of a part with no body that may come in
/// or has come in, each a sketch placed by the rebuild cuts.
fn sheets_of(
    view: &BenchView<'_>,
    standing: &Standing<'_>,
    of_part: &BTreeMap<Id<ComponentRec>, Vec<BodyRef>>,
) -> BTreeMap<Id<ComponentRec>, Vec<ImportShape>> {
    let machined = |body: &BodyRef| match standing.body(*body).state {
        ImportState::Fresh | ImportState::BroughtIn(_) => true,
        ImportState::Mesh | ImportState::Sheet => false,
    };
    let mut sheets: BTreeMap<Id<ComponentRec>, Vec<ImportShape>> = BTreeMap::new();
    for one in drawn(view.doc) {
        let cuts = || {
            let has_body = of_part.get(&one.component).is_some_and(|bodies| bodies.iter().any(machined));
            let placed = view.facts.sketch_plane(one.sketch).is_some() && !has_body;
            let of = SourceOf::Sketch(one.sketch);
            let fresh = ImportShape { of, state: ImportState::Fresh };
            view.doc.sketch(one.sketch).filter(|sketch| placed && cuts_sheet(sketch)).map(|_| fresh)
        };
        if let Some(sheet) = standing.sheet_held(one.sketch).or_else(cuts) {
            sheets.entry(one.component).or_default().push(sheet);
        }
    }
    sheets
}

/// THE ROWS OF THE PROJECT under `root` and it, as the tree lists them: an assembly over what stands in it, a part over
/// its bodies where it shows several, one with no body to machine over the sketches of it that cut a sheet. A sketch
/// whose sheet is held already stays on its row when a body is built of it.
pub(crate) fn import_rows(view: &BenchView<'_>, section: &CamSection, root: Id<ComponentRec>) -> Vec<ImportRow> {
    let shown = view.facts.shown_bodies();
    let mut of_part: BTreeMap<Id<ComponentRec>, Vec<BodyRef>> = BTreeMap::new();
    for one in &shown {
        of_part.entry(one.part).or_default().push(one.body);
    }
    let standing = Standing::of(view, section);
    let sheets = sheets_of(view, &standing, &of_part);
    let mut rows: Vec<ImportRow> = Vec::new();
    for nested in view.doc.components().nested(root) {
        let bodies = of_part.get(&nested.component.id).map_or(&[][..], Vec::as_slice);
        let cut = sheets.get(&nested.component.id).map_or(&[][..], Vec::as_slice);
        let sort = match (nested.component.kind, bodies, cut) {
            (ComponentKind::Assembly, _, _) => ImportSort::Assembly,
            (ComponentKind::Part, [], []) => ImportSort::Unbuilt,
            (ComponentKind::Part, [body], []) => ImportSort::Shape(standing.body(*body)),
            (ComponentKind::Part, _, _) => ImportSort::Several,
        };
        let depth = u8::try_from(nested.depth).unwrap_or(u8::MAX);
        let component = AnyId::Component(nested.component.id);
        let name = named(Arg::from(display_name(&view.doc, component)));
        let id = RowCode::numbered(COMPONENT_ROW, nested.component.id.raw());
        rows.extend(id.map(|id| ImportRow { id, name, depth, sort }));
        if sort == ImportSort::Several {
            let deeper = depth.saturating_add(1);
            let body_row = |body: &BodyRef| {
                let of_node = format!("{BODY_ROW}{}-", body.slot.index);
                let id = RowCode::numbered(&of_node, body.node.raw())?;
                let name = named(body_display_name(&view.doc, *body));
                Some(ImportRow { id, name, depth: deeper, sort: ImportSort::Shape(standing.body(*body)) })
            };
            rows.extend(bodies.iter().filter_map(body_row));
            let sheet_row = |shape: &ImportShape| {
                let SourceOf::Sketch(sketch) = shape.of else { return None };
                let name = named(Arg::from(display_name(&view.doc, AnyId::Sketch(sketch))));
                let id = RowCode::numbered(SHEET_ROW, sketch.raw())?;
                Some(ImportRow { id, name, depth: deeper, sort: ImportSort::Shape(*shape) })
            };
            rows.extend(cut.iter().filter_map(sheet_row));
        }
    }
    rows
}

/// The words of a row named `name`.
fn named(name: Arg) -> Phrase {
    Phrase::new(key!("cam-plan-part-row")).with("name", name)
}

/// The rows under the one at `at` of `rows`: those after it and deeper, up to the next as high.
pub(crate) fn under(rows: &[ImportRow], at: usize) -> &[ImportRow] {
    let (Some(over), Some(after)) = (rows.get(at), rows.get(at.saturating_add(1)..)) else { return &[] };
    let end = after.iter().position(|row| row.depth <= over.depth).unwrap_or(after.len());
    after.get(..end).unwrap_or_default()
}

/// What the row at `at` brings in: its own body or sheet, or every fresh one under it.
pub(crate) fn fresh_of(rows: &[ImportRow], at: usize) -> impl Iterator<Item = SourceOf> {
    let own = rows.get(at).into_iter();
    own.chain(under(rows, at)).filter_map(ImportRow::fresh)
}

/// WHAT `selected` BRINGS IN, each once, in the order selected: a component selected brings everything under it that
/// may come in, a sketch its sheet, anything else the body it stands on; one brought in already, or with no exact
/// shape, is left out.
pub(crate) fn fresh_selected(view: &BenchView<'_>, section: &CamSection, selected: &[Picked]) -> Vec<SourceOf> {
    let project = import_rows(view, section, view.doc.root());
    let fresh: BTreeSet<SourceOf> = project.iter().filter_map(ImportRow::fresh).collect();
    let mut sources: Vec<SourceOf> = Vec::new();
    for picked in selected {
        let of_one: Vec<SourceOf> =
            if let Picked { item: ItemRef::Record(AnyId::Component(component)), sub: None } = picked {
                let row = RowCode::numbered(COMPONENT_ROW, component.raw());
                let at = project.iter().position(|one| Some(&one.id) == row.as_ref());
                at.map(|at| fresh_of(&project, at).collect()).unwrap_or_default()
            } else {
                source_picked(&SlotValue::Item(*picked)).filter(|of| fresh.contains(of)).into_iter().collect()
            };
        for of in of_one {
            if !sources.contains(&of) {
                sources.push(of);
            }
        }
    }
    sources
}

/// THE SOURCE `value` NAMES: the sketch picked whole, or the body it stands on.
pub(crate) fn source_picked(value: &SlotValue) -> Option<SourceOf> {
    if let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Sketch(sketch)), sub: None }) = value {
        return Some(SourceOf::Sketch(*sketch));
    }
    value.body().map(SourceOf::Body)
}

/// The source `of` as the value of a slot: what [`source_picked`] reads back.
pub(crate) fn source_put(of: SourceOf) -> SlotValue {
    SlotValue::Item(Picked::whole(match of {
        SourceOf::Body(body) => ItemRef::Body(body),
        SourceOf::Sketch(sketch) => ItemRef::Record(AnyId::Sketch(sketch)),
    }))
}
