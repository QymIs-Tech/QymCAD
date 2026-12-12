//! Where a copy, a cut and a paste of a sketch go: the sketch they read and land in, the filters of what is taken, and
//! the command of a workbench the program runs.

use super::{
    AnyId, Arg, Ask, Code, CommandAsk, CommandId, ComponentKind, FileFilter, Format, ItemRef, Origin, Phrase, World,
    code, key,
};
use qymcad_io::FORMATS;

/// WHERE COMPONENTS ARE PASTED, as the released program pasted them: into the sub-assembly selected alone, into the
/// parent of the part selected alone ("Paste here" on a row selects it first), and otherwise into the assembly worked
/// in.
/// The component a paste goes into: the component selected, else the one worked in.
fn sketch_into(read: qymcad_session::SessionView<'_>) -> qymcad_doc::Id<qymcad_doc::ComponentRec> {
    match read.selection().items() {
        [qymcad_select::Picked { item: ItemRef::Record(AnyId::Component(component)), .. }] => *component,
        _ => qymcad_ops::component_worked_in(read.doc(), read.context()),
    }
}

/// WHERE A SKETCH PASTED LANDS: onto the face or the datum plane selected alone, as the pro-CAD programs paste a
/// sketch onto the plane selected - in the part that holds it, or, while a part is worked in, in that part, a face of
/// another read in context ([`qymcad_ops::seat_on`]); else on its own plane in the component of [`sketch_into`].
///
/// # Errors
/// The face selected is not flat, so no sketch lies on it.
pub(super) fn sketch_landing(
    read: qymcad_session::SessionView<'_>,
) -> Result<qymcad_ops::SketchLanding, qymcad_doc::Refusal> {
    let doc = read.doc();
    let worked_in = qymcad_ops::component_worked_in(doc, read.context());
    let in_a_part = doc.component(worked_in).is_some_and(|component| component.kind == ComponentKind::Part);
    let onto = |holder: Option<qymcad_doc::Id<qymcad_doc::ComponentRec>>, plane| {
        let into = if in_a_part { Some(worked_in) } else { holder };
        into.map(|into| qymcad_ops::SketchLanding { into, onto: Some(plane) })
    };
    let picked = match read.selection().items() {
        [qymcad_select::Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: None }] => {
            let holder = qymcad_doc::node_holding(doc, AnyId::Plane(*plane)).map(|node| node.part);
            onto(holder, qymcad_doc::SketchPlane::Datum(*plane))
        }
        // a face of what a workbench lays carries no sketch: a face of a body of the CAD alone
        [qymcad_select::Picked { item: _, sub: Some(sub) }]
            if sub.kind() == qymcad_doc::TopoKind::Face
                && let Some(body) = sub.body() =>
        {
            let facts = read.facts();
            let face = qymcad_ops::seen_face(doc, &facts, body, sub.name());
            let base = qymcad_ops::DatumBase { on: qymcad_ops::DatumOn::PlaneFace, body, geometry: &face };
            if let Some(refusal) = qymcad_ops::datum_base_refusal(&facts, base) {
                return Err(refusal);
            }
            onto(qymcad_doc::part_of_body(doc, body), qymcad_doc::SketchPlane::Face { body, face })
        }
        _ => None,
    };
    Ok(picked.unwrap_or_else(|| qymcad_ops::SketchLanding { into: sketch_into(read), onto: None }))
}

/// The assembly components pasted go into: the assembly of the component selected, else the component worked in.
pub(super) fn paste_into(read: qymcad_session::SessionView<'_>) -> qymcad_doc::Id<qymcad_doc::ComponentRec> {
    let doc = read.doc();
    let worked_in = qymcad_ops::component_worked_in(doc, read.context());
    let into = sketch_into(read);
    if into == worked_in { worked_in } else { qymcad_ops::assembly_at(doc, into).unwrap_or(worked_in) }
}

/// The chooser's filters of the formats `takes` takes, each named by the table's own name. Each extension in both
/// cases: a chooser matches the case on some systems, and a `PART.STP` would not be shown, as the released filters
/// said.
pub(super) fn filters(takes: impl Fn(&Format) -> bool) -> Vec<FileFilter> {
    FORMATS
        .iter()
        .filter(|format| takes(format))
        .map(|format| {
            let name = Phrase::new(key!("file-filter")).with("name", Arg::Text(format.name.to_owned()));
            file_filter(name, format.extensions)
        })
        .collect()
}

/// A filter of the chooser named `name` of the files of `extensions`, each in both cases (see [`filters`]).
pub(super) fn file_filter(name: Phrase, extensions: &[&str]) -> FileFilter {
    let extensions =
        extensions.iter().flat_map(|extension| [(*extension).to_owned(), extension.to_ascii_uppercase()]).collect();
    FileFilter { name, extensions }
}

/// The copy tool of the sketch's workbench.
pub(super) const SKETCH_COPY: Code = code!("clip-copy");
/// The cut tool of the sketch's workbench.
pub(super) const SKETCH_CUT: Code = code!("clip-cut");
/// The insert tool of the sketch's workbench.
pub(super) const SKETCH_PASTE: Code = code!("paste");

/// The command `tool` of the workbench worked in, run from `origin`; `None` when that workbench has no such command.
pub(crate) fn bench_command(world: &World, tool: Code, origin: Origin) -> Option<Ask> {
    let command = CommandId { bench: world.active_bench()?, command: tool };
    world.registry.commands().row(&command)?;
    Some(Ask::Command(CommandAsk { command, origin }))
}
