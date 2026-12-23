//! The check of a document after a step on a sound one: [`Document::audit_since`]. The one job owned here is naming
//! the records whose faults may have changed; the rules are those of [`Document::audit`], run over them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use rustc_hash::FxHashMap;

use super::{Census, Fault, Others, audited, sketch::round_of};
use crate::record::{Asked, Between, RefRole, each_item, each_record_of, raw_of, written_items};
use crate::records::SketchRec;
use crate::{DocView, Document, Id};

/// WHO NAMES WHOM INSIDE THE SKETCHES, kept from check to check and shared by its clones: caught up to the document
/// asked about through the logs of its stores, forward or back.
#[derive(Clone, Default)]
pub struct KeptReferrers {
    memory: Arc<Mutex<Referrers>>,
}

impl fmt::Debug for KeptReferrers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

/// An item of a sketch naming another. The sketch is told: a damaged draft may hold one number in two sketches, and
/// one of them forgotten leaves the other.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Holder {
    sketch: Id<SketchRec>,
    number: u64,
}

/// The items naming each number, and the sketches they were read from.
#[derive(Default)]
struct Referrers {
    /// The sketches described, as they stood.
    sketches: BTreeMap<Id<SketchRec>, SketchRec>,
    /// The items naming each number as their structure.
    by_number: FxHashMap<u64, BTreeSet<Holder>>,
}

impl Referrers {
    /// Brought to the sketches of `view`: the items written since are read, every item of a sketch met anew.
    fn catch_up(&mut self, view: DocView<'_>) {
        let gone: Vec<Id<SketchRec>> = self.sketches.keys().copied().filter(|id| view.sketch(*id).is_none()).collect();
        for was in gone.into_iter().filter_map(|id| self.sketches.remove(&id)).collect::<Vec<SketchRec>>() {
            self.forget(&was, Asked::Every);
        }
        for now in view.sketches().iter() {
            if let Some(was) = self.sketches.remove(&now.id) {
                let mut numbers = BTreeSet::new();
                written_items(Between { was: &was, now }, &mut numbers);
                self.forget(&was, Asked::Items(&numbers));
                self.learn(now, Asked::Items(&numbers));
            } else {
                self.learn(now, Asked::Every);
            }
            self.sketches.insert(now.id, now.clone());
        }
    }

    /// What the items `asked` of `sketch` name taken in.
    fn learn(&mut self, sketch: &SketchRec, asked: Asked<'_>) {
        let mut read = 0;
        each_item(sketch, asked, &mut |entry| {
            read += 1;
            let holder = Holder { sketch: sketch.id, number: raw_of(entry.stored) };
            for named in entry.refs().refs().iter().filter(|named| named.role == RefRole::Structure) {
                self.by_number.entry(raw_of(named.id)).or_default().insert(holder);
            }
        });
        qymcad_math::work::did(qymcad_math::work::WorkKind::RecordAudited, read);
    }

    /// What the items `asked` of `sketch` name taken out.
    fn forget(&mut self, sketch: &SketchRec, asked: Asked<'_>) {
        each_item(sketch, asked, &mut |entry| {
            let holder = Holder { sketch: sketch.id, number: raw_of(entry.stored) };
            for number in entry.refs().refs().iter().filter(|n| n.role == RefRole::Structure).map(|n| raw_of(n.id)) {
                if let Some(holders) = self.by_number.get_mut(&number) {
                    holders.remove(&holder);
                    if holders.is_empty() {
                        self.by_number.remove(&number);
                    }
                }
            }
        });
    }
}

impl Document {
    /// THE FAULTS OF THE DOCUMENT AFTER A STEP ON `was`, A DOCUMENT WITHOUT A FAULT: what [`Document::audit`] answers,
    /// read from every record outside the sketches and, of the items of sketches, from those the step wrote, those
    /// naming one it wrote, and the contours lying round through one it wrote. A rule reads a record and what the
    /// record names; where the step wrote neither, it answers as it did on `was`: no fault. After a document with a
    /// fault ask [`Document::audit`]. `kept` is handed from check to check.
    #[must_use]
    pub fn audit_since(&self, was: &Document, kept: &KeptReferrers) -> Vec<Fault> {
        let view = self.view();
        // a sketch standing under an id not its own has no state before to be told from
        if view.sketches().ids().zip(view.sketches().iter()).any(|(stored, sketch)| stored != sketch.id) {
            return self.audit();
        }
        let written = written(Between { was, now: self });
        let mut asked = written.clone();
        {
            let mut memory = kept.memory.lock().unwrap_or_else(PoisonError::into_inner);
            memory.catch_up(view);
            let holders = written.iter().filter_map(|number| memory.by_number.get(number)).flatten();
            asked.extend(holders.map(|holder| holder.number));
        }
        for sketch in view.sketches().iter() {
            for contour in written.iter().filter_map(|raw| sketch.contours.get(Id::from_raw(*raw))) {
                asked.extend(round_of(sketch, contour).iter().map(|id| id.raw()));
            }
        }
        let mut entries = Vec::new();
        each_record_of(view, Asked::Items(&asked), &mut |entry| entries.push(entry));
        let census = Census::among(&entries, Others { view, asked: &asked });
        audited(view, &entries, &census)
    }
}

/// The numbers a step wrote: of the items of every sketch, and of the records outside the sketches that were not there
/// before - an item may already stand under such a number.
fn written(between: Between<'_, Document>) -> BTreeSet<u64> {
    let Between { was, now } = between;
    let before = numbers_outside(was.view());
    let mut out: BTreeSet<u64> = numbers_outside(now.view()).difference(&before).copied().collect();
    for sketch in now.view().sketches().iter() {
        if let Some(was) = was.view().sketch(sketch.id) {
            written_items(Between { was, now: sketch }, &mut out);
        } else {
            each_item(sketch, Asked::Every, &mut |entry| out.extend([raw_of(entry.stored), raw_of(entry.id())]));
        }
    }
    // the items of a sketch taken out are gone: whoever still names one is asked
    for sketch in was.view().sketches().iter().filter(|sketch| now.view().sketch(sketch.id).is_none()) {
        each_item(sketch, Asked::Every, &mut |entry| out.extend([raw_of(entry.stored)]));
    }
    out
}

/// The numbers of the records outside the sketches.
fn numbers_outside(view: DocView<'_>) -> BTreeSet<u64> {
    let mut out = BTreeSet::new();
    each_record_of(view, Asked::Items(&BTreeSet::new()), &mut |entry| {
        out.insert(raw_of(entry.id()));
    });
    out
}
