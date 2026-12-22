//! THE OPERATIONS ON THE RECORDS OF THE PLAN AS THEY STAND, whatever is in them: a setup or an operation renamed, rows
//! worked or left out, copied, carried within a setup or into another, taken out, and a setup copied with its rows.
//! The one job owned here: the check and the write of each. What a row is made of is checked by the one check of a
//! record ([`CamSection::row_refused`]), so a row carried holds the law an operation added does.

use qymcad_doc::{Name, apart::apart_by};

use crate::manual::one_line;
use crate::records::RecordStep;
use crate::{
    CamRefusal, CamSection, Fixture, KitBytes, KitHome, Made, OperationId, PlanRow, RowUse, Setup, SetupId, SetupKit,
};

/// Where a row of the plan is carried to: before the one it is let go on, or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPlace {
    /// Before it.
    Before,
    /// After it.
    After,
}

/// Where a record stands in its order and where the one it is let go on does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stood {
    /// The record carried.
    pub(crate) from: usize,
    /// The one it is let go on.
    pub(crate) onto: usize,
}

impl RowPlace {
    /// THE PLACE A RECORD CARRIED TAKES once it is taken out of its order: before or after the one it is let go on,
    /// which stands one nearer the start when it stood after the one carried.
    pub(crate) fn beside(self, stood: Stood) -> usize {
        let onto = if stood.onto > stood.from { stood.onto - 1 } else { stood.onto };
        match self {
            RowPlace::Before => onto,
            RowPlace::After => onto + 1,
        }
    }
}

/// CARRY A RECORD OF THE PLAN before or after another of its kind: a row - an operation or a manual step - in the
/// order the work is done in, one let go on a row of another setup going into that setup; or a setup in the order the
/// setups are worked in, its rows with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveAsk<Id> {
    /// The record carried.
    pub id: Id,
    /// The one it is let go on.
    pub onto: Id,
    /// Before it or after it.
    pub place: RowPlace,
}

/// A record of the section that takes a name of the person's: a manual step is named by its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renamed {
    /// A setup.
    Setup(SetupId),
    /// An operation.
    Operation(OperationId),
}

/// Name the record `of` the text `name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameAsk {
    /// What.
    pub of: Renamed,
    /// The text: kept on one line, the spaces at its ends left out.
    pub name: String,
}

/// Work the rows `rows` of the plan or leave them out, as one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowsUseAsk {
    /// The rows; one at least.
    pub rows: Vec<OperationId>,
    /// Worked or left out.
    pub used: RowUse,
}

/// Put the rows `rows` of the plan into the setup `setup` after its last, as one step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowsCarryAsk {
    /// The rows; one at least. One that stands in the setup already stays where it stands.
    pub rows: Vec<OperationId>,
    /// The setup.
    pub setup: SetupId,
}

/// Copy the setup `id` with every row of the plan in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupCopyAsk {
    /// Which.
    pub id: SetupId,
    /// The bytes of the machine and of the controller the setup keeps of its own, for the copy to keep its own; none
    /// for a setup written for the kit of the project.
    pub kit: Option<KitBytes>,
}

/// The first row of `rows` the section does not hold, as a refusal; that none is named, when none is.
fn rows_gone(section: &CamSection, rows: &[OperationId]) -> Option<CamRefusal> {
    if rows.is_empty() {
        return Some(CamRefusal::NoRowsNamed);
    }
    rows.iter().find(|id| section.row(**id).is_none()).map(|id| CamRefusal::NoSuchOperation { operation: *id })
}

