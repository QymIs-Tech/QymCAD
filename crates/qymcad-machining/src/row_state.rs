//! WHAT THE ROW OF AN OPERATION OR OF A SETUP IN THE PLAN SAYS OF ITS WORK: whether its path is ready, being
//! computed, cut over an old copy of its part, cut in a piece nothing holds, refused or left out, and how long it
//! takes. The one job owned here: that word read off the path the view shows ([`PathAt::seen`]) and off the marks the
//! last rebuild left standing - for the plan, for the menu of a row and for the writing of a program alike; a setup
//! says what the worst of its operations does.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_cam::{CamSection, OperationEntry, OperationId, RowUse, SetupId};
use qymcad_kernel_port::Stop;
use qymcad_math::Fnv128;
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps};
use qymcad_phrase::{Arg, Key, Notice, Phrase, Said, key};
use qymcad_tool::{BenchView, ItemState, RowCode, Watched, WorkState, WorkbenchId};
use qymcad_toolpath::AxisFeeds;

use crate::clash_view::{ClashRead, clashes_said, clashes_seen};
use crate::derived::{Seen, seen};
use crate::kept::OwnSection;
use crate::kit::Flying;
use crate::named::{OperationSort, RowSort, SectionRecord, operation_names, worked_named};
use crate::path_view::{PathAt, PathFound, Paths};
use crate::setup_bodies::BodiesOf;
use crate::surfaces::FinestCuts;

/// `notice` of an operation as its setup says it: named by the operation.
pub(crate) fn said_in_setup(name: Phrase, notice: Notice) -> Notice {
    Notice { tone: notice.tone, phrase: SaidOf { operation: name, why: notice.phrase }.phrase() }
}

/// Words and the operation they are of.
struct SaidOf {
    operation: Phrase,
    why: Phrase,
}

impl SaidOf {
    /// The words named by their operation.
    fn phrase(self) -> Phrase {
        Phrase::new(key!("cam-operation-said"))
            .with("operation", Arg::Phrase(Box::new(self.operation)))
            .with("why", Arg::Phrase(Box::new(self.why)))
    }
}

/// What the words of a row are read off.
#[derive(Clone)]
pub(crate) struct RowsRead<'a> {
    section: &'a CamSection,
    /// The paths of its operations.
    paths: Paths<'a>,
    facts: &'a dyn DerivedFacts,
    /// The marks the last rebuild left standing, by the row each is about.
    standing: BTreeMap<&'a RowCode, &'a Watched>,
    /// The section as the document keeps it, with the copies of the parts.
    sides: Option<&'a qymcad_doc::Section>,
    /// What the rows of the operations cut in a piece let go before them say of it, and of those whose tool is touched
    /// off on a face that may not be there to touch.
    loose: BTreeMap<OperationId, Phrase>,
    /// How finely the parts are read where the paths are checked against them.
    finest: FinestCuts,
}

/// Whose rows are read: the workbench and the section it keeps.
#[derive(Clone, Copy)]
pub(crate) struct RowsOf<'a> {
    /// The workbench.
    pub(crate) bench: &'a WorkbenchId,
    /// Its section.
    pub(crate) own: &'a OwnSection,
}

/// What the row of an operation says.
#[derive(Clone, Debug)]
pub(crate) struct RowSeen {
    /// Its state, and what it says under the pointer.
    pub(crate) state: ItemState,
    /// How long it is cut, seconds; `None` while its path is not there.
    pub(crate) seconds: Option<f64>,
}

