//! The commands of the Part: one row each, in the order of its bar - a sketch and the datums, what is made from a
//! sketch, the primitives, the work on a body. The one job owned here: the rows the bars, the "More" list, the menus,
//! the search, the keys and the help read; every row takes a tool, and an alias is a row with a preset (Cut is Extrude
//! with the combine mode on cut, key Q), never an exception list. The keys of the one-shot buttons of the Part's tools
//! are rows too, one per button: U picks the contours again in whichever tool of a profile is in hand (extrude and
//! revolve alike), rebound and searched like any command.

use qymcad_phrase::{Key, key};
use qymcad_tool::{
    BarGroup, ChoiceKey, Code, CommandId, CommandPlace, CommandRow, IconId, IconRef, ItemGlyph, ModeIs, ModeKey, Needs,
    Preset, RowKind, Runs, Shelf, ToolHead, ToolRun, WorkbenchId,
};

use crate::common::{PartFault, article, builtin, tool_id};
use crate::{body, dress, profile};
use qymcad_tool::kit::{self, KitFault};

/// A group of commands on the bar, under its caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// A sketch and the datums.
    Create,
    /// What is made from a sketch.
    FromSketch,
    /// The primitives.
    Primitives,
    /// The work on a body.
    Body,
}

impl Group {
    /// The group's code: the catalogue key of its caption, so the caption is found by the code it is stored under.
    fn code(self) -> &'static str {
        match self {
            Group::Create => "tb-group-create",
            Group::FromSketch => "tb-group-sketch3d",
            Group::Primitives => "tb-group-prim",
            Group::Body => "tb-body",
        }
    }
}

/// Where a command is offered besides its shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaceDecl {
    /// The bar of the Part.
    Toolbar,
    /// The menu over a piece, in the view and on its row of the tree.
    BodyMenu,
    /// The menu of a sketch's row in the tree.
    SketchMenu,
    /// Nowhere besides the search and its key.
    Nowhere,
}

/// What a command needs to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NeedsDecl {
    /// A part worked in.
    InPart,
    /// Nothing: a datum is made in a part and in an assembly alike.
    Anything,
}

/// The modes a command takes its tool with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresetDecl {
    /// None: the tool's own defaults.
    Plain,
    /// The combine mode on cut.
    Cut,
}

/// How a command stands: its group, its shelf, where else it is offered, what it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look {
    group: Group,
    shelf: Shelf,
    place: PlaceDecl,
    needs: NeedsDecl,
}

/// A sketch on the bar.
const CREATE: Look =
    Look { group: Group::Create, shelf: Shelf::Bar, place: PlaceDecl::Toolbar, needs: NeedsDecl::InPart };
/// A datum on the bar.
const DATUM: Look =
    Look { group: Group::Create, shelf: Shelf::Bar, place: PlaceDecl::Toolbar, needs: NeedsDecl::Anything };
/// A shape made from a sketch, on the bar.
const FROM_SKETCH: Look =
    Look { group: Group::FromSketch, shelf: Shelf::Bar, place: PlaceDecl::Toolbar, needs: NeedsDecl::InPart };
/// A shape made from a sketch with no button of its own: the cut is the extrusion's button with its key.
const HIDDEN_FROM_SKETCH: Look =
    Look { group: Group::FromSketch, shelf: Shelf::SearchOnly, place: PlaceDecl::Nowhere, needs: NeedsDecl::InPart };
/// A primitive on the bar.
const PRIMITIVE: Look =
    Look { group: Group::Primitives, shelf: Shelf::Bar, place: PlaceDecl::Toolbar, needs: NeedsDecl::InPart };
/// The work on a body, on the bar.
const BODY: Look = Look { group: Group::Body, shelf: Shelf::Bar, place: PlaceDecl::Toolbar, needs: NeedsDecl::InPart };
/// A piece made a part: by the search and the menu over the body. A body selected before is taken at once; with none
/// the tool waits for a click on a piece, so the search lists it in any part.
const PIECE: Look =
    Look { group: Group::Body, shelf: Shelf::SearchOnly, place: PlaceDecl::BodyMenu, needs: NeedsDecl::InPart };

