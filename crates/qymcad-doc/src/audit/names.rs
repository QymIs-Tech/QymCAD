//! The names a document's references stand on, checked against the table of topological names: the one job owned
//! here is [`NameTable::audit`].
//!
//! The table is derived (the rebuild fills it from what every landing reports), so these checks cannot run in
//! [`Document::audit`], which sees the authored data alone. The rebuild runs this one on the table it made, after
//! every node has landed, and hands the faults on beside the rest of what it derived.

use super::{AnyId, Document, Fault, FaultCode, FaultFacts, FaultPlace, Faults, NameId, each_record};

use crate::record::{Seen, Walker};
use crate::records::NameTable;

/// What a walk over one record's fields finds of topological names.
#[derive(Default)]
struct Held {
    names: Vec<NameId>,
}

impl Walker for Held {
    fn id(&mut self, _id: AnyId, _seen: Seen) -> Option<u64> {
        None
    }

    fn name(&mut self, name: NameId) -> Option<NameId> {
        self.names.push(name);
        None
    }
}

impl NameTable {
    /// Every fault of this table and of `doc`'s references against it, in the order the checks run: names filed
    /// under ids that are not their hashes ([`FaultCode::NameMisfiled`]), merges recorded between names the table
    /// does not hold or following another merge ([`FaultCode::AbsorptionDangling`]), and names a record or a face
    /// colour holds that no landing gave ([`FaultCode::NameUnknown`]).
    #[must_use]
    pub fn audit(&self, doc: &Document) -> Vec<Fault> {
        let mut faults = Faults::default();
        let misfiled = self.misfiled();
        if !misfiled.is_empty() {
            faults.say(FaultCode::NameMisfiled, FaultPlace::Document, FaultFacts::Names { names: misfiled });
        }
        let dangling: Vec<NameId> = self.dangling_absorptions().iter().map(|a| a.loser).collect();
        if !dangling.is_empty() {
            faults.say(FaultCode::AbsorptionDangling, FaultPlace::Document, FaultFacts::Names { names: dangling });
        }
        let view = doc.view();
        each_record(view, &mut |entry| {
            let mut held = Held::default();
            entry.read(&mut held);
            self.unknown(held.names, FaultPlace::Record(entry.id()), &mut faults);
        });
        for (part, faces) in &view.colours().faces {
            let names = faces.iter().map(|f| f.face).collect();
            self.unknown(names, FaultPlace::Record(AnyId::Component(*part)), &mut faults);
        }
        faults.list
    }

    /// Says the names of `names` the table does not hold, at `at`.
    fn unknown(&self, names: Vec<NameId>, at: FaultPlace, faults: &mut Faults) {
        let unknown: Vec<NameId> = names.into_iter().filter(|n| self.kind(*n).is_none()).collect();
        if !unknown.is_empty() {
            faults.say(FaultCode::NameUnknown, at, FaultFacts::Names { names: unknown });
        }
    }
}
