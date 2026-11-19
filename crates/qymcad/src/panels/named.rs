//! THE NAMED VALUES OF THE DOCUMENT a formula field offers while a name is typed ([`qymcad_doc::drivers`]: every
//! parameter and every named value, with its path, its number and its quantity), worked out once for a revision of the
//! document and read by every field after it: a card or a panel of a workbench, the box of the tool in hand, the
//! parameters window and the card of a node.
//!
//! Reported behaviour: each of those drew its own list every frame, the walk of every parameter and every name with
//! the path and the spec of each, once per card and panel drawn; the card of a node alone kept its list.

use std::sync::{Arc, Mutex};

use qymcad_doc::{DocKey, DriverRow, drivers};
use qymcad_ops::OpsSettle;

use crate::program::World;

/// The list last worked out and the revision it was worked out for.
#[derive(Default)]
pub(crate) struct NamedValues {
    kept: Mutex<Option<Kept>>,
}

/// A list kept for the document of `key`.
struct Kept {
    key: DocKey,
    rows: Arc<Vec<DriverRow>>,
}

/// The named values of the document as it stands: the kept list while the document is the one it was worked out for,
/// else worked out now and kept.
pub(crate) fn named_values(world: &World) -> Arc<Vec<DriverRow>> {
    let read = world.session.read();
    let key = read.state().key;
    if let Ok(kept) = world.named.kept.lock()
        && let Some(kept) = kept.as_ref()
        && kept.key == key
    {
        return Arc::clone(&kept.rows);
    }
    let specs = OpsSettle::new(world.pool.budget());
    let rows = Arc::new(drivers(&read.doc(), &read.state().evaluation, &specs));
    if let Ok(mut kept) = world.named.kept.lock() {
        *kept = Some(Kept { key, rows: Arc::clone(&rows) });
    }
    rows
}