/// A sketch moved onto another plane: by the menu of its row and the search, as the released menu of a sketch's row
/// offered it.
const SEAT: Look =
    Look { group: Group::Create, shelf: Shelf::SearchOnly, place: PlaceDecl::SketchMenu, needs: NeedsDecl::InPart };

/// One command as this crate writes it down; [`row`] turns it into the checked row.
struct RowDecl {
    /// Its code, the code of its action too.
    code: &'static str,
    /// Its name.
    name: Key,
    /// The line under its name.
    hint: Key,
    /// Its icon: a theme's, or the glyph the released menu wore.
    icon: IconRef,
    /// The path of its article.
    help: &'static str,
    /// Its factory key, empty for none.
    key: &'static str,
    /// The code of the tool it takes.
    tool: &'static str,
    /// The modes it takes the tool with.
    preset: PresetDecl,
    /// How it stands.
    look: Look,
}

/// The rows, in the order of the bar. The six primitives share one article and keep a name each: the search would
/// show six rows reading "Primitives". The three datums share the article of the datums.
const ROWS: &[RowDecl] = &[
    RowDecl {
        code: "sketch",
        name: key!("cmdname-new-sketch"),
        hint: key!("g-sketch-pick-hint"),
        icon: IconRef::Builtin(IconId::SketchPickPlane),
        help: "sketch/index",
        key: "K",
        tool: profile::SKETCH,
        preset: PresetDecl::Plain,
        look: CREATE,
    },
    RowDecl {
        code: "move-sketch",
        name: key!("act-move-sketch"),
        hint: key!("tree-sketch-move-hint"),
        icon: IconRef::Glyph(ItemGlyph::Place),
        help: "sketch/index",
        key: "",
        tool: profile::SKETCH_SEAT,
        preset: PresetDecl::Plain,
        look: SEAT,
    },
    RowDecl {
        code: "shift-sketch",
        name: key!("act-shift-sketch"),
        hint: key!("tree-sketch-shift-hint"),
        icon: IconRef::Glyph(ItemGlyph::Move),
        help: "sketch/index",
        key: "",
        tool: profile::SKETCH_SHIFT,
        preset: PresetDecl::Plain,
        look: SEAT,
    },
    RowDecl {
        code: "datum-plane",
        name: key!("cmdname-datum-plane"),
        hint: key!("g-datum-plane-hint"),
        icon: IconRef::Builtin(IconId::DatumPlane),
        help: "general/04-datums",
        key: "D",
        tool: profile::DATUM_PLANE,
        preset: PresetDecl::Plain,
        look: DATUM,
    },
    RowDecl {
        code: "datum-point",
        name: key!("cmdname-datum-point"),
        hint: key!("g-datum-point-hint"),
        icon: IconRef::Builtin(IconId::DatumPoint),
        help: "general/04-datums",
        key: "",
        tool: profile::DATUM_POINT,
        preset: PresetDecl::Plain,
        look: DATUM,
    },
    RowDecl {
        code: "datum-axis",
        name: key!("cmdname-datum-axis"),
        hint: key!("g-datum-axis-hint"),
        icon: IconRef::Builtin(IconId::DatumAxis),
        help: "general/04-datums",
        key: "",
        tool: profile::DATUM_AXIS,
        preset: PresetDecl::Plain,
        look: DATUM,
    },
    RowDecl {
        code: "extrude",
        name: key!("cmd-extrude"),
        hint: key!("tb-extrude-hint"),
        icon: IconRef::Builtin(IconId::PartExtrude),
        help: "part/01-extrude",
        key: "E",
        tool: profile::EXTRUDE,
        preset: PresetDecl::Plain,
        look: FROM_SKETCH,
    },
    RowDecl {
        code: "cut",
        name: key!("cmd-cut"),
        hint: key!("tb-extrude-hint"),
        icon: IconRef::Builtin(IconId::PartCut),
        help: "part/01-extrude",
        key: "Q",
        tool: profile::EXTRUDE,
        preset: PresetDecl::Cut,
        look: HIDDEN_FROM_SKETCH,
    },
    RowDecl {
        code: "revolve",
        name: key!("cmd-revolve"),
        hint: key!("tb-revolve-hint"),
        icon: IconRef::Builtin(IconId::PartRevolve),
        help: "part/02-revolve",
        key: "R",
        tool: profile::REVOLVE,
        preset: PresetDecl::Plain,
        look: FROM_SKETCH,
    },
    RowDecl {
        code: "sweep",
        name: key!("cmd-sweep"),
        hint: key!("tb-sweep-hint"),
        icon: IconRef::Builtin(IconId::PartSweep),
        help: "part/03-sweep",
        key: "",
        tool: profile::SWEEP,
        preset: PresetDecl::Plain,
        look: FROM_SKETCH,
    },
    RowDecl {
        code: "loft",
        name: key!("cmd-loft"),
        hint: key!("tb-loft-hint"),
        icon: IconRef::Builtin(IconId::PartLoft),
        help: "part/04-loft",
        key: "",
        tool: profile::LOFT,
        preset: PresetDecl::Plain,
        look: FROM_SKETCH,
    },
    RowDecl {
        code: "box",
        name: key!("cmdname-box"),
        hint: key!("tb-box-hint"),
        icon: IconRef::Builtin(IconId::PartBox),
        help: "part/19-primitives",
        key: "B",
        tool: profile::BOX,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "cylinder",
        name: key!("cmdname-cylinder"),
        hint: key!("tb-cylinder-hint"),
        icon: IconRef::Builtin(IconId::PartCylinder),
        help: "part/19-primitives",
        key: "Y",
        tool: profile::CYLINDER,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "sphere",
        name: key!("cmdname-sphere"),
        hint: key!("tb-sphere-hint"),
        icon: IconRef::Builtin(IconId::PartSphere),
        help: "part/19-primitives",
        key: "",
        tool: profile::SPHERE,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "cone",
        name: key!("cmdname-cone"),
        hint: key!("tb-cone-hint"),
        icon: IconRef::Builtin(IconId::PartCone),
        help: "part/19-primitives",
        key: "",
        tool: profile::CONE,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "torus",
        name: key!("cmdname-torus"),
        hint: key!("tb-torus-hint"),
        icon: IconRef::Builtin(IconId::PartTorus),
        help: "part/19-primitives",
        key: "",
        tool: profile::TORUS,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "prism",
        name: key!("cmdname-prism"),
        hint: key!("tb-prism-hint"),
        icon: IconRef::Builtin(IconId::PartPrism),
        help: "part/19-primitives",
        key: "",
        tool: profile::PRISM,
        preset: PresetDecl::Plain,
        look: PRIMITIVE,
    },
    RowDecl {
        code: "fillet",
        name: key!("cmd-fillet"),
        hint: key!("tb-fillet-body-hint"),
        icon: IconRef::Builtin(IconId::PartFillet),
        help: "part/05-fillet",
        key: "F",
        tool: dress::FILLET,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "chamfer",
        name: key!("cmd-chamfer"),
        hint: key!("tb-chamfer-body-hint"),
        icon: IconRef::Builtin(IconId::PartChamfer),
        help: "part/06-chamfer",
        key: "C",
        tool: dress::CHAMFER,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "shell",
        name: key!("cmd-shell"),
        hint: key!("tb-shell-hint"),
        icon: IconRef::Builtin(IconId::PartShell),
        help: "part/07-shell",
        key: "H",
        tool: dress::SHELL,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "section",
        name: key!("cmdname-section"),
        hint: key!("tb-section-hint-bar"),
        icon: IconRef::Builtin(IconId::PartSection),
        help: "general/09-viewport",
        key: "",
        tool: body::SECTION,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "hole",
        name: key!("cmd-hole"),
        hint: key!("tb-hole-hint"),
        icon: IconRef::Builtin(IconId::PartHole),
        help: "part/08-hole",
        key: "O",
        tool: dress::HOLE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "draft",
        name: key!("cmd-draft"),
        hint: key!("tb-draft-hint"),
        icon: IconRef::Builtin(IconId::PartDraft),
        help: "part/09-draft",
        key: "",
        tool: dress::DRAFT,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "push-face",
        name: key!("feat-name-push-face"),
        hint: key!("tb-push-face-hint"),
        icon: IconRef::Builtin(IconId::PartPushFace),
        help: "part/11-push-face",
        key: "",
        tool: dress::PUSH_FACE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "remove-face",
        name: key!("feat-name-remove-face"),
        hint: key!("tb-remove-face-hint"),
        icon: IconRef::Builtin(IconId::PartRemoveFace),
        help: "part/12-remove-face",
        key: "",
        tool: dress::REMOVE_FACE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "thicken",
        name: key!("feat-name-thicken"),
        hint: key!("tb-thicken-hint"),
        icon: IconRef::Builtin(IconId::PartThicken),
        help: "part/15-thicken",
        key: "",
        tool: dress::THICKEN,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "face-copy",
        name: key!("feat-name-face-copy"),
        hint: key!("tb-face-copy-hint"),
        icon: IconRef::Builtin(IconId::PartFaceCopy),
        help: "part/20-face-copy",
        key: "",
        tool: dress::FACE_COPY,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "offset-surface",
        name: key!("feat-name-offset-surface"),
        hint: key!("tb-offset-surface-hint"),
        icon: IconRef::Builtin(IconId::PartOffsetSurface),
        help: "part/27-offset-surface",
        key: "",
        tool: dress::OFFSET_SURFACE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "surface-replace",
        name: key!("feat-name-surface-replace"),
        hint: key!("tb-surface-replace-hint"),
        icon: IconRef::Builtin(IconId::PartSurfaceReplace),
        help: "part/21-surface-replace",
        key: "",
        tool: dress::SURFACE_REPLACE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "patch",
        name: key!("feat-name-patch"),
        hint: key!("tb-patch-hint"),
        icon: IconRef::Builtin(IconId::PartPatch),
        help: "part/22-patch",
        key: "",
        tool: dress::PATCH,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "stitch",
        name: key!("feat-name-stitch"),
        hint: key!("tb-stitch-hint"),
        icon: IconRef::Builtin(IconId::PartStitch),
        help: "part/23-stitch",
        key: "",
        tool: dress::STITCH,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "trim",
        name: key!("feat-name-trim"),
        hint: key!("tb-trim-surface-hint"),
        icon: IconRef::Builtin(IconId::PartTrimSurface),
        help: "part/24-trim",
        key: "",
        tool: dress::TRIM,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "recognise",
        name: key!("f-recognise"),
        hint: key!("tb-recognise-hint"),
        icon: IconRef::Builtin(IconId::PartRecognise),
        help: "part/26-recognise",
        key: "",
        tool: dress::RECOGNISE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "split-body",
        name: key!("feat-name-split-body"),
        hint: key!("tb-split-body-hint"),
        icon: IconRef::Builtin(IconId::PartSplitBody),
        help: "part/13-split-body",
        key: "",
        tool: dress::SPLIT_BODY,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "measure",
        name: key!("tool-measure"),
        hint: key!("tb-measure3d-hint"),
        icon: IconRef::Builtin(IconId::PartMeasure),
        help: "general/11-measure",
        key: "I",
        tool: body::MEASURE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "split-face",
        name: key!("feat-name-split-face"),
        hint: key!("tb-split-face-hint"),
        icon: IconRef::Builtin(IconId::PartSplitFace),
        help: "part/14-split-face",
        key: "",
        tool: dress::SPLIT_FACE,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "thread",
        name: key!("cmd-thread"),
        hint: key!("tb-thread-hint"),
        icon: IconRef::Builtin(IconId::PartThread),
        help: "part/10-thread",
        key: "",
        tool: dress::THREAD,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "move-body",
        name: key!("tool-move"),
        hint: key!("tb-move-body-hint"),
        icon: IconRef::Builtin(IconId::PartMoveBody),
        help: "part/28-move-body",
        key: "",
        tool: body::GIZMO_STEP,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "boolean",
        name: key!("bool-bodies-btn"),
        hint: key!("tb-bool-bodies-hint"),
        icon: IconRef::Builtin(IconId::PartBooleanBodies),
        help: "part/25-boolean",
        key: "",
        tool: body::BOOLEAN,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "mirror",
        name: key!("cmd-mirror"),
        hint: key!("tb-mirror-body-hint"),
        icon: IconRef::Builtin(IconId::PartMirror),
        help: "part/16-mirror",
        key: "M",
        tool: body::MIRROR,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "array-linear",
        name: key!("cmd-linear-array"),
        hint: key!("tb-lin-array-body-hint"),
        icon: IconRef::Builtin(IconId::PartArrayLinear),
        help: "part/17-linear-array",
        key: "",
        tool: body::ARRAY_LINEAR,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "array-circular",
        name: key!("cmd-circular-array"),
        hint: key!("tb-circ-array-body-hint"),
        icon: IconRef::Builtin(IconId::PartArrayCircular),
        help: "part/18-circular-array",
        key: "",
        tool: body::ARRAY_CIRCULAR,
        preset: PresetDecl::Plain,
        look: BODY,
    },
    RowDecl {
        code: "piece-to-part",
        name: key!("act-piece-to-part"),
        hint: key!("act-piece-to-part"),
        icon: IconRef::Builtin(IconId::PartPieceToPart),
        help: "part/13-split-body",
        key: "",
        tool: body::PIECE_TO_PART,
        preset: PresetDecl::Plain,
        look: PIECE,
    },
];

