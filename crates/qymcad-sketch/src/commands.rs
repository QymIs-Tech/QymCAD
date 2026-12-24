//! The command rows of the Sketch workbench, in the order of its bar: from drawing to constraining. The one job owned
//! here: each row says once what its button shows (name, hint, icon, group), the article F1 opens on it, its factory
//! key, and the tool it takes or the action it runs; the twelve constraint rows take the one constraint tool with a
//! preset each, and the copy and the cut to the clipboard and the insert of what it holds are taken from the Edit
//! menu. The head of every tool is read
//! from the row that takes it.
//!
//! The factory keys are the table of the sketch: S select, L line, R rectangle, C circle, A arc, P point, G polygon,
//! O slot, E ellipse, N spline, T text, D dimension, F corner fillet, K trim, M mirror, X construction.

use qymcad_phrase::{Key, MessageKey, key};
use qymcad_tool::{
    ActionCode, Binding, ChoiceKey, Code, CommandId, CommandPlace, CommandRow, IconId, IconRef, MenuPath, ModeIs,
    ModeKey, Needs, Preset, Runs, Shelf, ToolHead, ToolRun, WorkbenchId,
};

use crate::common::{named, tool_id};
use crate::names::{CONSTRAINT_MODE, ConstraintChoice, DIM_MODE, DimChoice, Group, SketchAction, SketchTool};
use qymcad_tool::kit::{self, KitFault};

/// What a row takes: a tool, the constraint tool with the choice it is preset to, the dimension tool preset to what it
/// measures, or an action of the workbench.
#[derive(Clone, Copy)]
enum RowRuns {
    /// A tool, taken with its defaults.
    Tool(SketchTool),
    /// An action of the workbench, named as the command is: no tool is held.
    Act(SketchAction),
    /// The constraint tool, preset to one constraint.
    Constrain(ConstraintChoice),
    /// The dimension tool, preset to what it measures: offered over a curve of the sketch and by the search, not on
    /// the bar, which has the dimension tool itself.
    Measure(DimChoice),
    /// A tool taken from the Edit menu of the window and by the search, not from the bar: the copy and the cut of
    /// geometry to the clipboard and the insert of what it holds.
    FromMenu(SketchTool),
}

/// What the button of a row shows and the article F1 opens on it.
#[derive(Clone, Copy)]
struct Shown {
    /// Its name.
    name: Key,
    /// The line under its name.
    hint: Key,
    /// Its icon.
    icon: IconId,
    /// The path of its article.
    article: &'static str,
}

/// One row as declared.
#[derive(Clone, Copy)]
struct RowDecl {
    /// The code of the command, and of the action its keys run.
    command: &'static str,
    /// What it takes.
    runs: RowRuns,
    /// What its button shows.
    shown: Shown,
    /// Its factory key, when it has one.
    key: Option<&'static str>,
    /// The group it stands in.
    group: Group,
}

/// The row of a tool taken with its defaults.
const fn tool(
    command: &'static str,
    tool: SketchTool,
    shown: Shown,
    key: Option<&'static str>,
    group: Group,
) -> RowDecl {
    RowDecl { command, runs: RowRuns::Tool(tool), shown, key, group }
}

/// The row of a constraint: the constraint tool preset to `choice`, under the constraints' group, with no factory
/// key; every constraint shares the article of the constraints.
const fn constraint(command: &'static str, choice: ConstraintChoice, name: Key, icon: IconId) -> RowDecl {
    RowDecl {
        command,
        runs: RowRuns::Constrain(choice),
        shown: Shown { name, hint: name, icon, article: CONSTRAIN.article },
        key: None,
        group: Group::Constraints,
    }
}

/// The row of an action of the workbench.
const fn act(
    command: &'static str,
    action: SketchAction,
    shown: Shown,
    key: Option<&'static str>,
    group: Group,
) -> RowDecl {
    RowDecl { command, runs: RowRuns::Act(action), shown, key, group }
}