impl<'a> RowsRead<'a> {
    /// The rows of `section`, the one `own` reads of the document, as `view` stands.
    pub(crate) fn of(view: &BenchView<'a>, own: &RowsOf<'_>, section: &'a CamSection) -> RowsRead<'a> {
        let RowsOf { bench, own } = *own;
        let mut standing = BTreeMap::new();
        for owned in view.standing.iter().filter(|owned| owned.bench == *bench) {
            standing.entry(&owned.item.about).or_insert(&owned.item);
        }
        let sides = view.doc.section(own.code());
        let paths = own.paths_of(BodiesOf { held: section, sides });
        let (loose, finest) = (loose_words(section, own, view), FinestCuts::of(section));
        RowsRead { section, paths, facts: view.facts, standing, sides, loose, finest }
    }

    /// The words the last rebuild left standing on the row `about`.
    pub(crate) fn standing(&self, about: &RowCode) -> Option<Notice> {
        self.standing.get(about).and_then(|watched| watched.notice.clone())
    }

    /// WHAT THE ROW OF `entry` SAYS, its work used as `used` and timed by the rapids of its machine `machine`: left
    /// out, its path refused, being computed, cut over curves or a part changed in the CAD since, cut in a piece
    /// nothing holds, its tool striking a clamp or a part, or ready.
    pub(crate) fn operation(&self, entry: OperationEntry<'a>, used: RowUse, machine: Option<&Flying>) -> RowSeen {
        let says = |state, said| RowSeen { state: ItemState { state, said }, seconds: None };
        if used == RowUse::Suppressed {
            return says(WorkState::Suppressed, Phrase::new(key!("cam-state-suppressed")));
        }
        let at = match self.paths.at(entry) {
            Ok(at) => at,
            Err(refusal) => return says(WorkState::Refused, refusal.phrase()),
        };
        match at.seen(self.facts) {
            Seen::Refused(why) => says(WorkState::Refused, self.refused_said(entry, why)),
            Seen::Waiting => says(WorkState::Computing, Phrase::new(key!("cam-state-computing"))),
            Seen::Ready(found) => {
                let seconds =
                    machine.and_then(|machine| match time_seen(&at, &found, machine.rapids.rates, self.facts) {
                        Seen::Ready(seconds) => Some(seconds),
                        Seen::Waiting | Seen::Refused(_) => None,
                    });
                let clashed = || match self.clashes_of(&at, &found, machine?) {
                    Seen::Ready(said) => said,
                    Seen::Waiting | Seen::Refused(_) => None,
                };
                let state = if let Some(old) = self.old_copy(entry) {
                    ItemState { state: WorkState::Outdated, said: old.phrase }
                } else if let Some(said) = self.loose.get(&entry.id) {
                    ItemState { state: WorkState::Warned, said: said.clone() }
                } else if let Some(said) = clashed() {
                    ItemState { state: WorkState::Warned, said }
                } else {
                    ItemState { state: WorkState::Ready, said: Phrase::new(key!("cam-state-ready")) }
                };
                RowSeen { state, seconds }
            }
        }
    }

    /// WHAT THE MOVES OF `entry` STRIKE on the machine `flying`: the words of its clashes, `None` for none;
    /// waiting while its path, a part or the body of a clamp is being computed, so nothing is taken as clean unchecked.
    pub(crate) fn clashed(&self, entry: OperationEntry<'a>, flying: &Flying) -> Seen<Option<Phrase>> {
        let Ok(at) = self.paths.at(entry) else { return Seen::Ready(None) };
        match at.seen(self.facts) {
            Seen::Ready(found) => self.clashes_of(&at, &found, flying),
            Seen::Waiting => Seen::Waiting,
            Seen::Refused(_) => Seen::Ready(None),
        }
    }

    /// What the moves of the path `found` of `at` strike on the machine `flying`, in words; the one reading of a clash
    /// the row and the writing of a program share.
    fn clashes_of(&self, at: &PathAt<'_>, found: &Arc<PathFound>, flying: &Flying) -> Seen<Option<Phrase>> {
        let read = ClashRead {
            of: BodiesOf { held: self.section, sides: self.sides },
            finest: &self.finest,
            facts: self.facts,
            flying,
            hand: None,
        };
        match clashes_seen(at, found, read) {
            Seen::Ready(clashes) => Seen::Ready(clashes_said(&clashes)),
            Seen::Waiting => Seen::Waiting,
            Seen::Refused(_) => Seen::Ready(None),
        }
    }

    /// WHY THE PATH OF `entry` IS REFUSED, `why` as the path says it: what of its picks is gone from the part brought
    /// in again where that is the cause - a chain left on an old copy is refused by its path for being there, and the
    /// person mends it by picking again what is gone.
    pub(crate) fn refused_said(&self, entry: OperationEntry<'_>, why: Phrase) -> Phrase {
        self.lost_read().refused_said(entry, why)
    }

    /// What the first operation worked in `setup` that cuts an old copy says, named by it.
    pub(crate) fn old_copy_in(&self, setup: SetupId) -> Option<Notice> {
        worked_named(self.section, setup).find_map(|named| Some(said_in_setup(named.name, self.old_copy(named.entry)?)))
    }

    /// What tells that `entry` cuts an old copy: its curves or a part it cuts changed in the CAD since it was brought
    /// in.
    pub(crate) fn old_copy(&self, entry: OperationEntry<'_>) -> Option<Notice> {
        let mut parts = entry.op.parts().into_iter().filter_map(crate::plan::part_row);
        self.sketch_moved(entry)
            .or_else(|| self.picks_lost(entry))
            .or_else(|| parts.find_map(|about| self.standing(&about)))
    }

    /// What of `entry` is gone from the copy its part holds now ([`LostRead::picks_lost`]).
    fn picks_lost(&self, entry: OperationEntry<'_>) -> Option<Notice> {
        self.lost_read().picks_lost(entry)
    }

    /// What reads the picks of an operation lost, from what the rows read.
    fn lost_read(&self) -> LostRead<'a> {
        LostRead { section: self.section, sides: self.sides, facts: self.facts }
    }

