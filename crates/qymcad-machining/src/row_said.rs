//! What the row of an operation or of a setup in the plan says of its record: its path refused, or a part it cuts
//! changed in the CAD since it was brought in. The one job owned here: that word, read off the path the view shows
//! ([`crate::path_view::path_seen`]) and off the marks the last rebuild left standing - for the mark of the row, for
//! the menu of its button alike.

use qymcad_cam::{CamSection, OperationEntry, OperationId, SetupId};
use qymcad_ops::DerivedFacts;
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};
use qymcad_tool::{BenchView, ItemChoice, RowCode, Watched, WorkbenchId};

use crate::derived::Seen;
use crate::named::{OperationSort, RowSort, SectionRecord, operations_named};
use crate::path_view::path_seen;

/// The entry of the menu of a row that writes by the copy as it was brought in.
const AS_COPIED: &str = "as-copied";

/// Whether the entry `choice` of the menu of a row writes by the copy as it was brought in.
pub(crate) fn writes_as_copied(choice: &RowCode) -> bool {
    choice.as_str() == AS_COPIED
}

/// What a row says of its record.
#[derive(Clone, Debug)]
pub(crate) struct RowSaid {
    /// The words of its mark.
    pub(crate) notice: Notice,
    /// The menu of its button: over an old copy the one entry that writes by it, so a press alone never does.
    pub(crate) menu: Vec<ItemChoice>,
}

/// What is found of a record, each by itself.
struct Found {
    /// Why its path is refused.
    refused: Option<Notice>,
    /// What tells that it cuts an old copy.
    old: Option<Notice>,
}

impl Found {
    /// The words of it and the menu: the refusal said first.
    fn said(self) -> Option<RowSaid> {
        let menu = self.old.as_ref().and_then(|notice| {
            let hint = Some(notice.phrase.clone());
            let code = RowCode::new(AS_COPIED).ok()?;
            Some(ItemChoice { code, words: Phrase::new(key!("cam-write-as-copied")), hint })
        });
        Some(RowSaid { notice: self.refused.or(self.old)?, menu: menu.into_iter().collect() })
    }
}

/// `notice` of an operation as its setup says it: named by the operation.
pub(crate) fn said_in_setup(name: Phrase, notice: Notice) -> Notice {
    Notice {
        tone: notice.tone,
        phrase: Phrase::new(key!("cam-operation-said"))
            .with("operation", Arg::Phrase(Box::new(name)))
            .with("why", Arg::Phrase(Box::new(notice.phrase))),
    }
}

/// What the words of a row are read off.
#[derive(Clone)]
pub(crate) struct RowsRead<'a> {
    section: &'a CamSection,
    facts: &'a dyn DerivedFacts,
    standing: Vec<&'a Watched>,
}

impl<'a> RowsRead<'a> {
    /// The rows of `section` of the workbench `bench`, as `view` stands.
    pub(crate) fn of(view: &BenchView<'a>, bench: &WorkbenchId, section: &'a CamSection) -> RowsRead<'a> {
        let standing = view.standing.iter().filter(|owned| owned.bench == *bench).map(|owned| &owned.item).collect();
        RowsRead { section, facts: view.facts, standing }
    }

    /// The words the last rebuild left standing on the row `about`.
    pub(crate) fn standing(&self, about: &RowCode) -> Option<Notice> {
        self.standing.iter().find(|watched| watched.about == *about).and_then(|watched| watched.notice.clone())
    }

    /// WHAT THE ROW OF `entry` SAYS: its path refused, else its curves or a part it cuts changed in the CAD.
    pub(crate) fn operation(&self, entry: OperationEntry<'_>) -> Option<RowSaid> {
        Found { refused: self.refused(entry), old: self.old_copy(entry) }.said()
    }

    /// WHAT THE ROW OF THE SETUP `setup` SAYS: what the first of its operations refused says, else the first that cuts
    /// an old copy, named by its operation.
    pub(crate) fn setup(&self, setup: SetupId) -> Option<RowSaid> {
        let refused = self.first_in(setup, &|entry| self.refused(entry));
        Found { refused, old: self.old_copy_in(setup) }.said()
    }

    /// What the first operation of `setup` that cuts an old copy says, named by it.
    pub(crate) fn old_copy_in(&self, setup: SetupId) -> Option<Notice> {
        self.first_in(setup, &|entry| self.old_copy(entry))
    }

    /// The first words `said` gives of the operations of `setup`, named by the operation.
    fn first_in(&self, setup: SetupId, said: &dyn Fn(OperationEntry<'a>) -> Option<Notice>) -> Option<Notice> {
        operations_named(self.section, setup).find_map(|named| Some(said_in_setup(named.name, said(named.entry)?)))
    }

    /// Why the path of `entry` is refused, if it is.
    fn refused(&self, entry: OperationEntry<'_>) -> Option<Notice> {
        match path_seen(entry.op, self.section, self.facts) {
            Seen::Refused(phrase) => Some(Notice { tone: Tone::Refusal, phrase }),
            Seen::Ready(_) | Seen::Waiting => None,
        }
    }

    /// What tells that `entry` cuts an old copy: its curves or a part it cuts changed in the CAD since it was brought
    /// in.
    fn old_copy(&self, entry: OperationEntry<'_>) -> Option<Notice> {
        let row = OperationId::row(RowSort::Operation(OperationSort::of(&entry.op.kind)));
        let own = RowCode::numbered(row, entry.id.raw());
        let parts = entry.op.parts().into_iter().filter_map(crate::plan::part_row);
        own.into_iter().chain(parts).find_map(|about| self.standing(&about))
    }
}
