//! WHAT OF THE PROJECT MAY BE BROUGHT INTO THE MACHINING: every assembly, part and body of the document as a row under
//! what it stands in, and how each body stands to the machining - fresh, brought in already, with no exact shape, not
//! built. The one job owned here: that reading, for the window the parts are chosen in and for what is selected before
//! the command alike ([`crate::import_window`]).

use std::collections::{BTreeMap, BTreeSet};

use qymcad_cam::{CamSection, PartCopyId, PartEntry, PartSource};
use qymcad_doc::{AnyId, BodyRef, ComponentKind, ComponentRec, Id, ItemRef, body_display_name, display_name};
use qymcad_kernel_port::BodyKind;
use qymcad_ops::{BodyMade, DerivedFacts, ShownBody};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_select::Picked;
use qymcad_tool::{BenchView, RowCode, SlotValue};

/// The beginning of the code of the row of a component: the number of its id follows.
const COMPONENT_ROW: &str = "import-component-";
/// The beginning of the code of the row of a body of a part of several: its place among the bodies of its node and
/// the number of that node follow.
const BODY_ROW: &str = "import-body-";

/// How a body stands to the machining.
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

/// A body of a row and how it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ImportBody {
    /// The body.
    pub(crate) body: BodyRef,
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
    /// A part of several bodies, each on a row under it.
    Bodies,
    /// A body: the one of its part, or one of several on a row of its own.
    Body(ImportBody),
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
    /// The body of the row that may be brought in.
    pub(crate) fn fresh(&self) -> Option<BodyRef> {
        match self.sort {
            ImportSort::Body(ImportBody { body, state: ImportState::Fresh }) => Some(body),
            ImportSort::Body(_) | ImportSort::Assembly | ImportSort::Unbuilt | ImportSort::Bodies => None,
        }
    }
}

/// THE BODIES THAT STAND NOW for the parts of `section`, each in the part it was copied from: that very body, or what
/// the steps after it made of it ([`DerivedFacts::standing_body`]) - one of several bodies is followed itself, never
/// taken for its neighbour. A body no longer built - the step that made it deleted or drawn anew - is the one solid of
/// its part no other part brought in stands for, where there is one and no other body of the part is sought so. A part
/// with no such body is left out. `shown` is what the parts show ([`DerivedFacts::shown_bodies`]).
pub(crate) fn bodies_now(
    facts: &dyn DerivedFacts,
    shown: &[ShownBody],
    section: &CamSection,
) -> BTreeMap<PartCopyId, BodyRef> {
    let mut now: BTreeMap<PartCopyId, BodyRef> = BTreeMap::new();
    let mut lost: Vec<PartEntry<'_>> = Vec::new();
    for entry in section.parts() {
        let PartSource { component, body } = entry.part.source;
        let stands = |body: &BodyRef| shown.contains(&ShownBody { body: *body, part: component });
        match facts.standing_body(body).filter(stands) {
            Some(body) => {
                let _first = now.insert(entry.id, body);
            }
            None => lost.push(entry),
        }
    }
    let taken: BTreeSet<BodyRef> = now.values().copied().collect();
    let sheet = |body| facts.body_facts(body).is_some_and(|facts| facts.made == BodyMade::Exact(BodyKind::Sheet));
    for entry in &lost {
        let PartSource { component, body } = entry.part.source;
        let alone = lost.iter().map(|other| other.part.source).all(|o| o.component != component || o.body == body);
        let of_part = shown.iter().filter(|one| one.part == component).map(|one| one.body);
        let mut free = of_part.filter(|body| !taken.contains(body) && !sheet(*body));
        if let (true, Some(body), None) = (alone, free.next(), free.next()) {
            let _first = now.insert(entry.id, body);
        }
    }
    now
}

/// How the bodies of the project stand to the machining.
struct Standing<'a> {
    facts: &'a dyn DerivedFacts,
    /// The bodies that stand for the parts brought in, each with its part.
    held: BTreeMap<BodyRef, PartCopyId>,
}

