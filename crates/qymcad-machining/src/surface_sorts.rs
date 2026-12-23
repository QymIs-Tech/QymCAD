//! THE CUTS OVER A SURFACE AND WHAT EACH IS CALLED: roughing by layers, the waterline, parallel rows, a drawing
//! projected, the pencil. The one job owned here: the table of their words, codes and icons, so what names an operation
//! of the plan - its item, its row, its step, its command - reads one row of it.

use qymcad_cam::{CamTool, CurvesTaken, PartCopyId, SurfaceRecord, SurfaceWay};
use qymcad_phrase::{Key, key};
use qymcad_tool::IconId;
use qymcad_toolpath::CutterUse;

use crate::command::CommandHead;

/// The cuts over a surface: one to a way of the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurfaceSort {
    /// The stock taken off down to the part, layer by layer.
    Rough,
    /// The walls gone round, level by level.
    Waterline,
    /// Rows side by side over the part.
    Parallel,
    /// A drawing cut into the surface.
    Project,
    /// Along the inner corners.
    Pencil,
}

/// A step of undo of an operation of a sort: its code and its name.
#[derive(Clone, Copy)]
pub(crate) struct StepWords {
    /// The code.
    pub(crate) code: &'static str,
    /// The name.
    pub(crate) name: Key,
}

/// What an operation of a sort is called by, wherever it is named.
pub(crate) struct SurfaceWords {
    /// The head of its command: its code is the code of its tool.
    pub(crate) head: CommandHead,
    /// What its command does.
    pub(crate) hint: Key,
    /// What its slot asks for.
    pub(crate) ask: Key,
    /// The tag its item is named under.
    pub(crate) tag: &'static str,
    /// The beginning of the code of its row.
    pub(crate) row: &'static str,
    /// The name of its row until the person gives another.
    pub(crate) plan: Key,
    /// The step that adds one.
    pub(crate) add: StepWords,
    /// The step that changes one.
    pub(crate) change: StepWords,
}

const ROUGH: SurfaceWords = SurfaceWords {
    head: CommandHead {
        code: "rough-3d",
        word: key!("cam-rough-3d"),
        icon: IconId::MachiningRough3d,
        article: "machining/21-rough-3d",
    },
    hint: key!("cam-rough-3d-hint"),
    ask: key!("cam-surface-ask"),
    tag: "machining-rough-3d",
    row: "rough-3d-",
    plan: key!("cam-plan-rough-3d-row"),
    add: StepWords { code: "rough-3d", name: key!("cam-step-rough-3d") },
    change: StepWords { code: "rough-3d-change", name: key!("cam-step-rough-3d-change") },
};

const WATERLINE: SurfaceWords = SurfaceWords {
    head: CommandHead {
        code: "waterline",
        word: key!("cam-waterline"),
        icon: IconId::MachiningWaterline,
        article: "machining/22-waterline",
    },
    hint: key!("cam-waterline-hint"),
    ask: key!("cam-surface-ask"),
    tag: "machining-waterline",
    row: "waterline-",
    plan: key!("cam-plan-waterline-row"),
    add: StepWords { code: "waterline", name: key!("cam-step-waterline") },
    change: StepWords { code: "waterline-change", name: key!("cam-step-waterline-change") },
};

const PARALLEL: SurfaceWords = SurfaceWords {
    head: CommandHead {
        code: "parallel",
        word: key!("cam-parallel"),
        icon: IconId::MachiningParallel,
        article: "machining/23-parallel",
    },
    hint: key!("cam-parallel-hint"),
    ask: key!("cam-surface-ask"),
    tag: "machining-parallel",
    row: "parallel-",
    plan: key!("cam-plan-parallel-row"),
    add: StepWords { code: "parallel", name: key!("cam-step-parallel") },
    change: StepWords { code: "parallel-change", name: key!("cam-step-parallel-change") },
};

const PROJECT: SurfaceWords = SurfaceWords {
    head: CommandHead {
        code: "project",
        word: key!("cam-project"),
        icon: IconId::MachiningProject,
        article: "machining/24-project",
    },
    hint: key!("cam-project-hint"),
    ask: key!("cam-project-ask"),
    tag: "machining-project",
    row: "project-",
    plan: key!("cam-plan-project-row"),
    add: StepWords { code: "project", name: key!("cam-step-project") },
    change: StepWords { code: "project-change", name: key!("cam-step-project-change") },
};

