//! The commands of the Assembly: one row each, in the order of its bar - the datums, the components made, brought,
//! repeated and mirrored, the section, then the joints and mates. The one job owned here: the rows the bars, the
//! "More" list, the menus, the search, the keys and the help read. An alias is a row with a preset (the key J is the
//! joint taken with the rigid kind), never an exception list.
//!
//! The datums and the measure stand on the bar of an assembly as on the bar of a part, and their tools are the Part's:
//! these rows name those tools by their codes, as the registry holds them, and hold no code of the Part's crate. The
//! measure reads the faces, edges and vertices of every part in the world, between parts as within one.

use qymcad_phrase::{Key, key};
use qymcad_tool::{
    ActionCode, BarGroup, ChoiceKey, Code, CommandId, CommandPlace, CommandRow, IconId, IconRef, ModeIs, ModeKey,
    Needs, Preset, Runs, Shelf, ToolHead, ToolRun, WorkbenchId,
};

use crate::acts::Action;
use crate::all::{ground, group, joint, mirror, pattern, relation, section, tangent, width};
use crate::common::{KitFault, PART_BENCH, article, builtin, tool_id};
use qymcad_tool::kit;

/// The code of the Part's datum plane tool.
const DATUM_PLANE: &str = "datum-plane";
/// The code of the Part's datum point tool.
const DATUM_POINT: &str = "datum-point";
/// The code of the Part's datum axis tool.
const DATUM_AXIS: &str = "datum-axis";
/// The code of the Part's measure.
const MEASURE: &str = "measure";

/// A group of commands on the bar, under its caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// The datums and the components.
    Create,
    /// The joints and the mates.
    Joint,
}

impl Group {
    /// The group's code: the catalogue key of its caption, so the caption is found by the code it is stored under.
    fn code(self) -> &'static str {
        match self {
            Group::Create => "tb-group-create",
            Group::Joint => "tb-group-joint",
        }
    }
}

/// Whose tool a row takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    /// The Assembly's own.
    Assembly,
    /// The Part's (the datums, the measure).
    Part,
}

/// The modes a command takes its tool with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresetDecl {
    /// None: the tool's own defaults.
    Plain,
    /// The pattern laid along directions.
    Linear,
    /// The pattern laid about an axis.
    Circular,
    /// The joint of the rigid kind.
    Rigid,
}

/// What a row runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunDecl {
    /// An action of the workbench.
    Act(Action),
    /// A tool, with its preset.
    Tool(ToolDecl),
}

/// A tool a row takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ToolDecl {
    /// Whose tool it is.
    home: Home,
    /// Its code.
    tool: &'static str,
    /// The modes it is taken with.
    preset: PresetDecl,
}

/// One command as this crate writes it down; [`row`] turns it into the checked row.
struct RowDecl {
    /// Its code, the code of its action too.
    code: &'static str,
    /// Its name.
    name: Key,
    /// Its icon.
    icon: IconId,
    /// The line under its name.
    hint: Key,
    /// The path of its article.
    help: &'static str,
    /// Its group on the bar.
    group: Group,
    /// Its factory key, empty for none.
    key: &'static str,
    /// On the bar or found by the search only.
    shelf: Shelf,
    /// What it runs.
    runs: RunDecl,
}

/// A row that takes an Assembly tool with its defaults.
const fn own(tool: &'static str) -> RunDecl {
    RunDecl::Tool(ToolDecl { home: Home::Assembly, tool, preset: PresetDecl::Plain })
}

/// A row that takes a tool of the Part: a datum, the measure.
const fn part_tool(tool: &'static str) -> RunDecl {
    RunDecl::Tool(ToolDecl { home: Home::Part, tool, preset: PresetDecl::Plain })
}

/// A row that takes an Assembly tool with a preset.
const fn preset(tool: &'static str, preset: PresetDecl) -> RunDecl {
    RunDecl::Tool(ToolDecl { home: Home::Assembly, tool, preset })
}