/// Why the row of `ask` may not be carried: either gone, carried where it stands in the plan, or let go on a row of a
/// setup it may not be worked in.
pub(crate) fn move_refused(section: &CamSection, ask: MoveAsk<OperationId>) -> Option<CamRefusal> {
    let Some(held) = section.row(ask.id) else { return Some(CamRefusal::NoSuchOperation { operation: ask.id }) };
    let Some(onto) = section.row(ask.onto) else {
        return Some(CamRefusal::NoSuchOperation { operation: ask.onto });
    };
    if section.carried_to(ask).is_none() {
        return Some(CamRefusal::OperationUnchanged { operation: ask.id });
    }
    (held.setup() != onto.setup()).then(|| section.row_refused(held, onto.setup())).flatten()
}

/// Why the setup of `ask` may not be carried: either gone, carried where it stands, or a setup whose stock is what
/// another leaves would come before that other ([`rest_refused`]).
pub(crate) fn setup_move_refused(section: &CamSection, ask: MoveAsk<SetupId>) -> Option<CamRefusal> {
    if let Some(gone) = [ask.id, ask.onto].into_iter().find(|id| section.setup(*id).is_none()) {
        return Some(CamRefusal::NoSuchSetup { setup: gone });
    }
    let Some(order) = section.setups_carried(ask) else { return Some(CamRefusal::SetupUnchanged { setup: ask.id }) };
    // the carry moves the one carried alone past the others: only a rest it is an end of can be turned about
    let touched = |entry: &crate::SetupEntry<'_>| {
        entry.id == ask.id || matches!(entry.setup.stock, crate::Stock::Rest(rest) if rest.after == ask.id)
    };
    section
        .setups()
        .filter(touched)
        .find_map(|entry| rest_refused(&order, StockOf { setup: entry.id, stock: entry.setup.stock }))
}

/// The stock of a setup.
#[derive(Clone, Copy)]
pub(crate) struct StockOf {
    pub(crate) setup: SetupId,
    pub(crate) stock: crate::Stock,
}

/// THE LAW OF A REST, for a setup carried and for one changed: the setup whose rest a stock is stands before the setup
/// of that stock in the order `order` they are worked in - so no chain of rests loops.
pub(crate) fn rest_refused(order: &[SetupId], of: StockOf) -> Option<CamRefusal> {
    let place = |id: SetupId| order.iter().position(|held| *held == id);
    match of.stock {
        crate::Stock::Rest(rest) => {
            (place(rest.after) >= place(of.setup)).then_some(CamRefusal::RestNotBefore { setup: rest.after })
        }
        crate::Stock::AroundParts(_) | crate::Stock::Box(_) | crate::Stock::Bar(_) | crate::Stock::Body(_) => None,
    }
}

/// THE LAW OF A NAME of a setup or an operation: why `name` is none - blank, or not kept as [`one_line`] leaves it.
pub(crate) fn name_refused(name: Option<&Name>) -> Option<CamRefusal> {
    let Some(Name::Given(text)) = name else { return None };
    (text.is_empty() || one_line(text) != *text).then_some(CamRefusal::NameBlank)
}

/// Why the record of `ask` may not be named so: gone, a blank name, or the name it has.
pub(crate) fn rename_refused(section: &CamSection, ask: &RenameAsk) -> Option<CamRefusal> {
    let asked = Name::Given(one_line(&ask.name));
    let named = |name: &Option<Name>| name.as_ref() == Some(&asked);
    let unchanged = match ask.of {
        Renamed::Setup(id) => match section.setup(id) {
            None => return Some(CamRefusal::NoSuchSetup { setup: id }),
            Some(held) => named(&held.name).then_some(CamRefusal::SetupUnchanged { setup: id }),
        },
        Renamed::Operation(id) => match section.operation(id) {
            None => return Some(CamRefusal::NoSuchOperation { operation: id }),
            Some(held) => named(&held.name).then_some(CamRefusal::OperationUnchanged { operation: id }),
        },
    };
    name_refused(Some(&asked)).or(unchanged)
}

