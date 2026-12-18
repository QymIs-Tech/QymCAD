//! The CAM section as the program holds it: the parts brought in, each a copy of a shape of the CAD with where it came
//! from and its fingerprint at the moment it came, the setups that machine them and the operations of the setups, in
//! the order they are cut. The one job owned here: the shape of the section's data and its invariants - one copy per
//! source, ids never reused, one side file per copy named by [`copy_name`], every setup of parts it holds, every
//! operation of a setup it holds.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{Name, SideName};
use qymcad_math::{Angle, Length, Placement, Point2, Point3, Span3, Vec3, tol};
use qymcad_toolpath::ToolNumber;
use serde::{Deserialize, Serialize};

use crate::id::IdCounter;
use crate::id::ToolKind;
use crate::manual::HeldRow;
use crate::{
    CamOperation, CamTool, CamToolId, CurvesTaken, Fingerprint, Fixture, FixtureEntry, FixtureId, FixtureRecord,
    HeightFrom, NcProgram, OperationEntry, OperationId, OperationKind, OperationRecord, PartCopyId, PartRecord,
    PartSource, PlanRow, ProgramEntry, ProgramId, ProgramOps, ProgramRecord, ProgramsFolder, RowEntry, RowUse, Setup,
    SetupEntry, SetupId, SetupKit, SetupRecord, SetupSide, SourceOf, StepsAround, TableTool,
};

/// Which side of an operation the rows read so far stand on.
#[derive(Clone, Copy)]
enum Passed {
    /// Before it.
    Before,
    /// After it.
    After,
}

/// A part brought into the CAM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportedPart {
    /// Where it came from.
    pub source: PartSource,
    /// The name of its component when it came, shown when the source is gone.
    pub name: Name,
    /// The fingerprint of the source when it was copied.
    pub print: Fingerprint,
    /// How many times it was brought in: 1 after the import, one more by every bringing in again. The side file of its
    /// copy is named by it ([`copy_name`]).
    pub imports: u32,
    /// Where its copy is laid in the world: where its part stood in the CAD when it was last brought in, moved by
    /// [`ImportedPart::laid_by`]. It stays there when the part moves in the CAD.
    pub placed: Placement,
    /// How far its copy reaches where it is laid: the box a setup's stock is grown from.
    pub extent: PartExtent,
    /// The convex outline of its copy seen from above, where it is laid: the stock of a setup turned on the table is
    /// grown from it. Empty for a part kept before it was taken: the corners of its box stand for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Point2>,
    /// How far its copy is laid from where its part stood in the CAD, so it lies on the table beside the parts brought
    /// in before it; nothing for one laid where it stood.
    #[serde(default = "nowhere", skip_serializing_if = "is_nowhere")]
    pub laid_by: Vec3,
}

/// The shift of a part laid where it stood in the CAD, which a file does not say.
fn nowhere() -> Vec3 {
    Vec3::ZERO
}

/// Whether `shift` is the one a file does not say.
fn is_nowhere(shift: &Vec3) -> bool {
    *shift == Vec3::ZERO
}

impl ImportedPart {
    /// THE POINTS OF THE WORLD ITS REACH IS MEASURED BY for parts turned by `turn` on the table: the corners of its box
    /// while they are not turned; its outline at its bottom and its top for parts turned, so a round part stays as
    /// wide as it is. `None` for a part never measured.
    pub(crate) fn reach(&self, turn: Angle) -> Option<Vec<Point3>> {
        let PartExtent::Measured(span) = self.extent else { return None };
        if turn == Angle::ZERO || self.outline.is_empty() {
            return Some(span.corners().to_vec());
        }
        let at = |z: f64| self.outline.iter().map(move |at| Point3 { x: at.x, y: at.y, z });
        Some(at(span.min.z).chain(at(span.max.z)).collect())
    }

    /// Whether its outline and the shift it is laid by are of numbers: what a file read must hold.
    fn laid_whole(&self) -> bool {
        self.outline.iter().all(|at| at.is_finite()) && self.laid_by.is_finite()
    }
}

/// How far a part reaches in the world where its copy is laid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartExtent {
    /// The box of its copy laid at [`ImportedPart::placed`], taken when it was brought in.
    Measured(Span3),
    /// Kept by a file that measured no part: brought in again, it is measured.
    Unmeasured,
}

