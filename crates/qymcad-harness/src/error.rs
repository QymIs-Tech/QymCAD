//! Why the driver could not do what a check asked: every gesture whose target is missing fails with a named cause,
//! never silently.

use std::fmt;
use std::path::PathBuf;

use qymcad::StartFailure;
use qymcad_doc::FeatureCode;
use qymcad_raster::PictureRefused;
use qymcad_tool::{Aim, Code, CommandId, FieldKey, FixtureRef, PressKey, ToolId};

/// The pixels of the view drawn in the colour of a cut as a tick of the plan is taken off and put on again.
#[derive(Clone, Copy, Debug)]
pub struct PathPixels {
    /// Before the tick was taken off.
    pub shown: usize,
    /// With the tick off.
    pub hidden: usize,
    /// With the tick on again.
    pub back: usize,
}

/// WHY THE DRIVER COULD NOT DO WHAT A CHECK ASKED.
#[derive(Clone, Debug)]
pub enum DriverError {
    /// The program did not start.
    Start {
        /// Why, as the program said it.
        failure: StartFailure,
    },
    /// The settings of the check's home did not take a change asked of them before the start.
    Settings {
        /// Why, as the store said it.
        refused: qymcad_settings::ChangeRefused,
    },
    /// The folder of the check could not be made or written.
    Folder {
        /// The folder or file.
        path: PathBuf,
        /// What the system answered.
        kind: std::io::ErrorKind,
    },
    /// No widget on screen shows these words.
    NoSuchWords {
        /// The words looked for.
        words: String,
    },
    /// A widget that should be gone is on the screen still.
    StillShown {
        /// Its words.
        words: String,
    },
    /// The registry holds no command of this id, or none on screen to press.
    NoSuchCommand {
        /// The command.
        command: CommandId,
    },
    /// No command of the registry takes this tool.
    NoCommandFor {
        /// The tool.
        tool: ToolId,
    },
    /// The code of an add-on is no code of a workbench or of a section.
    NotACode {
        /// The text taken for a code.
        code: &'static str,
    },
    /// No command of the workbench runs a tool or an action of this code.
    NoSuchToolCode {
        /// The workbench's code.
        bench: &'static str,
        /// The code looked for.
        tool: Code,
    },
    /// The tool asked for is not in hand after its command ran.
    NotTaken {
        /// The tool.
        tool: ToolId,
    },
    /// The registry holds no spec of this tool.
    NoSpec {
        /// The tool.
        tool: ToolId,
    },
    /// The tool lit another count of edges it will take beyond the clicks than the chain running on from them holds.
    LitOther {
        /// The tool.
        tool: ToolId,
        /// The edges the chain holds beyond the clicks.
        expected: usize,
        /// The edges lit.
        lit: usize,
    },
    /// The tool is still in hand after every Esc it was given.
    StillInHand {
        /// The tool.
        tool: ToolId,
        /// How many Esc were pressed.
        escapes: u32,
    },
    /// The tool in hand has no field of this key, or none shown.
    NoField {
        /// The field.
        field: FieldKey,
    },
    /// The tool in hand has no one-shot button of this key.
    NoPress {
        /// The button.
        press: PressKey,
    },
    /// A click of a contract lands nowhere on the window: behind the eye, or outside the view.
    NotInView {
        /// The click.
        aim: Aim,
    },
    /// A click of a contract on a face, an edge or a corner lands where a face of the model stands before it: the
    /// view does not show the place, and a person could not click it from where the camera stands.
    Hidden {
        /// The click.
        aim: Aim,
        /// The point of the face the view shows there, nearer the eye.
        seen: qymcad_math::Point3,
    },
    /// A click of a contract in the view lands on a window, a popup or the box of the tool in hand laid over it there.
    Covered {
        /// The click.
        aim: Aim,
    },
    /// The view cube has no face, edge or corner turning the view to this side.
    NoCubeFace {
        /// The side asked.
        side: qymcad_view::StandardView,
    },
    /// A point of the sheet was aimed at with no sketch open.
    NoOpenSketch,
    /// No tree row shows the record of this kind the check looked for.
    NoSuchNode {
        /// The kind of node.
        kind: FeatureCode,
    },
    /// A step that makes a node left the history without a new one of this kind last: the tool was refused.
    NodeNotMade {
        /// The kind of node.
        kind: FeatureCode,
    },
    /// A copy of a part laid by the tool does not stand where it was moved and turned.
    PartNotLaid {
        /// The point it is laid by now; `None` where there is no copy.
        now: Option<qymcad_math::Point3>,
    },
    /// A part whose height reads a variable does not stand as high as the variable was given.
    PartHeight {
        /// The height the variable was given, mm.
        asked: f64,
        /// What the variable comes to; `None` where the document has none of its name.
        variable: Option<f64>,
        /// How high the body stands; `None` where no body is shown.
        body: Option<f64>,
    },
    /// The holes of two parts were not made as an operation of each.
    HolesOfParts {
        /// The parts of the operations of the plan, by their ids, in its order.
        parts: Vec<u64>,
    },
    /// The contour made does not go down as deep as asked.
    CutDownTo {
        /// The bottoms of the contours of the plan, mm, in its order.
        bottoms: Vec<f64>,
        /// The bottom asked.
        asked: f64,
    },
    /// The program has no chooser waiting for an answer.
    NothingAsked,
    /// The program did not come to rest within the frames a step may take.
    StillBusy {
        /// How many frames were run.
        frames: u32,
        /// What still ran at the last of them.
        running: StillRuns,
    },
    /// A frame of the window took this long: the window stood frozen through it, and no step after it is driven, so a
    /// check whose frames freeze ends in these words instead of running past the time it is given.
    FrameStalled {
        /// How long the frame took.
        took: std::time::Duration,
    },
    /// The program has ended or never had a document.
    NotRunning,
    /// The picture of the view could not be drawn.
    Picture {
        /// The raster's refusal.
        refused: PictureRefused,
    },
    /// The setup reopened and changed holds another side margin than was typed, or another zero than was clicked.
    SetupNotChanged {
        /// The side margin it holds; `None` when no setup stands.
        side: Option<f64>,
        /// The zero it holds; `None` when no setup stands.
        zero: Option<qymcad_cam::ZeroAt>,
    },
    /// The setup was not made: a copy it is made of not brought in, or Enter made none.
    SetupNotMade {
        /// The last words the program told, a refusal among them.
        said: Option<String>,
    },
    /// The setup set down by a face with its X along an edge stands on another side, or its X runs another way.
    SetupNotSetDown {
        /// The way its X runs in the world; `None` when no setup stands on a face.
        x: Option<qymcad_math::Unit3>,
    },
    /// Another setup than the one meant takes new work.
    SetupNotActive {
        /// The place of the one that takes it among the setups, from 0; `None` when there is none.
        found: Option<usize>,
    },
    /// The copy an add-on brought in is of another size than the part meant: another part was brought in.
    CopyOfAnother {
        /// The size of the copy brought in; `None` when none is, or it holds no measure.
        size: Option<qymcad_math::Vec3>,
    },
    /// The operations of the plan are not in the order a carry asked.
    OrderNotCarried {
        /// The order before, by the raw ids.
        before: Vec<u64>,
        /// The order after the carry.
        carried: Vec<u64>,
    },
    /// The pockets of the plan do not clear as it was chosen in the box of one of them.
    NotCleared {
        /// How each pocket clears, in the order of the plan.
        found: Vec<qymcad_toolpath::ClearBy>,
    },
    /// The operations are not cooled as it was chosen on the bar of one of them.
    NotCooled {
        /// The coolant of each, in the order of the plan.
        found: Vec<qymcad_toolpath::Coolant>,
    },
    /// The spindle does not turn for the operations as it was chosen on the bar of one of them.
    NotTurned {
        /// The turn of each, in the order of the plan.
        found: Vec<qymcad_toolpath::SpindleTurn>,
    },
    /// The tools of the operations are not touched off as it was chosen in the box of one of them.
    NotTouchedOff {
        /// Where the tool of each is touched off, in the order of the plan.
        found: Vec<qymcad_cam::OpZero>,
    },
    /// No tick stands on the line of a row, left of it.
    NoTick {
        /// The line of the row.
        line: egui::Rect,
    },
    /// The paths of a setup did not go with its tick taken off the plan, or did not come back with it put on again.
    NotHidden {
        /// The pixels of the view drawn in the colour of a cut before, with the tick off and with it on again.
        cut: PathPixels,
    },
    /// The operations are not cut at the copies the pattern asked.
    NotCopied {
        /// Where each is cut, in the order of the plan.
        found: Vec<qymcad_cam::OpCopies>,
    },
    /// The folder the programs of a setup were written into holds another count of files than its operations.
    ProgramsWritten {
        /// The files in the folder.
        files: usize,
        /// The operations.
        operations: usize,
    },
    /// A simulation played to its end cuts nothing of the stock it began with.
    NothingCut {
        /// The volume of the stock at the start, mm^3.
        whole: f64,
        /// What is left of it at the end, mm^3.
        left: f64,
    },
    /// The setup holds no copy of the machine chosen on its bar.
    MachineNotKept {
        /// The kit it holds, as written for the report.
        kit: String,
    },
    /// The person's libraries hold another count of records than a copy and a delete made.
    OwnRecordsHeld {
        /// The records after the copy was written.
        copied: usize,
        /// The records after the copy was deleted and written.
        left: usize,
    },
    /// The table of tools of the Machining holds another count of tools than a step made.
    ToolsHeld {
        /// The tools it holds.
        count: usize,
    },
    /// The section an add-on keeps holds another count of side files or records than a step made.
    SectionHolds {
        /// The code of the section.
        code: String,
        /// The side files it holds.
        sides: u32,
        /// The records it holds, as its add-on counts them.
        records: u32,
    },
    /// A fixture a contract names is not built by the harness.
    NoSuchFixture {
        /// The fixture.
        fixture: FixtureRef,
    },
}