/// Why the rows of `ask` may not be worked or left out so: none named, one gone, every one so already.
pub(crate) fn use_refused(section: &CamSection, ask: &RowsUseAsk) -> Option<CamRefusal> {
    rows_gone(section, &ask.rows).or_else(|| {
        let first = ask.rows.first().copied()?;
        let changes = section.rows().any(|entry| ask.rows.contains(&entry.id) && entry.used != ask.used);
        (!changes).then_some(CamRefusal::OperationUnchanged { operation: first })
    })
}

/// Why the rows of `ask` may not go into its setup: none named, one gone, the setup gone, every one in it already, or
/// one that may not be worked there - the setup does not hold its part.
pub(crate) fn carry_refused(section: &CamSection, ask: &RowsCarryAsk) -> Option<CamRefusal> {
    if let Some(refusal) = rows_gone(section, &ask.rows) {
        return Some(refusal);
    }
    if section.setup(ask.setup).is_none() {
        return Some(CamRefusal::NoSuchSetup { setup: ask.setup });
    }
    let mut strangers = ask.rows.iter().filter_map(|id| section.row(*id)).filter(|row| row.setup() != ask.setup);
    let Some(first) = strangers.next() else {
        return ask.rows.first().map(|id| CamRefusal::OperationUnchanged { operation: *id });
    };
    std::iter::once(first).chain(strangers).find_map(|row| section.row_refused(row, ask.setup))
}

/// Why the rows `rows` may not be taken out: none named, or one gone.
pub(crate) fn removal_refused(section: &CamSection, rows: &[OperationId]) -> Option<CamRefusal> {
    rows_gone(section, rows)
}

/// Why the setup of `ask` may not be copied: gone, or the bytes given are not those of a machine of its own.
pub(crate) fn setup_copy_refused(section: &CamSection, ask: &SetupCopyAsk) -> Option<CamRefusal> {
    let Some(held) = section.setup(ask.id) else { return Some(CamRefusal::NoSuchSetup { setup: ask.id }) };
    match (&held.kit, &ask.kit) {
        (Some(SetupKit::Unbound { .. }) | None, None) => None,
        (Some(SetupKit::Copied(copy)), Some(bytes)) if bytes.copy(copy.rev) == *copy => bytes.refused(),
        (Some(_) | None, _) => Some(CamRefusal::KitNotHeld),
    }
}

/// `name` as a copy of its record is named: one the person gave numbered apart from those of `taken`
/// ([`apart_by`]: "Slot", "Slot 2", "Slot 3"); none where none was given.
fn copied_name(name: Option<&Name>, taken: &[Name]) -> Option<Name> {
    let Some(Name::Given(text)) = name else { return name.cloned() };
    let held = |asked: &str| taken.iter().any(|name| matches!(name, Name::Given(held) if held == asked));
    Some(Name::Given(apart_by(text, &held, &|number| format!("{text} {number}"))))
}

/// The names the person gave the operations of `section`.
fn names_of_operations(section: &CamSection) -> Vec<Name> {
    section.operations().filter_map(|entry| entry.op.name.clone()).collect()
}

/// The row `row` as its copy in the setup `setup` is: named by [`copied_name`].
fn copied_row(section: &CamSection, row: &PlanRow, setup: SetupId) -> PlanRow {
    let mut copy = row.clone();
    copy.put_into(setup);
    if let PlanRow::Operation(op) = &mut copy {
        op.name = copied_name(op.name.as_ref(), &names_of_operations(section));
    }
    copy
}

/// The record of `ask` named.
pub(crate) fn rename(section: &mut CamSection, ask: &RenameAsk) -> Result<RecordStep, CamRefusal> {
    let name = Some(Name::Given(one_line(&ask.name)));
    match ask.of {
        Renamed::Setup(id) => {
            let held = section.setup(id).ok_or(CamRefusal::NoSuchSetup { setup: id })?;
            let named = Setup { name, ..held.clone() };
            section.put_setup(id, named);
            Ok(RecordStep::of(Made::Setup(id)))
        }
        Renamed::Operation(id) => {
            let held = section.operation(id).ok_or(CamRefusal::NoSuchOperation { operation: id })?;
            let named = crate::CamOperation { name, ..held.clone() };
            section.put_row(id, PlanRow::Operation(Box::new(named)));
            Ok(RecordStep::of(Made::Operation(id)))
        }
    }
}