/// The rows, in the order of the bar. One button for the joint, its kind chosen on its bar; the key J takes it rigid
/// through a row of the search of its own.
const ROWS: &[RowDecl] = &[
    RowDecl {
        code: "datum-plane",
        name: key!("cmdname-datum-plane"),
        icon: IconId::DatumPlane,
        hint: key!("g-datum-plane-hint"),
        help: "general/04-datums",
        group: Group::Create,
        key: "D",
        shelf: Shelf::Bar,
        runs: part_tool(DATUM_PLANE),
    },
    RowDecl {
        code: "datum-point",
        name: key!("cmdname-datum-point"),
        icon: IconId::DatumPoint,
        hint: key!("g-datum-point-hint"),
        help: "general/04-datums",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: part_tool(DATUM_POINT),
    },
    RowDecl {
        code: "datum-axis",
        name: key!("cmdname-datum-axis"),
        icon: IconId::DatumAxis,
        hint: key!("g-datum-axis-hint"),
        help: "general/04-datums",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: part_tool(DATUM_AXIS),
    },
    RowDecl {
        code: "new-part",
        name: key!("cmdname-new-part"),
        icon: IconId::AssemblyNewPart,
        hint: key!("tb-new-part-hint"),
        help: "assembly/01-components",
        group: Group::Create,
        key: "N",
        shelf: Shelf::Bar,
        runs: RunDecl::Act(Action::NewPart),
    },
    RowDecl {
        code: "new-subassembly",
        name: key!("cmdname-new-subassembly"),
        icon: IconId::AssemblyNewSubassembly,
        hint: key!("tb-new-subassembly-hint"),
        help: "assembly/01-components",
        group: Group::Create,
        key: "U",
        shelf: Shelf::Bar,
        runs: RunDecl::Act(Action::NewSubassembly),
    },
    RowDecl {
        code: "insert",
        name: key!("cmdname-insert-component"),
        icon: IconId::AssemblyInsertComponent,
        hint: key!("tb-insert-component-hint"),
        help: "assembly/01-components",
        group: Group::Create,
        key: "I",
        shelf: Shelf::Bar,
        runs: RunDecl::Act(Action::Insert),
    },
    RowDecl {
        code: "pattern-linear",
        name: key!("cmdname-comp-pattern-linear"),
        icon: IconId::AssemblyArrayLinear,
        hint: key!("tb-comp-lin-array-hint"),
        help: "assembly/04-arrays",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: preset(pattern::TOOL, PresetDecl::Linear),
    },
    RowDecl {
        code: "pattern-circular",
        name: key!("cmdname-comp-pattern-circular"),
        icon: IconId::AssemblyArrayCircular,
        hint: key!("tb-comp-circ-array-hint"),
        help: "assembly/04-arrays",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: preset(pattern::TOOL, PresetDecl::Circular),
    },
    RowDecl {
        code: "mirror",
        name: key!("cmdname-mirror-part"),
        icon: IconId::AssemblyMirror,
        hint: key!("tb-mirror-part-hint"),
        help: "assembly/04-arrays",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: own(mirror::TOOL),
    },
    RowDecl {
        code: "section",
        name: key!("cmdname-section"),
        icon: IconId::AssemblySection,
        hint: key!("tb-section-hint"),
        help: "general/09-viewport",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: own(section::TOOL),
    },
    RowDecl {
        code: MEASURE,
        name: key!("tool-measure"),
        icon: IconId::PartMeasure,
        hint: key!("tb-measure3d-hint"),
        help: "general/11-measure",
        group: Group::Create,
        key: "",
        shelf: Shelf::Bar,
        runs: part_tool(MEASURE),
    },
    RowDecl {
        code: "joint",
        name: key!("jt-joint-btn"),
        icon: IconId::AssemblyJoint,
        hint: key!("jt-joint-tip"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(joint::TOOL),
    },
    RowDecl {
        code: "rigid-joint",
        name: key!("cmdname-rigid-joint"),
        icon: IconId::AssemblyRigidJoint,
        hint: key!("jt-joint-tip"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "J",
        shelf: Shelf::SearchOnly,
        runs: preset(joint::TOOL, PresetDecl::Rigid),
    },
    RowDecl {
        code: "ground",
        name: key!("cmdname-ground"),
        icon: IconId::AssemblyGround,
        hint: key!("tb-ground-hint"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(ground::TOOL),
    },
    RowDecl {
        code: "group",
        name: key!("cmdname-group"),
        icon: IconId::AssemblyGroup,
        hint: key!("j-group-tip"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(group::TOOL),
    },
    RowDecl {
        code: "width",
        name: key!("cmdname-width"),
        icon: IconId::AssemblyWidth,
        hint: key!("j-width-tip"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(width::TOOL),
    },
    RowDecl {
        code: "tangent",
        name: key!("cmdname-tangent"),
        icon: IconId::AssemblyTangent,
        hint: key!("j-tangent-tip"),
        help: "assembly/02-joints",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(tangent::TOOL),
    },
    RowDecl {
        code: "relation",
        name: key!("cmdname-relation"),
        icon: IconId::AssemblyRelation,
        hint: key!("j-relation-tip"),
        help: "assembly/07-relations",
        group: Group::Joint,
        key: "",
        shelf: Shelf::Bar,
        runs: own(relation::TOOL),
    },
];

/// THE HEAD OF AN ASSEMBLY TOOL A ROW TAKES: the name, icon and article of the first command row that takes it, so a
/// button and the bar of the tool it takes cannot drift apart (the Sketch's `head`). A tool no row takes, or whose bar
/// names it otherwise than its button (the drag, the gizmo, the pattern of two rows), keeps a head of its own.
///
/// # Errors
///
/// [`KitFault::Row`] when no row takes `tool`; the article of the row is not one.
pub(crate) fn head_of(tool: &'static str) -> Result<ToolHead, KitFault> {
    let taken = |decl: &&RowDecl| matches!(decl.runs, RunDecl::Tool(ToolDecl { home: Home::Assembly, tool: own, .. }) if own == tool);
    let decl = ROWS.iter().find(taken).ok_or(KitFault::Row { tool })?;
    kit::head(decl.name, decl.icon, decl.help)
}

/// The checked rows of the Assembly, in the order of its bar.
pub(crate) fn rows(bench: &WorkbenchId) -> Result<Vec<CommandRow>, KitFault> {
    let part = WorkbenchId::new(PART_BENCH)?;
    let benches = Benches { own: bench, part: &part };
    ROWS.iter().map(|decl| row(&benches, decl)).collect()
}

/// The command of the Assembly by its code, for a button of a declared row.
pub(crate) fn command(bench: &WorkbenchId, code: &'static str) -> Result<CommandId, KitFault> {
    Ok(CommandId { bench: bench.clone(), command: Code::new(code)? })
}

/// The modes of a preset.
fn modes(preset: PresetDecl) -> Result<Option<Preset>, KitFault> {
    let mode = match preset {
        PresetDecl::Plain => return Ok(None),
        PresetDecl::Linear => {
            ModeIs { group: ModeKey::new(pattern::LAYOUT)?, choice: ChoiceKey::new(pattern::LINEAR)? }
        }
        PresetDecl::Circular => {
            ModeIs { group: ModeKey::new(pattern::LAYOUT)?, choice: ChoiceKey::new(pattern::CIRCULAR)? }
        }
        PresetDecl::Rigid => ModeIs { group: ModeKey::new(joint::KIND)?, choice: ChoiceKey::new(joint::RIGID)? },
    };
    Ok(Some(Preset { modes: vec![mode], switches: Vec::new() }))
}

/// The workbenches the tool of a row belongs to.
struct Benches<'a> {
    /// The Assembly.
    own: &'a WorkbenchId,
    /// The Part, whose datum tools the Assembly's bar takes.
    part: &'a WorkbenchId,
}

/// The checked row of a command. Every row needs an assembly worked in: outside one, its press is refused in words.
fn row(benches: &Benches<'_>, decl: &RowDecl) -> Result<CommandRow, KitFault> {
    let bench = benches.own;
    let action = kit::action(bench, decl.code)?;
    let key = kit::binding(decl.key)?;
    let places = match decl.shelf {
        Shelf::Bar => vec![CommandPlace::Toolbar],
        Shelf::SearchOnly => Vec::new(),
    };
    let runs = match decl.runs {
        RunDecl::Act(act) => Runs::Action(ActionCode::new(act.code())?),
        RunDecl::Tool(tool) => {
            let home = match tool.home {
                Home::Assembly => bench,
                Home::Part => benches.part,
            };
            Runs::Tool(ToolRun { tool: tool_id(home, tool.tool)?, preset: modes(tool.preset)? })
        }
    };
    Ok(CommandRow {
        id: command(bench, decl.code)?,
        name: builtin(decl.name),
        hint: builtin(decl.hint),
        icon: IconRef::Builtin(decl.icon),
        help: article(decl.help)?,
        action,
        key,
        group: Some(BarGroup::builtin(decl.group.code())?),
        shelf: decl.shelf,
        places,
        needs: Needs::InAssembly,
        runs,
        lit_by: qymcad_tool::LitBy::Tool,
    })
}