    /// What tells that the sketch `entry` runs along changed in the CAD since its curves were taken, or is gone.
    pub(crate) fn sketch_moved(&self, entry: OperationEntry<'_>) -> Option<Notice> {
        let row = OperationId::row(RowSort::Operation(OperationSort::of(&entry.op.kind)));
        self.standing(&RowCode::numbered(row, entry.id.raw())?)
    }
}

/// What the rows of the operations of `section` cut in a piece let go before them say of it, and of those whose tool is
/// touched off on a face still covered or cut away. A row says one thing: a piece nothing holds goes before the face,
/// which the tool of the operation says too. The names of those that let it go are read in one walk of the plan.
fn loose_words(section: &CamSection, own: &OwnSection, view: &BenchView<'_>) -> BTreeMap<OperationId, Phrase> {
    let doubted = own.doubted_in(view.doc);
    let mut said: BTreeMap<OperationId, Phrase> =
        doubted.iter().map(|one| (one.operation, crate::op_zero::doubt_words(one.doubt))).collect();
    let loose = own.cut_loose_in(view.doc);
    if loose.is_empty() {
        return said;
    }
    let names = operation_names(section);
    for one in loose.iter() {
        if let Some(cut) = names.get(&one.by) {
            said.insert(one.operation, crate::let_go::words(cut.clone()));
        }
    }
    said
}

/// What the row of an operation says, with the name it goes by.
pub(crate) struct SeenNamed {
    /// Its name.
    pub(crate) name: Phrase,
    /// What its row says.
    pub(crate) seen: RowSeen,
}

/// How much a state says over another, the worst the most: what a setup says of its operations. One left out says
/// nothing over any other.
fn rank(state: WorkState) -> u8 {
    match state {
        WorkState::Suppressed => 0,
        WorkState::Ready => 1,
        WorkState::Computing => 2,
        WorkState::Warned => 3,
        WorkState::Outdated => 4,
        WorkState::Refused => 5,
    }
}

/// WHAT A SETUP SAYS of its operations `rows`: the first of the worst of them, named by it where something is wrong;
/// `None` for a setup of none.
pub(crate) fn worst_of(rows: &[SeenNamed]) -> Option<ItemState> {
    let most = rows.iter().map(|row| rank(row.seen.state.state)).max()?;
    let worst = rows.iter().find(|row| rank(row.seen.state.state) == most)?;
    let ItemState { state, said } = worst.seen.state.clone();
    let said = match state {
        WorkState::Refused | WorkState::Outdated | WorkState::Warned => {
            SaidOf { operation: worst.name.clone(), why: said }.phrase()
        }
        WorkState::Ready | WorkState::Computing => said,
        WorkState::Suppressed => Phrase::new(key!("cam-nothing-worked")),
    };
    Some(ItemState { state, said })
}

/// How long the operations of a setup are cut together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SetupTime {
    /// Every one worked is in it.
    Whole(f64),
    /// One is not there yet, or refused: the setup takes longer.
    From(f64),
}