impl<'a> Standing<'a> {
    /// The standing to the parts of `section` of the bodies `shown`.
    fn of(facts: &'a dyn DerivedFacts, shown: &[ShownBody], section: &CamSection) -> Standing<'a> {
        let mut held = BTreeMap::new();
        for (part, body) in bodies_now(facts, shown, section) {
            held.entry(body).or_insert(part);
        }
        Standing { facts, held }
    }

    /// How `body` stands.
    fn body(&self, body: BodyRef) -> ImportBody {
        let made = || self.facts.body_facts(body).map(|facts| facts.made);
        let state = match self.held.get(&body) {
            Some(part) => ImportState::BroughtIn(*part),
            None => match made() {
                Some(BodyMade::Mesh) => ImportState::Mesh,
                Some(BodyMade::Exact(BodyKind::Sheet)) => ImportState::Sheet,
                Some(BodyMade::Exact(BodyKind::Solid)) | None => ImportState::Fresh,
            },
        };
        ImportBody { body, state }
    }
}

/// THE ROWS OF THE PROJECT under `root` and it, as the tree lists them: an assembly over what stands in it, a part
/// over its bodies where it shows several.
pub(crate) fn import_rows(view: &BenchView<'_>, section: &CamSection, root: Id<ComponentRec>) -> Vec<ImportRow> {
    let shown = view.facts.shown_bodies();
    let mut of_part: BTreeMap<Id<ComponentRec>, Vec<BodyRef>> = BTreeMap::new();
    for one in &shown {
        of_part.entry(one.part).or_default().push(one.body);
    }
    let standing = Standing::of(view.facts, &shown, section);
    let mut rows: Vec<ImportRow> = Vec::new();
    for nested in view.doc.components().nested(root) {
        let bodies = of_part.get(&nested.component.id).map_or(&[][..], Vec::as_slice);
        let sort = match (nested.component.kind, bodies) {
            (ComponentKind::Assembly, _) => ImportSort::Assembly,
            (ComponentKind::Part, []) => ImportSort::Unbuilt,
            (ComponentKind::Part, [body]) => ImportSort::Body(standing.body(*body)),
            (ComponentKind::Part, _) => ImportSort::Bodies,
        };
        let depth = u8::try_from(nested.depth).unwrap_or(u8::MAX);
        let component = AnyId::Component(nested.component.id);
        let name = named(Arg::from(display_name(&view.doc, component)));
        let id = RowCode::numbered(COMPONENT_ROW, nested.component.id.raw());
        rows.extend(id.map(|id| ImportRow { id, name, depth, sort }));
        if sort == ImportSort::Bodies {
            let body_row = |body: &BodyRef| {
                let of_node = format!("{BODY_ROW}{}-", body.slot.index);
                let id = RowCode::numbered(&of_node, body.node.raw())?;
                let name = named(body_display_name(&view.doc, *body));
                Some(ImportRow {
                    id,
                    name,
                    depth: depth.saturating_add(1),
                    sort: ImportSort::Body(standing.body(*body)),
                })
            };
            rows.extend(bodies.iter().filter_map(body_row));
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

/// The bodies the row at `at` brings in: its own, or every fresh one under it.
pub(crate) fn fresh_of(rows: &[ImportRow], at: usize) -> impl Iterator<Item = BodyRef> {
    let own = rows.get(at).into_iter();
    own.chain(under(rows, at)).filter_map(ImportRow::fresh)
}

/// THE BODIES `selected` BRINGS IN, each once, in the order selected: a component selected brings every body under it
/// that may come in, anything else the body it stands on; one brought in already, or with no exact shape, is left out.
pub(crate) fn fresh_selected(view: &BenchView<'_>, section: &CamSection, selected: &[Picked]) -> Vec<BodyRef> {
    let project = import_rows(view, section, view.doc.root());
    let fresh: BTreeSet<BodyRef> = project.iter().filter_map(ImportRow::fresh).collect();
    let mut bodies: Vec<BodyRef> = Vec::new();
    for picked in selected {
        let of_one: Vec<BodyRef> =
            if let Picked { item: ItemRef::Record(AnyId::Component(component)), sub: None } = picked {
                let row = RowCode::numbered(COMPONENT_ROW, component.raw());
                let at = project.iter().position(|one| Some(&one.id) == row.as_ref());
                at.map(|at| fresh_of(&project, at).collect()).unwrap_or_default()
            } else {
                SlotValue::Item(*picked).body().filter(|body| fresh.contains(body)).into_iter().collect()
            };
        for body in of_one {
            if !bodies.contains(&body) {
                bodies.push(body);
            }
        }
    }
    bodies
}