/// The row of the dimension tool preset to measure `choice`, under the dimensions' group, with no factory key; it
/// shares the article of the dimensions.
const fn measure(command: &'static str, choice: DimChoice, name: Key, icon: IconId) -> RowDecl {
    RowDecl {
        command,
        runs: RowRuns::Measure(choice),
        shown: Shown { name, hint: name, icon, article: "sketch/11-dimensions" },
        key: None,
        group: Group::Dims,
    }
}

/// The hint of a constraint row that has one of its own.
const fn hinted(decl: RowDecl, hint: Key) -> RowDecl {
    RowDecl { shown: Shown { hint, ..decl.shown }, ..decl }
}

/// What the head of the constraint tool shows: the twelve constraint rows take it, none of them names it.
const CONSTRAIN: Shown = Shown {
    name: key!("sk-constraint"),
    hint: key!("sk-constraint"),
    icon: IconId::ConstraintCoincident,
    article: "sketch/17-constraints",
};

/// The rows, in the order of the bar: the arrow, 32 tools, the insert, the copy and the cut of the Edit menu, the 2
/// measures of the dimension tool and the 12 constraints.
const ROWS: [RowDecl; 50] = [
    act(
        "select",
        SketchAction::Select,
        Shown {
            name: key!("tool-select"),
            hint: key!("tb-select-hint"),
            icon: IconId::SketchSelect,
            article: "sketch/24-select",
        },
        Some("S"),
        Group::Create,
    ),
    tool(
        "point",
        SketchTool::Point,
        Shown {
            name: key!("tool-point"),
            hint: key!("tb-point-hint"),
            icon: IconId::SketchPoint,
            article: "sketch/05-point",
        },
        Some("P"),
        Group::Create,
    ),
    tool(
        "line",
        SketchTool::Line,
        Shown {
            name: key!("tool-line"),
            hint: key!("tb-line-hint"),
            icon: IconId::SketchLine,
            article: "sketch/01-line",
        },
        Some("L"),
        Group::Create,
    ),
    tool(
        "rect",
        SketchTool::Rect,
        Shown {
            name: key!("tool-rect"),
            hint: key!("tb-rect-hint"),
            icon: IconId::SketchRect,
            article: "sketch/02-rect",
        },
        Some("R"),
        Group::Create,
    ),
    tool(
        "circle",
        SketchTool::Circle,
        Shown {
            name: key!("tool-circle"),
            hint: key!("tb-circle-hint"),
            icon: IconId::SketchCircle,
            article: "sketch/03-circle",
        },
        Some("C"),
        Group::Create,
    ),
    tool(
        "arc",
        SketchTool::Arc,
        Shown { name: key!("tool-arc"), hint: key!("tb-arc-hint"), icon: IconId::SketchArc, article: "sketch/04-arc" },
        Some("A"),
        Group::Create,
    ),
    tool(
        "polygon",
        SketchTool::Polygon,
        Shown {
            name: key!("tool-polygon"),
            hint: key!("tb-polygon-hint"),
            icon: IconId::SketchPolygon,
            article: "sketch/06-polygon",
        },
        Some("G"),
        Group::Create,
    ),
    tool(
        "slot",
        SketchTool::Slot,
        Shown {
            name: key!("tool-slot"),
            hint: key!("tb-slot-hint"),
            icon: IconId::SketchSlot,
            article: "sketch/07-slot",
        },
        Some("O"),
        Group::Create,
    ),
    tool(
        "ellipse",
        SketchTool::Ellipse,
        Shown {
            name: key!("sk-ellipse"),
            hint: key!("tb-ellipse-hint"),
            icon: IconId::SketchEllipse,
            article: "sketch/08-ellipse",
        },
        Some("E"),
        Group::Create,
    ),
    tool(
        "spline",
        SketchTool::Spline,
        Shown {
            name: key!("sk-spline"),
            hint: key!("tb-spline-hint"),
            icon: IconId::SketchSpline,
            article: "sketch/09-spline",
        },
        Some("N"),
        Group::Create,
    ),
    tool(
        "text",
        SketchTool::Text,
        Shown {
            name: key!("tool-text"),
            hint: key!("tb-text-hint"),
            icon: IconId::SketchText,
            article: "sketch/10-text",
        },
        Some("T"),
        Group::Create,
    ),
    act(
        "construction",
        SketchAction::Construction,
        Shown {
            name: key!("tool-construction"),
            hint: key!("tb-construction-hint"),
            icon: IconId::SketchConstruction,
            article: "sketch/23-construction",
        },
        Some("X"),
        Group::Kind,
    ),
    tool(
        "delete",
        SketchTool::Delete,
        Shown {
            name: key!("sk-delete"),
            hint: key!("tb-delete-hint"),
            icon: IconId::SketchDelete,
            article: "sketch/18-delete",
        },
        None,
        Group::Edit,
    ),
    tool(
        "mirror",
        SketchTool::Mirror,
        Shown {
            name: key!("tool-mirror"),
            hint: key!("tb-mirror-sketch-hint"),
            icon: IconId::SketchMirror,
            article: "sketch/19-mirror",
        },
        Some("M"),
        Group::Edit,
    ),
    tool(
        "pattern-linear",
        SketchTool::PatternLinear,
        Shown {
            name: key!("cmdname-sk-pattern-linear"),
            hint: key!("tb-lin-array-hint"),
            icon: IconId::SketchArrayLinear,
            article: "sketch/22-array",
        },
        None,
        Group::Edit,
    ),
    tool(
        "pattern-circular",
        SketchTool::PatternCircular,
        Shown {
            name: key!("cmdname-sk-pattern-circular"),
            hint: key!("tb-circ-array-hint"),
            icon: IconId::SketchArrayCircular,
            article: "sketch/22-array",
        },
        None,
        Group::Edit,
    ),
    tool(
        "pattern-path",
        SketchTool::PatternPath,
        Shown {
            name: key!("cmdname-sk-pattern-path"),
            hint: key!("tb-path-array-hint"),
            icon: IconId::SketchArrayPath,
            article: "sketch/22-array",
        },
        None,
        Group::Edit,
    ),
    tool(
        "project",
        SketchTool::Project,
        Shown {
            name: key!("tool-project-body"),
            hint: key!("tb-project-body-hint"),
            icon: IconId::SketchProject,
            article: "sketch/15-project",
        },
        None,
        Group::Edit,
    ),
    tool(
        "corner",
        SketchTool::Corner,
        Shown {
            name: key!("tool-fillet"),
            hint: key!("tb-fillet-sketch-hint"),
            icon: IconId::SketchFillet,
            article: "sketch/16-corner",
        },
        Some("F"),
        Group::Edit,
    ),
    tool(
        "corner-chamfer",
        SketchTool::CornerChamfer,
        Shown {
            name: key!("cmdname-corner-chamfer"),
            hint: key!("tb-chamfer-sketch-hint"),
            icon: IconId::SketchChamfer,
            article: "sketch/16-corner",
        },
        None,
        Group::Edit,
    ),
    tool(
        "offset",
        SketchTool::Offset,
        Shown {
            name: key!("tool-offset"),
            hint: key!("tb-offset-hint"),
            icon: IconId::SketchOffset,
            article: "sketch/20-offset",
        },
        None,
        Group::Edit,
    ),
    tool(
        "move",
        SketchTool::Move,
        Shown {
            name: key!("cmdname-sk-move"),
            hint: key!("tb-move-hint"),
            icon: IconId::SketchMove,
            article: "sketch/21-move-copy-rotate",
        },
        None,
        Group::Edit,
    ),
    tool(
        "copy",
        SketchTool::Copy,
        Shown {
            name: key!("cmdname-sk-copy"),
            hint: key!("tb-copy-hint"),
            icon: IconId::SketchCopy,
            article: "sketch/21-move-copy-rotate",
        },
        None,
        Group::Edit,
    ),
    tool(
        "rotate",
        SketchTool::Rotate,
        Shown {
            name: key!("cmdname-sk-rotate"),
            hint: key!("tb-rotate-hint"),
            icon: IconId::SketchRotate,
            article: "sketch/21-move-copy-rotate",
        },
        None,
        Group::Edit,
    ),
    tool(
        "scale",
        SketchTool::Scale,
        Shown {
            name: key!("cmdname-sk-scale"),
            hint: key!("tb-scale-hint"),
            icon: IconId::SketchScale,
            article: "sketch/21-move-copy-rotate",
        },
        None,
        Group::Edit,
    ),
    // the second way of construction, as released: the curves clicked one by one turned into construction aids or
    // back; the button and its key X turn what is selected, or with nothing selected switch what is drawn next
    RowDecl {
        command: "construction-pick",
        runs: RowRuns::FromMenu(SketchTool::Construction),
        shown: Shown {
            name: key!("tool-construction-pick"),
            hint: key!("tb-construction-pick-hint"),
            icon: IconId::SketchConstructionPick,
            article: "sketch/23-construction",
        },
        key: None,
        group: Group::Kind,
    },
    // the key of the insert is the window's own chord (Ctrl+V), shared with the paste of the tree, not a key of the
    // sketch's table
    RowDecl {
        command: "paste",
        runs: RowRuns::FromMenu(SketchTool::Paste),
        shown: Shown {
            name: key!("win-insert"),
            hint: key!("g-insert-click"),
            icon: IconId::SketchPaste,
            article: "sketch/21-move-copy-rotate",
        },
        key: None,
        group: Group::Edit,
    },
    // the keys of the copy and the cut are the window's own chords (Ctrl+C, Ctrl+X), shared with the tree
    RowDecl {
        command: "clip-copy",
        runs: RowRuns::FromMenu(SketchTool::ClipCopy),
        shown: Shown {
            name: key!("cmdname-sk-clip-copy"),
            hint: key!("g-copy-base-point"),
            icon: IconId::SketchClipCopy,
            article: "sketch/21-move-copy-rotate",
        },
        key: None,
        group: Group::Edit,
    },
    RowDecl {
        command: "clip-cut",
        runs: RowRuns::FromMenu(SketchTool::ClipCut),
        shown: Shown {
            name: key!("menu-cut"),
            hint: key!("g-cut-base-point"),
            icon: IconId::SketchClipCut,
            article: "sketch/21-move-copy-rotate",
        },
        key: None,
        group: Group::Edit,
    },
    tool(
        "trim",
        SketchTool::Trim,
        Shown {
            name: key!("tool-trim"),
            hint: key!("tb-trim-hint"),
            icon: IconId::SketchTrim,
            article: "sketch/12-trim",
        },
        Some("K"),
        Group::Edit,
    ),
    tool(
        "extend",
        SketchTool::Extend,
        Shown {
            name: key!("tool-extend"),
            hint: key!("tb-extend-hint"),
            icon: IconId::SketchExtend,
            article: "sketch/13-extend",
        },
        None,
        Group::Edit,
    ),
    tool(
        "break",
        SketchTool::Break,
        Shown {
            name: key!("tool-break"),
            hint: key!("tb-break-hint"),
            icon: IconId::SketchBreak,
            article: "sketch/14-break",
        },
        None,
        Group::Edit,
    ),
    tool(
        "dim",
        SketchTool::Dim,
        Shown {
            name: key!("tool-dim"),
            hint: key!("tb-dim-hint"),
            icon: IconId::SketchDimLinear,
            article: "sketch/11-dimensions",
        },
        Some("D"),
        Group::Dims,
    ),
    tool(
        "dim-angle",
        SketchTool::DimAngle,
        Shown {
            name: key!("cmdname-dim-angle"),
            hint: key!("tb-dim-angle-hint"),
            icon: IconId::SketchDimAngle,
            article: "sketch/11-dimensions",
        },
        None,
        Group::Dims,
    ),
    tool(
        "dim-radius",
        SketchTool::DimRadius,
        Shown {
            name: key!("cmdname-dim-radius"),
            hint: key!("tb-dim-radius-hint"),
            icon: IconId::SketchDimRadius,
            article: "sketch/11-dimensions",
        },
        None,
        Group::Dims,
    ),
    measure("dim-arc-length", DimChoice::ArcLength, key!("sk-arc-length-dim"), IconId::SketchDimArcLength),
    measure("dim-edge-distance", DimChoice::EdgeDistance, key!("sk-tangent-dim"), IconId::SketchDimEdgeDistance),
    tool(
        "measure",
        SketchTool::Measure,
        Shown {
            name: key!("tool-measure"),
            hint: key!("tb-measure-hint"),
            icon: IconId::SketchMeasure,
            article: "general/11-measure",
        },
        None,
        Group::Dims,
    ),
    hinted(
        constraint(
            "con-coincident",
            ConstraintChoice::Coincident,
            key!("con-coincident"),
            IconId::ConstraintCoincident,
        ),
        key!("con-coincident-hint"),
    ),
    hinted(
        constraint(
            "con-horizontal",
            ConstraintChoice::Horizontal,
            key!("con-horizontal"),
            IconId::ConstraintHorizontal,
        ),
        key!("con-horizontal-hint"),
    ),
    hinted(
        constraint("con-vertical", ConstraintChoice::Vertical, key!("con-vertical"), IconId::ConstraintVertical),
        key!("con-vertical-hint"),
    ),
    hinted(
        constraint("con-parallel", ConstraintChoice::Parallel, key!("con-parallel"), IconId::ConstraintParallel),
        key!("con-parallel-hint"),
    ),
    hinted(
        constraint(
            "con-perpendicular",
            ConstraintChoice::Perpendicular,
            key!("con-perpendicular"),
            IconId::ConstraintPerpendicular,
        ),
        key!("con-perpendicular-hint"),
    ),
    hinted(
        constraint("con-equal", ConstraintChoice::Equal, key!("con-equal"), IconId::ConstraintEqual),
        key!("con-equal-hint"),
    ),
    hinted(
        constraint("con-collinear", ConstraintChoice::Collinear, key!("con-collinear"), IconId::ConstraintCollinear),
        key!("con-collinear-hint"),
    ),
    hinted(
        constraint(
            "con-concentric",
            ConstraintChoice::Concentric,
            key!("con-concentric"),
            IconId::ConstraintConcentric,
        ),
        key!("con-concentric-hint"),
    ),
    hinted(
        constraint("con-tangent", ConstraintChoice::Tangent, key!("con-tangent"), IconId::ConstraintTangent),
        key!("con-tangent-hint"),
    ),
    hinted(
        constraint("con-symmetric", ConstraintChoice::Symmetric, key!("con-symmetric"), IconId::ConstraintSymmetric),
        key!("con-symmetric-hint"),
    ),
    hinted(
        constraint("con-midpoint", ConstraintChoice::Midpoint, key!("con-midpoint"), IconId::ConstraintMidpoint),
        key!("con-midpoint-hint"),
    ),
    hinted(constraint("con-fix", ConstraintChoice::Fix, key!("con-fix"), IconId::ConstraintLock), key!("con-fix-hint")),
];