/// THE HEAD OF A TOOL A ROW TAKES: the name, icon and article of the first command row that takes it, so a button and
/// the bar of the tool it takes cannot drift apart (the Sketch's `head`). A tool no row takes, or whose bar names it
/// otherwise than its button (the gizmo, the section, the primitives under one head), keeps a head of its own.
///
/// # Errors
///
/// [`KitFault::Row`] when no row takes `tool`; the article of the row is not one.
pub(crate) fn head_of(tool: &'static str) -> Result<ToolHead, KitFault> {
    let decl = ROWS.iter().find(|decl| decl.tool == tool).ok_or(KitFault::Row { tool })?;
    kit::head(decl.name, decl.icon.clone(), decl.help)
}

/// The rows of the Part's commands, the bar's: no key presses a button of a tool, the contours of a shape being clicked
/// in the view.
pub(crate) fn rows(bench: &WorkbenchId) -> Result<Vec<CommandRow>, PartFault> {
    ROWS.iter().map(|decl| row(bench, decl)).collect()
}

/// The checked row of a command.
fn row(bench: &WorkbenchId, decl: &RowDecl) -> Result<CommandRow, PartFault> {
    let action = kit::action(bench, decl.code)?;
    let key = kit::binding(decl.key)?;
    let preset = match decl.preset {
        PresetDecl::Plain => None,
        PresetDecl::Cut => Some(Preset {
            modes: vec![ModeIs { group: ModeKey::new(profile::COMBINE)?, choice: ChoiceKey::new(profile::CUT)? }],
            switches: Vec::new(),
        }),
    };
    let places = match decl.look.place {
        PlaceDecl::Toolbar => vec![CommandPlace::Toolbar],
        PlaceDecl::BodyMenu => vec![CommandPlace::PieceMenu],
        PlaceDecl::SketchMenu => vec![CommandPlace::TreeMenu(vec![RowKind::Sketch])],
        PlaceDecl::Nowhere => Vec::new(),
    };
    let needs = match decl.look.needs {
        NeedsDecl::InPart => Needs::InPart,
        NeedsDecl::Anything => Needs::Anything,
    };
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: Code::new(decl.code)? },
        name: builtin(decl.name),
        hint: builtin(decl.hint),
        icon: decl.icon.clone(),
        help: article(decl.help)?,
        action,
        key,
        group: Some(BarGroup::builtin(decl.look.group.code())?),
        shelf: decl.look.shelf,
        places,
        needs,
        runs: Runs::Tool(ToolRun { tool: tool_id(bench, decl.tool)?, preset }),
        lit_by: qymcad_tool::LitBy::Tool,
    })
}
