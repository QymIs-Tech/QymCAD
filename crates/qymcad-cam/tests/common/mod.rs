//! What the checks of the section share: parts brought in and set up, the rows of the plan put on them, and the text of
//! a section written now, written again as an older version wrote it.

use std::sync::Arc;

use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, CamTool, ContourRecord, CopyHeld, CopyPick, CopyTaken, CurveRun, CurvesFrom,
    CurvesTaken, FlatTaken, ImportAsk, KitAsk, KitBytes, KitCopy, KitHome, KitPart, Made, OperationDraft, OperationId,
    OperationInput, OperationKind, OperationParts, PartCopyId, PartSource, PathOf, RecordOp, ResourceText,
    SECTION_VERSION, Setup, SetupAsk, SetupId, SetupKit, SetupLaid, SetupSide, ShapeSource, TablePlace, apply,
    kit_name, operation_path, read_section, write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name, NameId, SectionChange, SideFile, SidePut};
use qymcad_home::ResourceId;
use qymcad_math::{Bits128, Box3, Frame3, Placement, Point2, Point3, Span3, Vec3, tol};
use qymcad_toolpath::{Coolant, RunKind};

/// The text `text` of a section written now with every field of `fields` taken out wherever it stands (a field that
/// opens a bracket taken out to its closing line) and the version `version` written in place of this one's.
#[must_use]
pub(crate) fn as_version(text: &str, fields: &[&str], version: u32) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skipping: Option<usize> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        if let Some(depth) = skipping {
            let trimmed = line.trim_start();
            if indent == depth && [')', ']', '}'].iter().any(|close| trimmed.starts_with(*close)) {
                skipping = None;
            }
            continue;
        }
        let trimmed = line.trim_start();
        let Some(field) = fields.iter().find(|field| trimmed.starts_with(&format!("{field}:"))) else {
            out.push(line);
            continue;
        };
        let rest = trimmed.trim_start_matches(&format!("{field}:")).trim();
        if rest.ends_with('(') || rest.ends_with('[') || rest.ends_with('{') {
            skipping = Some(indent);
        }
    }
    out.join("\n").replacen(&format!("version: {SECTION_VERSION}"), &format!("version: {version}"), 1)
}

/// A section with parts brought in, and their ids in the order brought.
pub(crate) struct Brought {
    /// The section.
    pub(crate) section: CamSection,
    /// The parts brought in.
    pub(crate) parts: Vec<PartCopyId>,
}

/// A section of `extents.len()` parts brought in, each reaching as its box.
pub(crate) fn brought(extents: &[Span3]) -> Brought {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let bodies = extents
        .iter()
        .map(|extent| {
            bring_of(
                PartSource {
                    component,
                    shape: ShapeSource::Body(BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } }),
                },
                *extent,
            )
        })
        .collect();
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies })).expect("brought in");
    let Made::Parts(parts) = applied.made else { panic!("parts brought in") };
    Brought { section: applied.section, parts }
}

/// The body of `source` brought in, reaching as `extent`, its copy one byte.
pub(crate) fn bring_of(source: PartSource, extent: Span3) -> Bring {
    Bring {
        source,
        name: Name::Given(String::from("Part")),
        recipe: Bits128::of(1),
        copy: CopyHeld::Taken(Arc::from(vec![1u8])),
        placed: Placement::IDENTITY,
        extent,
        outline: extent.corners()[..4].iter().map(|corner| corner.flat()).collect(),
    }
}

/// The box of the world the stock of `laid` stands in.
pub(crate) fn stock_of(laid: SetupLaid) -> Span3 {
    let Box3::Spanned(stock) = Box3::Spanned(laid.block).placed(laid.frame) else { panic!("a stock of no size") };
    stock
}

/// The setup whose stock fills the box `stock` of the world, its axes those of `frame`, its zero where `frame` stands.
pub(crate) fn laid_over(stock: Span3, frame: Placement) -> SetupLaid {
    let Box3::Spanned(block) = Box3::Spanned(stock).placed(frame.inverse()) else { panic!("a stock of no size") };
    SetupLaid { block, zero: frame.point(Point3::ORIGIN), frame, place: TablePlace::default() }
}

/// The bytes of a machine and of its controller told apart by `mark`.
pub(crate) fn kit_of(mark: u8) -> KitBytes {
    let text = |id: &'static str, bytes: String| ResourceText {
        id: ResourceId::declared(id),
        bytes: Arc::from(bytes.as_bytes()),
    };
    KitBytes {
        machine: text("my-router", format!("machine {mark}")),
        controller: text("grbl", format!("controller {mark}")),
    }
}

/// A section whose setup keeps a machine of its own, and the change that writes it with its side files.
pub(crate) struct OwnKit {
    /// The section.
    pub(crate) section: CamSection,
    /// The change.
    pub(crate) change: SectionChange,
}