/// THE TIME OF A SETUP of the operations `rows`: those worked, together; `None` while none of them is timed.
pub(crate) fn time_of(rows: &[SeenNamed]) -> Option<SetupTime> {
    let worked = || rows.iter().filter(|row| row.seen.state.state != WorkState::Suppressed);
    let timed: Vec<f64> = worked().filter_map(|row| row.seen.seconds).collect();
    let all: f64 = timed.iter().sum();
    match timed.len() {
        0 => None,
        count if count == worked().count() => Some(SetupTime::Whole(all)),
        _ => Some(SetupTime::From(all)),
    }
}

/// What tells the time of an operation apart from another value derived of it.
const TIME_TAG: &str = "machining-time";
/// The words of a time that ended with nothing.
const TIME_UNFINISHED: Key = key!("cam-path-unfinished");

/// THE TIME OF THE PATH `found` of the operation `at`, seconds, its rapids at `rates`: worked out once, as every move
/// of a long path is walked for it, and apart from the path, which another machine does not change.
fn time_seen(at: &PathAt<'_>, found: &Arc<PathFound>, rates: AxisFeeds, facts: &dyn DerivedFacts) -> Seen<f64> {
    let mut hash = Fnv128::new();
    hash.bytes(TIME_TAG.as_bytes());
    hash.bytes(&at.key().to_le_bytes());
    for rate in [rates.xy, rates.z] {
        hash.bytes(&rate.mm_per_min().to_le_bytes());
    }
    let make = || -> Arc<dyn Derive> { Arc::new(TimeTold { found: Arc::clone(found), rates }) };
    seen(facts, &DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Document }, TIME_UNFINISHED)
}

/// The time of a path, told off the window's thread.
struct TimeTold {
    found: Arc<PathFound>,
    rates: AxisFeeds,
}

impl Derive for TimeTold {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        Ok(Arc::new(self.found.path.clocked(self.rates).total()))
    }
}

/// WHAT READS WHETHER THE PICKS OF AN OPERATION ARE GONE from the part brought in again: the section, its side files
/// with the copies of the parts, and what the view derived of them.
#[derive(Clone, Copy)]
pub(crate) struct LostRead<'a> {
    /// The section.
    pub(crate) section: &'a CamSection,
    /// The section as the document keeps it, with the copies of the parts.
    pub(crate) sides: Option<&'a qymcad_doc::Section>,
    /// What the view derived.
    pub(crate) facts: &'a dyn DerivedFacts,
}

impl LostRead<'_> {
    /// What of `entry` is gone from the copy its part holds now, when it lies on an earlier one
    /// ([`crate::carry::lost_of`]); `None` while that copy is not drawn - the path says it waits.
    pub(crate) fn picks_lost(self, entry: OperationEntry<'_>) -> Option<Notice> {
        if !self.section.lies_on_old_copy(entry.op) {
            return None;
        }
        let sides = self.sides?;
        let lost = entry.op.parts().into_iter().filter_map(|id| {
            let part = self.section.part(id)?;
            let side = crate::laid::copy_side(sides, qymcad_cam::PartEntry { id, part })?;
            match self.facts.drawn_shape(side, qymcad_kernel_port::Fineness::View) {
                qymcad_ops::ShapeDrawn::Drawn(drawn) => {
                    let copy = crate::chain::FreshCopy { part: id, drawn: &drawn };
                    crate::carry::lost_of(entry, copy, self.facts)
                }
                qymcad_ops::ShapeDrawn::Waiting
                | qymcad_ops::ShapeDrawn::Refused(_)
                | qymcad_ops::ShapeDrawn::Unfinished => None,
            }
        });
        let lost = lost.reduce(crate::carry::CarryLost::and)?;
        Some(Notice { tone: lost.tone(), phrase: lost.phrase() })
    }

    /// WHY THE PATH OF `entry` IS REFUSED, `why` as the path says it: what of its picks is gone from the part brought
    /// in again where that is the cause - a chain left on an old copy is refused by its path for being there, and the
    /// person mends it by picking again what is gone. The one door the rows, the programs and the sheet say it by.
    pub(crate) fn refused_said(self, entry: OperationEntry<'_>, why: Phrase) -> Phrase {
        self.picks_lost(entry).map_or(why, |lost| lost.phrase)
    }
}
