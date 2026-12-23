//! The steps of the Machining's section: every operation the section takes, with the code it is asked by and the name
//! of the step of undo. The one job owned here: the list of them and their words; what each does is `section.rs`'s.

use qymcad_phrase::{Key, key};

use crate::named::OperationSort;
use crate::surface_sorts::SurfaceSort;

/// What an operation of the section does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CamStep {
    /// Bring the bodies and the sheets of the sketches picked in, as one step.
    Import,
    /// Bring the part picked in again, as its part stands now.
    Reimport,
    /// Take the part picked out.
    Remove,
    /// Lay the part picked again: moved along the table and turned about its upright line.
    LayPart,
    /// Choose the machine and the controller of the project.
    ChooseKit,
    /// Make a setup of the copies picked.
    AddSetup,
    /// Change the setup named to what the request asks.
    ChangeSetup,
    /// Remove the setup named and its operations.
    RemoveSetup,
    /// Make the setup named the active one: new operations go into it.
    ActivateSetup,
    /// Put the operations of the setup named in the order of their cutters, every rule of the work kept.
    OrderByTools,
    /// Make an operation of the sort of what is picked on a copy, in the setup of its part.
    Add(OperationSort),
    /// Change the operation of the sort named to what the request asks.
    Change(OperationSort),
    /// Add a manual step of the words asked to a setup.
    AddManual,
    /// Change the manual step named to what the request asks.
    ChangeManual,
    /// Take the curves of the operation named again, as its part or its sketch stands now.
    TakeAgain,
    /// Take the holes of the operation named again, as its part or its sketch stands now.
    TakeHolesAgain,
    /// Remove the rows of the plan named, operations and manual steps.
    RemoveOperation,
    /// Carry the row of the plan named before or after another.
    MoveOperation,
    /// Carry the setup named before or after another.
    MoveSetup,
    /// Put the rows of the plan named into the setup named, after its last.
    CarryRows,
    /// Name the setup or the operation named.
    Rename,
    /// Leave the rows of the plan named out of the work.
    LeaveOut,
    /// Work the rows of the plan named that are left out.
    Work,
    /// Copy the row of the plan named right after itself.
    DuplicateRow,
    /// Copy the setup named with its rows and its machine.
    DuplicateSetup,
    /// Find every hole of the copy picked and add a drilling to each diameter, as one step.
    FindHoles,
    /// Lay the template chosen on the part picked: its rows added in the setup asked, as one step.
    LayTemplate,
    /// Lay the operations named at copies, or cut them once again, as one step.
    ChangeCopies,
    /// Take the tool of the table named out: one no operation cuts with.
    RemoveTool,
    /// Copy the cutter of the library the tool of the table named came from again, as the library holds it now.
    UpdateTool,
    /// Put the cutter of a library chosen in place of the tool of the table named, in every operation that cuts with
    /// it.
    ReplaceTool,
    /// Give the tool of the table named another number.
    NumberTool,
    /// Put a clamp into a setup.
    AddFixture,
    /// Change the clamp named to what the request asks.
    ChangeFixture,
    /// Take the clamps named out.
    RemoveFixtures,
    /// Make a program of a setup.
    AddProgram,
    /// Change a program.
    ChangeProgram,
    /// Remove a program.
    RemoveProgram,
    /// Choose the folder of programs.
    ChooseFolder,
}

impl CamStep {
    /// Every step, in the order they are registered.
    pub(crate) const ALL: [CamStep; 69] = [
        CamStep::Import,
        CamStep::Reimport,
        CamStep::Remove,
        CamStep::LayPart,
        CamStep::ChooseKit,
        CamStep::AddSetup,
        CamStep::ChangeSetup,
        CamStep::RemoveSetup,
        CamStep::ActivateSetup,
        CamStep::OrderByTools,
        CamStep::Add(OperationSort::Contour),
        CamStep::Change(OperationSort::Contour),
        CamStep::Add(OperationSort::Pocket),
        CamStep::Change(OperationSort::Pocket),
        CamStep::Add(OperationSort::Flats),
        CamStep::Change(OperationSort::Flats),
        CamStep::Add(OperationSort::Face),
        CamStep::Change(OperationSort::Face),
        CamStep::Add(OperationSort::Slot),
        CamStep::Change(OperationSort::Slot),
        CamStep::Add(OperationSort::Drill),
        CamStep::Change(OperationSort::Drill),
        CamStep::Add(OperationSort::Engrave),
        CamStep::Change(OperationSort::Engrave),
        CamStep::Add(OperationSort::VCarve),
        CamStep::Change(OperationSort::VCarve),
        CamStep::Add(OperationSort::Chamfer),
        CamStep::Change(OperationSort::Chamfer),
        CamStep::Add(OperationSort::Bore),
        CamStep::Change(OperationSort::Bore),
        CamStep::Add(OperationSort::Thread),
        CamStep::Change(OperationSort::Thread),
        CamStep::Add(OperationSort::Surface(SurfaceSort::Rough)),
        CamStep::Change(OperationSort::Surface(SurfaceSort::Rough)),
        CamStep::Add(OperationSort::Surface(SurfaceSort::Waterline)),
        CamStep::Change(OperationSort::Surface(SurfaceSort::Waterline)),
        CamStep::Add(OperationSort::Surface(SurfaceSort::Parallel)),
        CamStep::Change(OperationSort::Surface(SurfaceSort::Parallel)),
        CamStep::Add(OperationSort::Surface(SurfaceSort::Project)),
        CamStep::Change(OperationSort::Surface(SurfaceSort::Project)),
        CamStep::Add(OperationSort::Surface(SurfaceSort::Pencil)),
        CamStep::Change(OperationSort::Surface(SurfaceSort::Pencil)),
        CamStep::AddManual,
        CamStep::ChangeManual,
        CamStep::TakeAgain,
        CamStep::TakeHolesAgain,
        CamStep::RemoveOperation,
        CamStep::MoveOperation,
        CamStep::MoveSetup,
        CamStep::CarryRows,
        CamStep::Rename,
        CamStep::LeaveOut,
        CamStep::Work,
        CamStep::DuplicateRow,
        CamStep::DuplicateSetup,
        CamStep::FindHoles,
        CamStep::LayTemplate,
        CamStep::ChangeCopies,
        CamStep::RemoveTool,
        CamStep::UpdateTool,
        CamStep::ReplaceTool,
        CamStep::NumberTool,
        CamStep::AddFixture,
        CamStep::ChangeFixture,
        CamStep::RemoveFixtures,
        CamStep::AddProgram,
        CamStep::ChangeProgram,
        CamStep::RemoveProgram,
        CamStep::ChooseFolder,
    ];