/// What kept the program from coming to rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillRuns {
    /// A job of the session: a rebuild, a file, a trial.
    Job,
    /// The tool in hand, waiting for the check or the preview of its draft.
    ToolChecking,
    /// The tool in hand, waiting for its Apply.
    ToolApplying,
    /// A job of the session and the tool in hand both.
    JobAndTool,
    /// The view turning to a face of the cube, home, a point looked at or the sheet of a sketch: a person waits for
    /// it to arrive before aiming at what it shows.
    ViewTurning,
    /// The sign of a rebuild that ended, held up so it does not blink: the panels are still dimmed or the view veiled.
    SignHeld,
    /// A list or a page still running on after the wheel: what stands on it is not where it will stop.
    WheelRunsOn,
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriverError::Start { failure } => write!(f, "the program did not start: {failure:?}"),
            DriverError::Settings { refused } => write!(f, "the settings of the home refused the change: {refused:?}"),
            DriverError::Folder { path, kind } => {
                write!(f, "the folder {} could not be written: {kind:?}", path.display())
            }
            DriverError::NoSuchWords { words } => write!(f, "no widget on screen shows {words:?}"),
            DriverError::StillShown { words } => write!(f, "a widget on screen shows {words:?} still"),
            DriverError::NoSuchCommand { command } => write!(f, "no command {command:?} to press"),
            DriverError::NoCommandFor { tool } => write!(f, "no command takes the tool {tool:?}"),
            DriverError::NotACode { code } => write!(f, "{code} is no code of an add-on"),
            DriverError::NoSuchToolCode { bench, tool } => write!(f, "no command of {bench} runs {tool}"),
            DriverError::NotTaken { tool } => write!(f, "the tool {tool:?} is not in hand after its command"),
            DriverError::NoSpec { tool } => write!(f, "the registry holds no spec of {tool:?}"),
            DriverError::LitOther { tool, expected, lit } => {
                write!(f, "the tool {tool:?} lit {lit} edges of the chain before Enter, not {expected}")
            }
            DriverError::StillInHand { tool, escapes } => {
                write!(f, "the tool {tool:?} is still in hand after {escapes} Esc")
            }
            DriverError::NoField { field } => write!(f, "the tool in hand shows no field {field:?}"),
            DriverError::NoPress { press } => write!(f, "the tool in hand has no button {press:?}"),
            DriverError::NotInView { aim } => write!(f, "the click {aim:?} lands outside the view"),
            DriverError::Hidden { aim, seen } => {
                write!(f, "the click {aim:?} lands behind the face the view shows at {seen:?}")
            }
            DriverError::Covered { aim } => write!(f, "the click {aim:?} lands on a box laid over the view"),
            DriverError::NoCubeFace { side } => write!(f, "the view cube has no place turning the view to {side:?}"),
            DriverError::NoOpenSketch => write!(f, "a point of the sheet was aimed at with no sketch open"),
            DriverError::NoSuchNode { kind } => write!(f, "no row of the tree shows a node {kind:?}"),
            DriverError::NodeNotMade { kind } => write!(f, "the step left no new node {kind:?} last in the history"),
            DriverError::PartNotLaid { now } => write!(f, "the copy laid stands at {now:?}"),
            DriverError::PartHeight { asked, variable, body } => {
                write!(f, "the part is to stand {asked} high: its variable comes to {variable:?}, its body to {body:?}")
            }
            DriverError::HolesOfParts { parts } => {
                write!(f, "the holes of two parts are operations of the parts {parts:?}, not one of each")
            }
            DriverError::CutDownTo { bottoms, asked } => {
                write!(f, "the contours of the plan go down to {bottoms:?}, not one to {asked}")
            }
            DriverError::NothingAsked => write!(f, "the program has no chooser waiting"),
            DriverError::SetupNotChanged { side, zero } => {
                write!(f, "the setup changed holds the side margin {side:?} and the zero {zero:?}")
            }
            DriverError::SetupNotMade { said } => write!(f, "the setup was not made; the program last said {said:?}"),
            DriverError::SetupNotSetDown { x } => write!(f, "the setup set down by an edge runs its X along {x:?}"),
            DriverError::SetupNotActive { found } => write!(f, "new work goes into the setup at {found:?}"),
            DriverError::CopyOfAnother { size } => write!(f, "the copy brought in is of another part: {size:?}"),
            DriverError::OwnRecordsHeld { copied, left } => {
                write!(f, "the person's libraries held {copied} records copied, {left} left after the delete")
            }
            DriverError::ToolsHeld { count } => write!(f, "the table of tools holds {count} tools"),
            DriverError::OrderNotCarried { before, carried } => {
                write!(f, "the order of the operations {before:?} carried as {carried:?}")
            }
            DriverError::NotCooled { found } => write!(f, "the operations are cooled by {found:?}"),
            DriverError::NotTouchedOff { found } => write!(f, "the tools are touched off at {found:?}"),
            DriverError::NotTurned { found } => write!(f, "the spindle turns for the operations {found:?}"),
            DriverError::NoTick { line } => write!(f, "no tick stands left of the row at {line:?}"),
            DriverError::NotHidden { cut } => write!(
                f,
                "the paths of the setup drawn in {} pixels, {} with its tick off, {} with it on again",
                cut.shown, cut.hidden, cut.back
            ),
            DriverError::NotCopied { found } => write!(f, "the operations are cut at {found:?}"),
            DriverError::NotCleared { found } => write!(f, "the pockets clear by {found:?}"),
            DriverError::ProgramsWritten { files, operations } => {
                write!(f, "{files} programs written of {operations} operations")
            }
            DriverError::NothingCut { whole, left } => {
                write!(f, "a simulation leaves {left} mm^3 of a stock of {whole} mm^3")
            }
            DriverError::MachineNotKept { kit } => write!(f, "the project keeps no copy of the machine chosen: {kit}"),
            DriverError::SectionHolds { code, sides, records } => {
                write!(f, "the section {code} holds {sides} side files and {records} records")
            }
            DriverError::StillBusy { frames, running } => {
                write!(f, "the program did not come to rest in {frames} frames: {running:?}")
            }
            DriverError::FrameStalled { took } => {
                write!(f, "a frame of the window took {took:?}: the window stood frozen, nothing after it is driven")
            }
            DriverError::NotRunning => write!(f, "the program is not running"),
            DriverError::Picture { refused } => write!(f, "the picture of the view was refused: {refused:?}"),
            DriverError::NoSuchFixture { fixture } => write!(f, "the harness builds no fixture {fixture:?}"),
        }
    }
}