/// The section `section` as a project kept it whose setups were each given a machine: the setup at the place `at` with
/// the copy of [`kit_of`] `mark` of its own, the first it took - written and read again.
pub(crate) fn with_own_kit(section: &CamSection, at: usize, mark: u8) -> OwnKit {
    let asked = CamOp::Record(RecordOp::ChooseKit(KitAsk::Machine(kit_of(mark))));
    let chosen = apply(section, &asked).expect("a machine chosen").section;
    let Some(SetupKit::Copied(copy)) = chosen.kit().cloned() else { panic!("no copy of the machine is kept") };
    let own = ron::to_string(&Some(SetupKit::Copied(KitCopy { rev: 1, ..copy }))).expect("the kit written");
    let text = String::from_utf8(write_section(section).expect("written")).expect("text");
    let mut zeros = 0..;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let here = line.trim_start().starts_with("zero:") && zeros.next() == Some(at);
            if here { format!("kit: {own},\n{line}") } else { line.to_owned() }
        })
        .collect();
    let main = lines.join("\n").into_bytes();
    let section = read_section(&main).expect("a section whose setup keeps a machine of its own reads");
    let setup = section.setups().nth(at).expect("the setup").id;
    let KitBytes { machine, controller } = kit_of(mark);
    let put = |part, text: ResourceText| SidePut {
        name: kit_name(KitHome::Setup(setup), 1, part).expect("a name"),
        file: SideFile::new(text.bytes),
    };
    let put = vec![put(KitPart::Machine, machine), put(KitPart::Controller, controller)];
    OwnKit { section, change: SectionChange { main: Arc::from(main), put, drop: Vec::new() } }
}

/// A box of a corner and a size.
pub(crate) fn span(corner: Point3, size: Vec3) -> Span3 {
    Span3 { min: corner, max: Point3 { x: corner.x + size.x, y: corner.y + size.y, z: corner.z + size.z } }
}

/// A closed square chain on `part`, or three sides of it.
pub(crate) fn chain(part: PartCopyId, sides: usize) -> CurvesTaken {
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 20.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    let name = |k: usize| ron::from_str::<NameId>(&format!("(hash: {k})")).expect("a name");
    let curves = (0..sides).map(|k| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] })).collect();
    let copy = CopyTaken { imports: 1, picked: CopyPick::Edges((0..sides).map(name).collect()) };
    CurvesTaken { part, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], from: CurvesFrom::Copy(copy) }
}

/// A section with parts each on a setup of its own.
pub(crate) struct SetUp {
    /// The section.
    pub(crate) section: CamSection,
    /// The parts in the order brought.
    pub(crate) parts: Vec<PartCopyId>,
    /// The setup of each part, in the order of the parts.
    pub(crate) setups: Vec<SetupId>,
}

/// A section of `count` parts 10 mm a side, each on a setup of its own.
pub(crate) fn set_up(count: usize) -> SetUp {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { mut section, parts } = brought(&vec![unit; count]);
    let mut setups = Vec::new();
    for part in &parts {
        let ask = SetupAsk::plain(Setup::of(vec![*part]));
        let applied = apply(&section, &CamOp::Record(RecordOp::AddSetup(ask))).expect("a setup");
        let Made::Setup(id) = applied.made else { panic!("a setup made") };
        setups.push(id);
        section = applied.section;
    }
    SetUp { section, parts, setups }
}

impl SetUp {
    /// A contour of the part `at` on its setup.
    pub(crate) fn contour(&self, at: usize) -> OperationDraft {
        let mill = CamTool::fresh_end_mill();
        let record = ContourRecord::of(vec![chain(self.parts[at], 4)], &mill);
        OperationDraft {
            setup: self.setups[at],
            name: None,
            coolant: Coolant::Off,
            tool: mill,
            kind: OperationKind::Contour(record),
        }
    }

    /// The row `op` adds to the plan, put into it.
    pub(crate) fn add_row(&mut self, op: RecordOp) -> OperationId {
        let applied = apply(&self.section, &CamOp::Record(op)).expect("a row of the plan");
        let Made::Operation(id) = applied.made else { panic!("a row made") };
        self.section = applied.section;
        id
    }
}

/// The path of `kind` as it is computed, or why it is not.
pub(crate) fn path_asked(held: &SetUp, side: SetupSide, kind: &OperationKind) -> Result<PathOf, CamRefusal> {
    path_by(held, Cut { side, kind, tool: &CamTool::fresh_end_mill() })
}

/// An operation cut on the first setup of a section: from which side, what, with which tool.
#[derive(Clone, Copy)]
pub(crate) struct Cut<'a> {
    /// The side of the part the setup cuts from.
    pub(crate) side: SetupSide,
    /// The operation.
    pub(crate) kind: &'a OperationKind,
    /// The tool.
    pub(crate) tool: &'a CamTool,
}

/// The path of `cut` as it is computed, or why it is not.
pub(crate) fn path_by(held: &SetUp, cut: Cut<'_>) -> Result<PathOf, CamRefusal> {
    let mut setup = held.section.setup(held.setups[0]).expect("the setup").clone();
    setup.side = cut.side;
    let laid = held.section.measured(&setup).expect("measured");
    let parts = OperationParts::of(&held.section, cut.kind);
    operation_path(OperationInput { kind: cut.kind, tool: cut.tool, setup: laid, parts: &parts })
}

/// The places the cutter is at along the runs of `kind`, in the frame of the part.
pub(crate) fn places(path: &PathOf, kind: RunKind) -> Vec<Point3> {
    let runs = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == kind);
    runs.flat_map(|run| run.points.into_iter().map(|p| path.frame.point(p))).collect()
}

/// `curves` as a flat area with nothing over it.
pub(crate) fn flat(curves: CurvesTaken) -> FlatTaken {
    FlatTaken { curves, over: Vec::new() }
}