    /// The name of the step of the document it makes.
    pub(crate) fn name(self) -> Key {
        match self {
            CamStep::Import => key!("cam-step-import"),
            CamStep::Reimport => key!("cam-step-reimport"),
            CamStep::Remove => key!("cam-step-remove"),
            CamStep::LayPart => key!("cam-step-lay-part"),
            CamStep::ChooseKit => key!("cam-step-machine"),
            CamStep::AddSetup => key!("cam-step-setup-add"),
            CamStep::ChangeSetup => key!("cam-step-setup-change"),
            CamStep::RemoveSetup => key!("cam-step-setup-remove"),
            CamStep::ActivateSetup => key!("cam-step-setup-activate"),
            CamStep::OrderByTools => key!("cam-step-order-by-tools"),
            CamStep::Add(OperationSort::Contour) => key!("cam-step-contour"),
            CamStep::Change(OperationSort::Contour) => key!("cam-step-contour-change"),
            CamStep::Add(OperationSort::Pocket) => key!("cam-step-pocket"),
            CamStep::Change(OperationSort::Pocket) => key!("cam-step-pocket-change"),
            CamStep::Add(OperationSort::Flats) => key!("cam-step-flats"),
            CamStep::Change(OperationSort::Flats) => key!("cam-step-flats-change"),
            CamStep::Add(OperationSort::Face) => key!("cam-step-face"),
            CamStep::Change(OperationSort::Face) => key!("cam-step-face-change"),
            CamStep::Add(OperationSort::Slot) => key!("cam-step-slot"),
            CamStep::Change(OperationSort::Slot) => key!("cam-step-slot-change"),
            CamStep::Add(OperationSort::Drill) => key!("cam-step-drill"),
            CamStep::Change(OperationSort::Drill) => key!("cam-step-drill-change"),
            CamStep::Add(OperationSort::Engrave) => key!("cam-step-engrave"),
            CamStep::Change(OperationSort::Engrave) => key!("cam-step-engrave-change"),
            CamStep::Add(OperationSort::VCarve) => key!("cam-step-v-carve"),
            CamStep::Change(OperationSort::VCarve) => key!("cam-step-v-carve-change"),
            CamStep::Add(OperationSort::Chamfer) => key!("cam-step-chamfer"),
            CamStep::Change(OperationSort::Chamfer) => key!("cam-step-chamfer-change"),
            CamStep::Add(OperationSort::Bore) => key!("cam-step-bore"),
            CamStep::Change(OperationSort::Bore) => key!("cam-step-bore-change"),
            CamStep::Add(OperationSort::Thread) => key!("cam-step-thread"),
            CamStep::Change(OperationSort::Thread) => key!("cam-step-thread-change"),
            CamStep::Add(OperationSort::Surface(sort)) => sort.words().add.name,
            CamStep::Change(OperationSort::Surface(sort)) => sort.words().change.name,
            CamStep::AddManual => key!("cam-step-manual"),
            CamStep::ChangeManual => key!("cam-step-manual-change"),
            CamStep::TakeAgain => key!("cam-step-take-again"),
            CamStep::TakeHolesAgain => key!("cam-step-take-holes-again"),
            CamStep::RemoveOperation => key!("cam-step-operation-remove"),
            CamStep::MoveOperation => key!("cam-step-operation-move"),
            CamStep::MoveSetup => key!("cam-step-setup-move"),
            CamStep::CarryRows => key!("cam-step-rows-carry"),
            CamStep::Rename => key!("cam-step-rename"),
            CamStep::LeaveOut => key!("cam-step-leave-out"),
            CamStep::Work => key!("cam-step-work"),
            CamStep::DuplicateRow => key!("cam-step-operation-copy"),
            CamStep::DuplicateSetup => key!("cam-step-setup-copy"),
            CamStep::FindHoles => key!("cam-step-find-holes"),
            CamStep::LayTemplate => key!("cam-step-lay-template"),
            CamStep::ChangeCopies => key!("cam-step-change-copies"),
            CamStep::RemoveTool => key!("cam-step-tool-remove"),
            CamStep::UpdateTool => key!("cam-step-tool-update"),
            CamStep::ReplaceTool => key!("cam-step-tool-replace"),
            CamStep::NumberTool => key!("cam-step-tool-number"),
            CamStep::AddFixture => key!("cam-step-fixture-add"),
            CamStep::ChangeFixture => key!("cam-step-fixture-change"),
            CamStep::RemoveFixtures => key!("cam-step-fixture-remove"),
            CamStep::AddProgram => key!("cam-step-program-add"),
            CamStep::ChangeProgram => key!("cam-step-program-change"),
            CamStep::RemoveProgram => key!("cam-step-program-remove"),
            CamStep::ChooseFolder => key!("cam-step-programs-folder"),
        }
    }