impl PartExtent {
    /// Whether it holds what a measure gives: a span of finite numbers, its corners in order. What a file read must
    /// hold.
    fn whole(self) -> bool {
        match self {
            PartExtent::Measured(span) => span.is_whole(),
            PartExtent::Unmeasured => true,
        }
    }
}

/// The name of the side file that holds the shape of the `imports`-th copy of `part`: a copy brought in again writes a
/// file of a new name, so the step before it, undone, finds its own copy where it left it. Digits, dashes and a dot:
/// a name by the rules of a side file for every id and count.
#[must_use]
pub fn copy_name(part: PartCopyId, imports: u32) -> Option<SideName> {
    SideName::new(&format!("part-{}-{imports}.brep", part.raw()))
}

/// One part of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct PartEntry<'a> {
    /// The id.
    pub id: PartCopyId,
    /// The part.
    pub part: &'a ImportedPart,
}

/// Where new work on parts goes ([`CamSection::setup_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupFor {
    /// Into this setup.
    One(SetupId),
    /// One of the parts is in no setup.
    NoSetup,
    /// No one setup machines them all.
    NotTogether,
    /// The active setup does not machine them, and several others do.
    Several,
}

/// The CAM section. The fields are private: one copy per source, ids never reused, setups of parts it holds and
/// operations of setups it holds are held by [`crate::apply`], the one door that changes a section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CamSection {
    parts: BTreeMap<PartCopyId, ImportedPart>,
    next: IdCounter<PartRecord>,
    setups: BTreeMap<SetupId, Setup>,
    next_setup: IdCounter<SetupRecord>,
    /// The setup the person made active; none while the last made is ([`CamSection::active_setup`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<SetupId>,
    /// The machine and the controller of the project; none until one is chosen ([`CamSection::project_kit`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kit: Option<SetupKit>,
    /// How many times a copy of a machine was taken for the project: the side files of each are named by it, so a copy
    /// taken again never puts a file of the name of one before it.
    #[serde(default, skip_serializing_if = "is_none_taken")]
    kits_taken: u32,
    operations: Vec<HeldRow>,
    next_operation: IdCounter<OperationRecord>,
    tools: BTreeMap<CamToolId, CamTool>,
    next_tool: IdCounter<ToolKind>,
    /// The clamps of the setups; a section of none writes no field, as a file before clamps.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fixtures: BTreeMap<FixtureId, Fixture>,
    #[serde(default, skip_serializing_if = "IdCounter::untouched")]
    next_fixture: IdCounter<FixtureRecord>,
    /// The programs made; a section of none writes no field, as a file before programs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    programs: BTreeMap<ProgramId, NcProgram>,
    #[serde(default, skip_serializing_if = "IdCounter::untouched")]
    next_program: IdCounter<ProgramRecord>,
    /// The folder the programs are written into, beside the project file; none while none was chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<ProgramsFolder>,
}

/// Whether `taken` is the count a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde calls it with the field by reference")]
fn is_none_taken(taken: &u32) -> bool {
    *taken == 0
}

/// The parts of a section with the next id, as a file of an older version kept them: the section they make holds no
/// setup and no operation.
pub(crate) struct PartsRaw {
    /// The parts, by id.
    pub(crate) parts: BTreeMap<PartCopyId, ImportedPart>,
    /// The counter of the ids of the parts.
    pub(crate) next: IdCounter<PartRecord>,
}

/// The parts and the setups of a section with their counters and the counter of the operations, as a file of an older
/// version kept them: the section they make holds no operation and no tool yet.
pub(crate) struct SectionRaw {
    /// The parts, by id.
    pub(crate) parts: BTreeMap<PartCopyId, ImportedPart>,
    /// The counter of the ids of the parts.
    pub(crate) next: IdCounter<PartRecord>,
    /// The setups, by id.
    pub(crate) setups: BTreeMap<SetupId, Setup>,
    /// The counter of the ids of the setups.
    pub(crate) next_setup: IdCounter<SetupRecord>,
    /// The counter of the ids of the operations.
    pub(crate) next_operation: IdCounter<OperationRecord>,
}

impl CamSection {
    /// A section of the parts and setups of an older file, its operations and tools put in by its step: checked by
    /// [`CamSection::whole`] where it is read.
    pub(crate) fn of_raw(raw: SectionRaw) -> CamSection {
        let SectionRaw { parts, next, setups, next_setup, next_operation } = raw;
        CamSection { parts, next, setups, next_setup, next_operation, ..CamSection::default() }
    }