const PENCIL: SurfaceWords = SurfaceWords {
    head: CommandHead {
        code: "pencil",
        word: key!("cam-pencil"),
        icon: IconId::MachiningPencil,
        article: "machining/25-pencil",
    },
    hint: key!("cam-pencil-hint"),
    ask: key!("cam-surface-ask"),
    tag: "machining-pencil",
    row: "pencil-",
    plan: key!("cam-plan-pencil-row"),
    add: StepWords { code: "pencil", name: key!("cam-step-pencil") },
    change: StepWords { code: "pencil-change", name: key!("cam-step-pencil-change") },
};

impl SurfaceSort {
    /// Every sort, in the order of the bar: the roughing first, the corners last, as they are cut.
    pub(crate) const ALL: [SurfaceSort; 5] =
        [SurfaceSort::Rough, SurfaceSort::Waterline, SurfaceSort::Parallel, SurfaceSort::Project, SurfaceSort::Pencil];

    /// The sort of a cut gone over by `way`.
    pub(crate) fn of(way: &SurfaceWay) -> SurfaceSort {
        match way {
            SurfaceWay::Rough(_) => SurfaceSort::Rough,
            SurfaceWay::Waterline(_) => SurfaceSort::Waterline,
            SurfaceWay::Parallel(_) => SurfaceSort::Parallel,
            SurfaceWay::Project(_) => SurfaceSort::Project,
            SurfaceWay::Pencil(_) => SurfaceSort::Pencil,
        }
    }

    /// The sort whose tool is of the code `code`.
    pub(crate) fn of_tool(code: &str) -> Option<SurfaceSort> {
        SurfaceSort::ALL.into_iter().find(|sort| sort.words().head.code == code)
    }

    /// What it is called by.
    pub(crate) const fn words(self) -> &'static SurfaceWords {
        match self {
            SurfaceSort::Rough => &ROUGH,
            SurfaceSort::Waterline => &WATERLINE,
            SurfaceSort::Parallel => &PARALLEL,
            SurfaceSort::Project => &PROJECT,
            SurfaceSort::Pencil => &PENCIL,
        }
    }

    /// Its fresh record over `on`, cut with `tool`.
    pub(crate) fn fresh(self, on: SurfaceOn, tool: &CamTool) -> SurfaceRecord {
        let SurfaceOn { parts, curves } = on;
        let way = match self {
            SurfaceSort::Rough => SurfaceWay::rough(tool),
            SurfaceSort::Waterline => SurfaceWay::waterline(tool),
            SurfaceSort::Parallel => SurfaceWay::parallel(),
            SurfaceSort::Project => SurfaceWay::project(curves.unwrap_or_else(CurvesTaken::blank)),
            SurfaceSort::Pencil => SurfaceWay::pencil(tool),
        };
        SurfaceRecord::of(parts, way)
    }

    /// The job it asks of its cutter ([`SurfaceWay::cutter_use`]).
    pub(crate) fn job(self) -> CutterUse {
        let nowhere = SurfaceOn { parts: Vec::new(), curves: None };
        self.fresh(nowhere, &self.fresh_tool()).way.cutter_use()
    }

    /// The cutter a fresh one cuts with: a flat end mill takes the stock off, a ball follows the surface, an engraver
    /// a drawing.
    pub(crate) fn fresh_tool(self) -> CamTool {
        match self {
            SurfaceSort::Rough => CamTool::fresh_end_mill(),
            SurfaceSort::Waterline | SurfaceSort::Parallel | SurfaceSort::Pencil => CamTool::fresh_ball(),
            SurfaceSort::Project => CamTool::fresh_engraver(),
        }
    }
}

/// What a cut over a surface is taken on.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceOn {
    /// The parts gone over.
    pub(crate) parts: Vec<PartCopyId>,
    /// The curves of a drawing projected.
    pub(crate) curves: Option<CurvesTaken>,
}