/// The head of a tool: the name, icon and article of the command row that takes it - for the arrow, the row of the
/// action it stands for - so a button and the bar of the tool it takes cannot drift apart. The constraint tool, taken
/// by twelve rows with a preset each, has a head of its own.
///
/// # Errors
///
/// [`KitFault::Row`] when no row takes `tool`; the article of the row is not one.
pub(crate) fn head(tool: SketchTool) -> Result<ToolHead, KitFault> {
    let shown = if tool == SketchTool::Constrain {
        CONSTRAIN
    } else {
        // the row that takes the tool first; an action of the same code (construction pressed with nothing
        // selected) only for a tool no row takes
        let takes = |decl: &RowDecl| match decl.runs {
            RowRuns::Tool(taken) | RowRuns::FromMenu(taken) => taken == tool,
            RowRuns::Act(_) | RowRuns::Constrain(_) | RowRuns::Measure(_) => false,
        };
        let acts = |decl: &RowDecl| matches!(decl.runs, RowRuns::Act(action) if action.code() == tool.code());
        ROWS.iter()
            .find(|decl| takes(decl))
            .or_else(|| ROWS.iter().find(|decl| acts(decl)))
            .map(|decl| decl.shown)
            .ok_or(KitFault::Row { tool: tool.code() })?
    };
    kit::head(shown.name, shown.icon, shown.article)
}