    /// A section of the parts of an older file, with no setup and no operation: checked by [`CamSection::whole`] where
    /// it is read.
    pub(crate) fn of_parts(raw: PartsRaw) -> CamSection {
        CamSection { parts: raw.parts, next: raw.next, ..CamSection::default() }
    }

    /// The parts brought in, by id.
    pub fn parts(&self) -> impl Iterator<Item = PartEntry<'_>> {
        self.parts.iter().map(|(id, part)| PartEntry { id: *id, part })
    }

    /// One part.
    #[must_use]
    pub fn part(&self, id: PartCopyId) -> Option<&ImportedPart> {
        self.parts.get(&id)
    }

    /// The part copied from the source `of`, if one is.
    #[must_use]
    pub fn part_of(&self, of: SourceOf) -> Option<PartCopyId> {
        self.parts().find(|entry| entry.part.source.shape.of() == of).map(|entry| entry.id)
    }

    /// The id the next part brought in takes: past every id the section ever gave.
    #[must_use]
    pub fn next(&self) -> PartCopyId {
        self.next.next()
    }

    /// A fresh id, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh(&mut self) -> Option<PartCopyId> {
        self.next.fresh()
    }

    /// The setups, by id.
    pub fn setups(&self) -> impl Iterator<Item = SetupEntry<'_>> {
        self.setups.iter().map(|(id, setup)| SetupEntry { id: *id, setup })
    }

    /// One setup.
    #[must_use]
    pub fn setup(&self, id: SetupId) -> Option<&Setup> {
        self.setups.get(&id)
    }

    /// The side of its parts the setup `id` cuts from; the top for none.
    #[must_use]
    pub fn side_of(&self, id: SetupId) -> SetupSide {
        self.setup(id).map(|setup| setup.side).unwrap_or_default()
    }

    /// The setups that machine `part`.
    pub fn setups_of(&self, part: PartCopyId) -> impl Iterator<Item = SetupId> + '_ {
        self.setups().filter(move |entry| entry.setup.parts.contains(&part)).map(|entry| entry.id)
    }

    /// THE SETUP NEW WORK GOES INTO: the one the person made active, else the last made; `None` with no setup made. A
    /// file naming one it does not hold reads as a file naming none: the last made.
    #[must_use]
    pub fn active_setup(&self) -> Option<SetupEntry<'_>> {
        let chosen = self.active.and_then(|id| Some(SetupEntry { id, setup: self.setup(id)? }));
        chosen.or_else(|| self.setups().last())
    }

    /// THE SETUP NEW WORK ON `parts` GOES INTO: the active one when it machines every one of them, else the only one
    /// that does.
    #[must_use]
    pub fn setup_for(&self, parts: &[PartCopyId]) -> SetupFor {
        let holding = |entry: &SetupEntry<'_>| parts.iter().all(|part| entry.setup.parts.contains(part));
        if let Some(active) = self.active_setup().filter(holding) {
            return SetupFor::One(active.id);
        }
        let mut setups = self.setups().filter(holding).map(|entry| entry.id);
        match (setups.next(), setups.next()) {
            (Some(one), None) => SetupFor::One(one),
            (Some(_), Some(_)) => SetupFor::Several,
            (None, _) if parts.iter().all(|part| self.setups_of(*part).next().is_some()) => SetupFor::NotTogether,
            (None, _) => SetupFor::NoSetup,
        }
    }

    /// The machine and the controller chosen for the project, if one is.
    #[must_use]
    pub fn kit(&self) -> Option<&SetupKit> {
        self.kit.as_ref()
    }

    /// Makes `kit` the kit of the project.
    pub(crate) fn put_kit(&mut self, kit: SetupKit) {
        self.kit = Some(kit);
    }

    /// The count of the copy of a machine taken now for the project; `None` when every one was given.
    pub(crate) fn fresh_kit_rev(&mut self) -> Option<u32> {
        self.kits_taken = self.kits_taken.checked_add(1)?;
        Some(self.kits_taken)
    }

    /// The setup `id` written for the kit of the project from now on.
    pub(crate) fn let_kit_go(&mut self, id: SetupId) {
        if let Some(setup) = self.setups.get_mut(&id) {
            setup.kit = None;
        }
    }

    /// Makes the setup `id` the active one.
    pub(crate) fn activate(&mut self, id: SetupId) {
        self.active = Some(id);
    }

    /// Lets the last setup made be the active one.
    pub(crate) fn activate_last(&mut self) {
        self.active = None;
    }

    /// THE ROWS OF THE PLAN in their order: the operations as they are cut, the manual steps between them.
    pub fn rows(&self) -> impl Iterator<Item = RowEntry<'_>> {
        self.operations.iter().map(|held| RowEntry { id: held.id, used: held.used, row: &held.row })
    }

    /// One row of the plan, an operation or a manual step.
    #[must_use]
    pub fn row(&self, id: OperationId) -> Option<&PlanRow> {
        self.entry(id).map(|entry| entry.row)
    }

    /// One row of the plan with its use.
    pub(crate) fn entry(&self, id: OperationId) -> Option<RowEntry<'_>> {
        self.rows().find(|entry| entry.id == id)
    }

    /// The operations, in the order they are cut: the rows of the plan but its manual steps.
    pub fn operations(&self) -> impl Iterator<Item = OperationEntry<'_>> {
        self.rows().filter_map(RowEntry::operation)
    }

    /// One operation.
    #[must_use]
    pub fn operation(&self, id: OperationId) -> Option<&CamOperation> {
        self.row(id)?.operation()
    }

    /// The operation `id` with its id, as the rows of the plan read it; `None` for an id that is no operation.
    #[must_use]
    pub fn operation_entry(&self, id: OperationId) -> Option<OperationEntry<'_>> {
        self.operation(id).map(|op| OperationEntry { id, op })
    }

    /// The operations of the setup `setup`, in the order they are cut.
    pub fn operations_of(&self, setup: SetupId) -> impl Iterator<Item = OperationEntry<'_>> {
        self.operations().filter(move |entry| entry.op.setup == setup)
    }

    /// THE OPERATIONS THAT ARE WORKED, in the order they are cut: every one but those left out. What is drawn, timed,
    /// simulated and written goes by this one door.
    pub fn worked(&self) -> impl Iterator<Item = OperationEntry<'_>> {
        self.rows().filter(|entry| entry.used == RowUse::Worked).filter_map(RowEntry::operation)
    }

    /// The operations of the setup `setup` that are worked ([`CamSection::worked`]).
    pub fn worked_in(&self, setup: SetupId) -> impl Iterator<Item = OperationEntry<'_>> {
        self.worked().filter(move |entry| entry.op.setup == setup)
    }

    /// THE MANUAL STEPS AROUND THE OPERATION `id` in the order of its setup: those since the operation before it, and -
    /// for the last operation of the setup - those after it. Every step of a setup that cuts anything stands by one
    /// operation and one alone. The rows left out say nothing and part nothing, and none
    /// stands by an operation left out.
    #[must_use]
    pub fn steps_around(&self, id: OperationId) -> StepsAround {
        let mut around = StepsAround::default();
        let held = self.entry(id).filter(|entry| entry.used == RowUse::Worked);
        let Some(setup) = held.map(|entry| entry.row.setup()) else { return around };
        let mut passed = Passed::Before;
        for entry in self.rows().filter(|entry| entry.used == RowUse::Worked && entry.row.setup() == setup) {
            match (entry.row, passed) {
                (PlanRow::Operation(_), Passed::Before) if entry.id == id => passed = Passed::After,
                // an operation before this one: the steps so far are its own
                (PlanRow::Operation(_), Passed::Before) => around.before.clear(),
                // an operation after this one: the steps between are its own
                (PlanRow::Operation(_), Passed::After) => {
                    around.after.clear();
                    return around;
                }
                (PlanRow::Manual(step), Passed::Before) => around.before.push(step.words.clone()),
                (PlanRow::Manual(step), Passed::After) => around.after.push(step.words.clone()),
            }
        }
        around
    }

    /// Whether `op` was taken from an earlier copy of a part than the one held now: its path is refused until it is
    /// taken again.
    #[must_use]
    pub fn lies_on_old_copy(&self, op: &CamOperation) -> bool {
        let old = |taken: crate::TakenFrom| self.part(taken.part).is_some_and(|part| taken.of_other_copy(part));
        op.taken().into_iter().any(old)
    }

    /// Whether the section holds its invariants: every id given by its counter and given once, one part per source in
    /// the CAD, every part brought in at least once and of a whole measure, every setup as making it checks and kept
    /// with its parts in order, the copy of the machine of the project one its counter gave, every row of the plan as
    /// adding it checks, the chain of an operation of this copy or of one before (an operation stale since its part
    /// came in again). What a file read must hold before it is trusted.
    #[must_use]
    pub fn whole(&self) -> bool {
        let mut sources = BTreeSet::new();
        let parts = self.parts().all(|entry| {
            self.next.gave(entry.id)
                && entry.part.imports >= 1
                && entry.part.extent.whole()
                && entry.part.laid_whole()
                && sources.insert(entry.part.source.shape.of())
        });
        let setups = self.setups().all(|entry| {
            self.next_setup.gave(entry.id)
                && self.setup_refused(entry.setup).is_none()
                && *entry.setup == entry.setup.kept()
        });
        let held = self.kit_whole() && self.rows_whole() && self.tools_whole();
        parts && setups && held && self.fixtures_whole() && self.programs_whole()
    }

    /// Whether every program is whole: its id given by its counter, the program as the section takes it.
    fn programs_whole(&self) -> bool {
        self.programs().all(|entry| self.next_program.gave(entry.id) && self.program_refused(entry.program).is_none())
    }

    /// The programs made, by id.
    pub fn programs(&self) -> impl Iterator<Item = ProgramEntry<'_>> {
        self.programs.iter().map(|(id, program)| ProgramEntry { id: *id, program })
    }

    /// The program of `id`.
    #[must_use]
    pub fn program(&self, id: ProgramId) -> Option<&NcProgram> {
        self.programs.get(&id)
    }

    /// A fresh id of a program, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_program(&mut self) -> Option<ProgramId> {
        self.next_program.fresh()
    }

    /// Puts `program` under `id`.
    pub(crate) fn put_program(&mut self, id: ProgramId, program: NcProgram) {
        self.programs.insert(id, program);
    }

    /// Takes the program of `id` out.
    pub(crate) fn take_program(&mut self, id: ProgramId) -> Option<NcProgram> {
        self.programs.remove(&id)
    }

    /// The folder of programs, when one was chosen.
    #[must_use]
    pub fn programs_folder(&self) -> Option<&ProgramsFolder> {
        self.folder.as_ref()
    }

    /// Makes `folder` the folder of programs.
    pub(crate) fn put_folder(&mut self, folder: ProgramsFolder) {
        self.folder = Some(folder);
    }

    /// THE ROWS `ids` TAKEN OUT OF THE PROGRAMS that chose them, as they leave their setup: a program left with none
    /// goes, and its setup is written whole again.
    pub(crate) fn unchoose(&mut self, ids: &[OperationId]) {
        for program in self.programs.values_mut() {
            if let ProgramOps::Chosen(chosen) = &mut program.ops {
                chosen.retain(|id| !ids.contains(id));
            }
        }
        self.programs.retain(|_, program| program.ops != ProgramOps::Chosen(Vec::new()));
    }

    /// Whether every clamp is whole: its id given by its counter, the clamp as a section keeps it.
    fn fixtures_whole(&self) -> bool {
        self.fixtures()
            .all(|entry| self.next_fixture.gave(entry.id) && self.fixture_kept_refused(entry.fixture).is_none())
    }

    /// The clamps of every setup, by id.
    pub fn fixtures(&self) -> impl Iterator<Item = FixtureEntry<'_>> {
        self.fixtures.iter().map(|(id, fixture)| FixtureEntry { id: *id, fixture })
    }

    /// The clamp of `id`.
    #[must_use]
    pub fn fixture(&self, id: FixtureId) -> Option<&Fixture> {
        self.fixtures.get(&id)
    }

    /// A fresh id of a clamp, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_fixture(&mut self) -> Option<FixtureId> {
        self.next_fixture.fresh()
    }

    /// Puts `fixture` under `id`.
    pub(crate) fn put_fixture(&mut self, id: FixtureId, fixture: Fixture) {
        self.fixtures.insert(id, fixture);
    }

    /// Takes the clamp of `id` out.
    pub(crate) fn take_fixture(&mut self, id: FixtureId) -> Option<Fixture> {
        self.fixtures.remove(&id)
    }

    /// Whether the copy of the machine of the project, when it keeps one, is one its counter gave.
    fn kit_whole(&self) -> bool {
        match &self.kit {
            Some(SetupKit::Copied(copy)) => (1..=self.kits_taken).contains(&copy.rev),
            Some(SetupKit::Unbound { .. }) | None => true,
        }
    }

    /// Whether every row of the plan is whole: its id given by its counter and given once, an operation as adding it
    /// checks, a manual step of a setup held.
    fn rows_whole(&self) -> bool {
        let mut ids = BTreeSet::new();
        self.rows().all(|entry| {
            let refused = self.row_refused(entry.row, entry.row.setup());
            self.next_operation.gave(entry.id) && ids.insert(entry.id) && refused.is_none()
        })
    }

    /// Whether every tool of the table is whole: its id given by its counter, the tool itself ([`CamTool::refused`]).
    fn tools_whole(&self) -> bool {
        self.tools().all(|entry| self.next_tool.gave(entry.id) && entry.tool.refused().is_none())
    }

    /// The operation `op` of the section with its tool whole, as it would be asked; `None` when the table does not hold
    /// its tool.
    #[must_use]
    pub fn draft(&self, op: &CamOperation) -> Option<crate::OperationDraft> {
        self.tool(op.tool).map(|tool| op.asked_with(tool.clone()))
    }

    /// The tools of the table, by id.
    pub fn tools(&self) -> impl Iterator<Item = TableTool<'_>> {
        self.tools.iter().map(|(id, tool)| TableTool { id: *id, tool })
    }

    /// One tool.
    #[must_use]
    pub fn tool(&self, id: CamToolId) -> Option<&CamTool> {
        self.tools.get(&id)
    }

    /// The number a tool put in the table now is given: one past the highest held, 1 in an empty table; past the
    /// highest number a tool takes, the lowest free.
    #[must_use]
    pub fn next_tool_number(&self) -> u32 {
        let past = self.tools().map(|entry| entry.tool.number).max().map_or(1, |most| most.saturating_add(1));
        if past <= ToolNumber::MOST {
            return past;
        }
        (1..=ToolNumber::MOST).find(|number| self.holder_of(*number).is_none()).unwrap_or(past)
    }

    /// `tool` AS THE TABLE WOULD HOLD IT for an operation: the tool held that is it; else the one held with the same
    /// cutter, whatever number was asked - a cutter typed again is the same cutter, one of a library only the one
    /// copied from there; else itself, given the next number where another cutter holds its own. The one rule a number
    /// is given by.
    #[must_use]
    pub fn numbered(&self, tool: &CamTool) -> CamTool {
        let held = |fits: &dyn Fn(&CamTool) -> bool| self.tools().map(|entry| entry.tool).find(|held| fits(held));
        if let Some(one) = held(&|one| one.same(tool)).or_else(|| held(&|one| tool.is_known_as(one))) {
            return one.clone();
        }
        let number = if self.holder_of(tool.number).is_some() { self.next_tool_number() } else { tool.number };
        CamTool { number, ..tool.clone() }
    }

    /// The first tool of the table the controller knows by `number`.
    #[must_use]
    pub fn holder_of(&self, number: u32) -> Option<CamToolId> {
        self.tools().find(|entry| entry.tool.number == number).map(|entry| entry.id)
    }

    /// Another tool of the number of the tool `id` that an operation cuts with: in a file of an older version, two
    /// cutters the controller knows by one number.
    #[must_use]
    pub fn number_shared(&self, id: CamToolId) -> Option<CamToolId> {
        let number = self.tool(id)?.number;
        let cuts = |tool: CamToolId| self.operations().any(|entry| entry.op.tool == tool);
        self.tools().find(|entry| entry.id != id && entry.tool.number == number && cuts(entry.id)).map(|entry| entry.id)
    }

    /// Puts `tool` under `id`, in place of the tool held there.
    pub(crate) fn put_tool(&mut self, id: CamToolId, tool: CamTool) {
        self.tools.insert(id, tool);
    }

    /// Takes the tool of `id` out.
    pub(crate) fn take_tool(&mut self, id: CamToolId) -> Option<CamTool> {
        self.tools.remove(&id)
    }

    /// THE ID OF `tool` IN THE TABLE: of the tool held that is it ([`CamTool::same`]), else a fresh one it is put
    /// under; `None` when every id was given. The one door a tool enters the table by, for an operation added and a
    /// file of an older version alike.
    pub(crate) fn tool_for(&mut self, tool: &CamTool) -> Option<CamToolId> {
        if let Some(held) = self.tools().find(|entry| entry.tool.same(tool)) {
            return Some(held.id);
        }
        let id = self.next_tool.fresh()?;
        self.tools.insert(id, tool.clone());
        Some(id)
    }

    /// Puts `part` under `id`.
    pub(crate) fn insert(&mut self, id: PartCopyId, part: ImportedPart) {
        self.parts.insert(id, part);
    }

    /// Takes the part of `id` out.
    pub(crate) fn take(&mut self, id: PartCopyId) -> Option<ImportedPart> {
        self.parts.remove(&id)
    }

    /// A fresh id of a setup, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_setup(&mut self) -> Option<SetupId> {
        self.next_setup.fresh()
    }

    /// Puts `setup` under `id`.
    pub(crate) fn put_setup(&mut self, id: SetupId, setup: Setup) {
        self.setups.insert(id, setup);
    }

    /// Takes the setup of `id` out, and the rows of the plan that stand in it.
    pub(crate) fn take_setup(&mut self, id: SetupId) -> Option<Setup> {
        self.operations.retain(|held| held.row.setup() != id);
        self.fixtures.retain(|_, fixture| fixture.setup != id);
        self.programs.retain(|_, program| program.setup != id);
        self.active = self.active.filter(|active| *active != id);
        self.setups.remove(&id)
    }

    /// A fresh id of a row of the plan, the next one moved past it; `None` when every id was given.
    pub(crate) fn fresh_operation(&mut self) -> Option<OperationId> {
        self.next_operation.fresh()
    }

    /// Puts `row` under `id`: in its place and used as it was when the id is held, after the last and worked otherwise.
    pub(crate) fn put_row(&mut self, id: OperationId, row: PlanRow) {
        match self.operations.iter_mut().find(|held| held.id == id) {
            Some(held) => held.row = row,
            None => self.operations.push(HeldRow { id, used: RowUse::Worked, row }),
        }
    }

    /// THE PLACE IN THE PLAN THE ROW OF `ask` IS CARRIED TO, once taken out of it: before or after the one it is
    /// let go on; `None` when either is gone or it would stand where it stands, in the setup it stands in - the one
    /// rule of a carry, for its check and for the carry itself.
    pub(crate) fn carried_to(&self, ask: crate::OperationMoveAsk) -> Option<usize> {
        let from = self.operations.iter().position(|held| held.id == ask.id)?;
        let onto = self.operations.iter().position(|held| held.id == ask.onto)?;
        let setup = |at: usize| self.operations.get(at).map(|held| held.row.setup());
        let crosses = setup(from) != setup(onto);
        // the place of the one let go on once the carried one is taken out
        let onto = if onto > from { onto - 1 } else { onto };
        let at = match ask.place {
            crate::RowPlace::Before => onto,
            crate::RowPlace::After => onto + 1,
        };
        (ask.id != ask.onto && (crosses || at != from)).then_some(at)
    }

    /// The row of `ask` carried to its place ([`CamSection::carried_to`]), into the setup of the row it is let go on;
    /// nothing where it has none. Carried into another setup, it leaves the programs that chose it.
    pub(crate) fn move_row(&mut self, ask: crate::OperationMoveAsk) {
        let Some(at) = self.carried_to(ask) else { return };
        let Some(from) = self.operations.iter().position(|held| held.id == ask.id) else { return };
        let setup = self.row(ask.onto).map(PlanRow::setup);
        let mut carried = self.operations.remove(from);
        let left = setup.filter(|setup| *setup != carried.row.setup());
        if let Some(setup) = setup {
            carried.row.put_into(setup);
        }
        self.operations.insert(at, carried);
        // a program writes its own setup: a row moved into another leaves the programs that chose it
        if left.is_some() {
            self.unchoose(&[ask.id]);
        }
    }

    /// THE ROWS OF THE SETUP `setup` PUT IN THE ORDER OF `rows`, into the places its rows hold in the plan: the rows of
    /// the other setups keep theirs. A row of the setup `rows` does not name keeps its place after those it names.
    pub(crate) fn put_order(&mut self, setup: SetupId, rows: &[OperationId]) {
        let places: Vec<usize> =
            self.operations.iter().enumerate().filter(|held| held.1.row.setup() == setup).map(|held| held.0).collect();
        let mut taken: Vec<HeldRow> = places.iter().filter_map(|at| self.operations.get(*at).cloned()).collect();
        let mut order: Vec<HeldRow> = Vec::with_capacity(taken.len());
        for id in rows {
            if let Some(at) = taken.iter().position(|held| held.id == *id) {
                order.push(taken.remove(at));
            }
        }
        order.append(&mut taken);
        for (at, held) in places.into_iter().zip(order) {
            if let Some(slot) = self.operations.get_mut(at) {
                *slot = held;
            }
        }
    }

    /// The row of `id` put last in the plan, in the setup `setup`.
    pub(crate) fn carry_last(&mut self, id: OperationId, setup: SetupId) {
        let Some(at) = self.operations.iter().position(|held| held.id == id) else { return };
        let mut carried = self.operations.remove(at);
        carried.row.put_into(setup);
        self.operations.push(carried);
    }

    /// The rows of `ids` used as `used`.
    pub(crate) fn use_rows(&mut self, ids: &[OperationId], used: RowUse) {
        for held in self.operations.iter_mut().filter(|held| ids.contains(&held.id)) {
            held.used = used;
        }
    }

    /// THE CUTS TO A SIDE OF A SHEET KEPT AT IT once it is as thick as `sheet.now`, along curves of a sketch on
    /// `part`: from the top a contour, a pocket or a slot whose bottom stood at the far side of the sheet of
    /// `sheet.was`, from the bottom a facing whose bottom stood at its near one, goes to that side of this one; a cut
    /// that stopped anywhere else stays where it was. The other side is the sketch itself and moves nowhere.
    pub(crate) fn cut_through(&mut self, part: PartCopyId, sheet: Thicknesses) {
        let Thicknesses { was, now } = sheet;
        let sides: BTreeMap<SetupId, SetupSide> = self.setups.iter().map(|(id, setup)| (*id, setup.side)).collect();
        for held in &mut self.operations {
            let PlanRow::Operation(op) = &mut held.row else { continue };
            let on_sheet = |curves: &CurvesTaken| curves.part == part && curves.sketch().is_some();
            if !op.kind.curves().into_iter().any(on_sheet) {
                continue;
            }
            let side = sides.get(&op.setup).copied().unwrap_or_default();
            // over the sketch as the spindle sees it: the sheet lies under it from the top, over it from the bottom
            let over = match side {
                SetupSide::Top => -1.0,
                SetupSide::Bottom => 1.0,
                // a sheet set down on a face is cut across, not through its sides
                SetupSide::OnFace(_) => continue,
            };
            let bottom = match (&mut op.kind, side) {
                (OperationKind::Contour(contour), SetupSide::Top) => &mut contour.heights.bottom,
                (OperationKind::Pocket(pocket), SetupSide::Top) => &mut pocket.heights.bottom,
                (OperationKind::Slot(slot), SetupSide::Top) => &mut slot.heights.bottom,
                (OperationKind::Face(face), SetupSide::Bottom) => &mut face.heights.bottom,
                (
                    OperationKind::Contour(_) | OperationKind::Pocket(_) | OperationKind::Slot(_),
                    SetupSide::Bottom | SetupSide::OnFace(_),
                )
                | (OperationKind::Face(_), SetupSide::Top | SetupSide::OnFace(_))
                | (
                    OperationKind::Flats(_)
                    | OperationKind::Engrave(_)
                    | OperationKind::VCarve(_)
                    | OperationKind::Chamfer(_)
                    | OperationKind::Drill(_)
                    | OperationKind::Bore(_)
                    | OperationKind::Thread(_),
                    SetupSide::Top | SetupSide::Bottom | SetupSide::OnFace(_),
                ) => continue,
            };
            let at_side = (bottom.offset.mm - over * was.mm).abs() <= tol::SAME_POINT.mm;
            if bottom.from == HeightFrom::Chain && at_side {
                bottom.offset = Length::mm(over * now.mm);
            }
        }
    }

    /// Takes the row of `id` out of the plan.
    pub(crate) fn take_row(&mut self, id: OperationId) -> Option<PlanRow> {
        let at = self.operations.iter().position(|held| held.id == id)?;
        Some(self.operations.remove(at).row)
    }
}

/// How thick a sheet was and is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thicknesses {
    /// As it was brought in before.
    pub(crate) was: Length,
    /// As it is brought in now.
    pub(crate) now: Length,
}