/// The row `id` copied right after itself, worked or left out as it is.
pub(crate) fn duplicate_row(section: &mut CamSection, id: OperationId) -> Result<RecordStep, CamRefusal> {
    let gone = CamRefusal::NoSuchOperation { operation: id };
    let held = section.entry(id).ok_or(gone)?;
    let used = held.used;
    let copy = copied_row(section, held.row, held.row.setup());
    let made = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
    section.put_row(made, copy);
    section.use_rows(&[made], used);
    section.move_row(MoveAsk { id: made, onto: id, place: RowPlace::After });
    Ok(RecordStep::of(Made::Operation(made)))
}

/// The rows of `ask` put into its setup after its last, in the order of the plan.
pub(crate) fn carry(section: &mut CamSection, ask: &RowsCarryAsk) -> RecordStep {
    let strangers: Vec<OperationId> = section
        .rows()
        .filter(|entry| ask.rows.contains(&entry.id) && entry.row.setup() != ask.setup)
        .map(|entry| entry.id)
        .collect();
    for id in &strangers {
        section.carry_last(*id, ask.setup);
    }
    // a program writes its own setup: a row carried away leaves the programs that chose it
    section.unchoose(&strangers);
    RecordStep::of(Made::Operations(strangers))
}

/// The rows `rows` taken out; one named twice is taken out once.
pub(crate) fn remove(section: &mut CamSection, rows: &[OperationId]) -> RecordStep {
    for id in rows {
        section.take_row(*id);
    }
    section.unchoose(rows);
    RecordStep::of(Made::Nothing)
}

/// The setup of `ask` copied with its rows after the last of the plan, a machine of its own kept in side files of its
/// own; the copy is the setup worked in, as one just made is.
pub(crate) fn duplicate_setup(section: &mut CamSection, ask: &SetupCopyAsk) -> Result<RecordStep, CamRefusal> {
    let held = section.setup(ask.id).cloned().ok_or(CamRefusal::NoSuchSetup { setup: ask.id })?;
    let made = section.fresh_setup().ok_or(CamRefusal::NoMoreIds)?;
    // a machine of its own goes into side files of the copy's own, the first copy it takes
    let put = ask.kit.as_ref().map_or_else(|| Ok(Vec::new()), |bytes| bytes.puts(KitHome::Setup(made), 1))?;
    let kit = ask.kit.as_ref().map(|bytes| SetupKit::Copied(bytes.copy(1))).or_else(|| held.kit.clone());
    let taken: Vec<Name> = section.setups().filter_map(|entry| entry.setup.name.clone()).collect();
    let name = copied_name(held.name.as_ref(), &taken);
    section.activate_last();
    section.put_setup(made, Setup { name, kit, ..held });
    let rows: Vec<OperationId> =
        section.rows().filter(|entry| entry.row.setup() == ask.id).map(|entry| entry.id).collect();
    for id in rows {
        let Some(entry) = section.entry(id) else { continue };
        let used = entry.used;
        let copy = copied_row(section, entry.row, made);
        let row = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
        section.put_row(row, copy);
        section.use_rows(&[row], used);
    }
    // its clamps stand in the copy where they stand in it
    let fixtures: Vec<Fixture> = section.fixtures_of(ask.id).map(|entry| *entry.fixture).collect();
    for fixture in fixtures {
        let id = section.fresh_fixture().ok_or(CamRefusal::NoMoreIds)?;
        section.put_fixture(id, Fixture { setup: made, ..fixture });
    }
    Ok(RecordStep { put, ..RecordStep::of(Made::Setup(made)) })
}