    /// The code of the operation.
    pub(crate) fn code(self) -> &'static str {
        match self {
            CamStep::Import => "import",
            CamStep::Reimport => "reimport",
            CamStep::Remove => "remove",
            CamStep::LayPart => "lay-part",
            CamStep::ChooseKit => "machine",
            CamStep::AddSetup => "setup-add",
            CamStep::ChangeSetup => "setup-change",
            CamStep::RemoveSetup => "setup-remove",
            CamStep::ActivateSetup => "setup-activate",
            CamStep::OrderByTools => "order-by-tools",
            CamStep::Add(OperationSort::Contour) => "contour",
            CamStep::Change(OperationSort::Contour) => "contour-change",
            CamStep::Add(OperationSort::Pocket) => "pocket",
            CamStep::Change(OperationSort::Pocket) => "pocket-change",
            CamStep::Add(OperationSort::Flats) => "flats",
            CamStep::Change(OperationSort::Flats) => "flats-change",
            CamStep::Add(OperationSort::Face) => "face",
            CamStep::Change(OperationSort::Face) => "face-change",
            CamStep::Add(OperationSort::Slot) => "slot",
            CamStep::Change(OperationSort::Slot) => "slot-change",
            CamStep::Add(OperationSort::Drill) => "drill",
            CamStep::Change(OperationSort::Drill) => "drill-change",
            CamStep::Add(OperationSort::Engrave) => "engrave",
            CamStep::Change(OperationSort::Engrave) => "engrave-change",
            CamStep::Add(OperationSort::VCarve) => "v-carve",
            CamStep::Change(OperationSort::VCarve) => "v-carve-change",
            CamStep::Add(OperationSort::Chamfer) => "chamfer",
            CamStep::Change(OperationSort::Chamfer) => "chamfer-change",
            CamStep::Add(OperationSort::Bore) => "bore",
            CamStep::Change(OperationSort::Bore) => "bore-change",
            CamStep::Add(OperationSort::Thread) => "thread",
            CamStep::Change(OperationSort::Thread) => "thread-change",
            CamStep::Add(OperationSort::Surface(sort)) => sort.words().add.code,
            CamStep::Change(OperationSort::Surface(sort)) => sort.words().change.code,
            CamStep::AddManual => "manual",
            CamStep::ChangeManual => "manual-change",
            CamStep::TakeAgain => "take-again",
            CamStep::TakeHolesAgain => "take-holes-again",
            CamStep::RemoveOperation => "operation-remove",
            CamStep::MoveOperation => "operation-move",
            CamStep::MoveSetup => "setup-move",
            CamStep::CarryRows => "rows-carry",
            CamStep::Rename => "rename",
            CamStep::LeaveOut => "leave-out",
            CamStep::Work => "work",
            CamStep::DuplicateRow => "operation-copy",
            CamStep::DuplicateSetup => "setup-copy",
            CamStep::FindHoles => "find-holes",
            CamStep::LayTemplate => "lay-template",
            CamStep::ChangeCopies => "change-copies",
            CamStep::RemoveTool => "tool-remove",
            CamStep::UpdateTool => "tool-update",
            CamStep::ReplaceTool => "tool-replace",
            CamStep::NumberTool => "tool-number",
            CamStep::AddFixture => "fixture-add",
            CamStep::ChangeFixture => "fixture-change",
            CamStep::RemoveFixtures => "fixture-remove",
            CamStep::AddProgram => "program-add",
            CamStep::ChangeProgram => "program-change",
            CamStep::RemoveProgram => "program-remove",
            CamStep::ChooseFolder => "programs-folder",
        }
    }
}
