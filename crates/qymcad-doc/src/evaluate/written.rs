//! Whether a step on the sketches wrote anything the values of the document are worked out from. The one job owned here:
//! telling a step whose values are those of the revision before.

use super::walk::by_ref;
use crate::record::Between;
use crate::records::SketchRec;
use crate::{Document, SketchItem, Store, Value};

/// WHETHER THE SKETCHES OF TWO DOCUMENTS ALIKE IN ALL ELSE MAY GIVE OTHER VALUES: a sketch was added or taken out, a
/// record holding a value was written, or a name stands at a place that reads the geometry.
pub(crate) fn values_written(between: Between<'_, Document>) -> bool {
    let Between { was, now } = between;
    let before = was.view();
    let after = now.view();
    before.sketches().len() != after.sketches().len()
        || after.names().all().any(|named| crate::reads_geometry(named.key))
        || after
            .sketches()
            .iter()
            .any(|now| before.sketch(now.id).is_none_or(|was| sketch_values_written(Between { was, now })))
}

/// Whether a record holding a value was written between two states of a sketch.
fn sketch_values_written(between: Between<'_, SketchRec>) -> bool {
    let Between { was, now } = between;
    wrote(Between { was: &was.constraints, now: &now.constraints }, |c| c.dimension.is_some())
        || wrote(Between { was: &was.figures, now: &now.figures }, |r| any(|met| by_ref::figure_values(r, met)))
        || wrote(Between { was: &was.patterns, now: &now.patterns }, |r| any(|met| by_ref::pattern_values(r, met)))
        || wrote(Between { was: &was.texts, now: &now.texts }, |r| any(|met| by_ref::text_values(r, met)))
        || wrote(Between { was: &was.entities, now: &now.entities }, |r| any(|met| by_ref::entity_values(r, met)))
}

/// Whether `walk`, a walk over the values of a record, meets any.
fn any(walk: impl FnOnce(&mut dyn FnMut(SketchItem, &Value))) -> bool {
    let mut met = false;
    walk(&mut |_, _| met = true);
    met
}

/// Whether a record `holds` says of was written, as it was or as it is; taken so where the log does not say.
fn wrote<T>(between: Between<'_, Store<T>>, holds: impl Fn(&T) -> bool) -> bool {
    let Between { was, now } = between;
    now.written_between(was)
        .known()
        .is_none_or(|ids| ids.iter().any(|id| [was.get(*id), now.get(*id)].into_iter().flatten().any(&holds)))
}