/// Every command row of the workbench, in the order of its bar.
///
/// # Errors
///
/// The first name of the table that is no code, article, action or key.
pub(crate) fn rows(bench: &WorkbenchId) -> Result<Vec<CommandRow>, KitFault> {
    ROWS.iter().map(|decl| row(bench, decl)).collect()
}

/// One row of the table.
fn row(bench: &WorkbenchId, decl: &RowDecl) -> Result<CommandRow, KitFault> {
    let article = kit::article(decl.shown.article)?;
    let action = kit::action(bench, decl.command)?;
    let key = match decl.key {
        Some(text) => kit::binding(text)?,
        None => Binding::Unbound,
    };
    let group = qymcad_tool::BarGroup::of(decl.group.code(), decl.group.caption()).map_err(KitFault::from)?;
    let runs = match decl.runs {
        RowRuns::Tool(tool) | RowRuns::FromMenu(tool) => Runs::Tool(ToolRun { tool: tool_id(tool)?, preset: None }),
        RowRuns::Constrain(choice) => Runs::Tool(ToolRun {
            tool: tool_id(SketchTool::Constrain)?,
            preset: Some(mode_preset(ModeSet { group: CONSTRAINT_MODE, choice: choice.code() })?),
        }),
        RowRuns::Act(action) => Runs::Action(named(action.code(), ActionCode::new)?),
        RowRuns::Measure(choice) => Runs::Tool(ToolRun {
            tool: tool_id(SketchTool::Dim)?,
            preset: Some(mode_preset(ModeSet { group: DIM_MODE, choice: choice.code() })?),
        }),
    };
    // the button of construction stands lit while what is drawn next is construction; the arrow while nothing is in
    // hand, as the released bar lit Select once a tool was put down
    let lit_by = match decl.runs {
        RowRuns::Act(SketchAction::Construction) => {
            qymcad_tool::LitBy::Switch(crate::common::path_switch(crate::common::CONSTRUCTION)?)
        }
        RowRuns::Act(SketchAction::Select) => qymcad_tool::LitBy::EmptyHand,
        RowRuns::Tool(_) | RowRuns::FromMenu(_) | RowRuns::Constrain(_) | RowRuns::Measure(_) => {
            qymcad_tool::LitBy::Tool
        }
    };
    let (shelf, places) = match decl.runs {
        RowRuns::Tool(_) | RowRuns::Act(_) | RowRuns::Constrain(_) => (Shelf::Bar, vec![CommandPlace::Toolbar]),
        // offered by the menu of the view over what is selected ([`crate::menu`]) and by the search
        RowRuns::Measure(_) => (Shelf::SearchOnly, Vec::new()),
        RowRuns::FromMenu(_) => {
            let edit = MenuPath { path: vec![MessageKey::Builtin(key!("menu-edit"))] };
            (Shelf::SearchOnly, vec![CommandPlace::Menu(edit)])
        }
    };
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: named(decl.command, Code::new)? },
        name: MessageKey::Builtin(decl.shown.name),
        hint: MessageKey::Builtin(decl.shown.hint),
        icon: IconRef::Builtin(decl.shown.icon),
        help: article,
        action,
        key,
        group: Some(group),
        shelf,
        places,
        needs: Needs::SketchOpen,
        runs,
        lit_by,
    })
}

/// A mode group of a tool and the choice it is set to, by their codes.
#[derive(Clone, Copy)]
struct ModeSet {
    /// The code of the mode group.
    group: &'static str,
    /// The code of the choice.
    choice: &'static str,
}

/// The preset of a row that takes a tool with a mode group set (`set`): a constraint row, a row of the dimension
/// tool.
fn mode_preset(set: ModeSet) -> Result<Preset, KitFault> {
    let group = named(set.group, ModeKey::new)?;
    let choice = named(set.choice, ChoiceKey::new)?;
    Ok(Preset { modes: vec![ModeIs { group, choice }], switches: Vec::new() })
}
