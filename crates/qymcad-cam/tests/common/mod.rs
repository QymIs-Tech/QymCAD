//! What the checks of the section share: parts brought in and set up, the rows of the plan put on them, and the text of
//! a section with fields taken out of it.

pub(crate) mod bench;
pub(crate) mod solid;

use std::sync::Arc;

use qymcad_cam::{
    BoreRecord, Bring, CamOp, CamRefusal, CamSection, CamTool, ChamferRecord, ContourRecord, CopyHeld, CopyPick,
    CopyTaken, CurveRun, CurvesFrom, CurvesTaken, DrillRecord, EngraveRecord, FlatTaken, FlatsRecord, HoleEndKept,
    HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, ImportAsk, KitAsk, KitBytes, KitCopy, KitHome, KitPart, Made,
    OperationDraft, OperationId, OperationInput, OperationKind, OperationParts, PartCopyId, PartSource, PathOf,
    PocketRecord, RecordOp, ResourceText, Setup, SetupAsk, SetupId, SetupKit, SetupLaid, SetupSide, ShapeSource,
    SimOperation, StockForm, StockFound, SurfaceRecord, SurfaceWay, TablePlace, ThreadKept, ThreadRecord, apply,
    kit_name, read_section, write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name, NameId, SectionChange, SideFile, SidePut};
use qymcad_home::ResourceId;
use qymcad_math::{Bits128, Box3, Frame3, Length, Placement, Point2, Point3, Span3, Unit3, Vec3, tol};
use qymcad_toolpath::{AxisFeeds, Coolant, Feed, RunKind};

/// The text `text` of a section written now with every field of `fields` taken out wherever it stands (a field that
/// opens a bracket taken out to its closing line).
#[must_use]
pub(crate) fn without_fields(text: &str, fields: &[&str]) -> String {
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
    out.join("\n")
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
    let applied =
        apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies, unseen: Vec::new() })).expect("brought in");
    let Made::Parts(parts) = applied.made else { panic!("parts brought in") };
    Brought { section: applied.section, parts }
}

/// The body of `source` brought in, reaching as `extent`, its copy one byte.
pub(crate) fn bring_of(source: PartSource, extent: Span3) -> Bring {
    Bring {
        source,
        name: Name::Given(String::from("Part")),
        recipe: Bits128::of(1),
        copy: CopyHeld::Taken(SideFile::new(Arc::from(vec![1u8]))),
        placed: Placement::IDENTITY,
        extent,
        outline: extent.corners()[..4].iter().map(|corner| corner.flat()).collect(),
        sides: qymcad_cam::OwnOutlines::default(),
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
    let zero = frame.point(Point3::ORIGIN);
    SetupLaid { block, zero, frame, place: TablePlace::default(), form: StockForm::Block, left_top: block.max.z }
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

/// The closed square on the top of the first part of `held`, 10 mm high.
pub(crate) fn on_top(held: &SetUp) -> CurvesTaken {
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, ..Frame3::WORLD };
    CurvesTaken { plane, ..chain(held.parts[0], 4) }
}

/// A section of `count` parts 10 mm a side, each on a setup of its own.
pub(crate) fn set_up(count: usize) -> SetUp {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { mut section, parts } = brought(&vec![unit; count]);
    let mut setups = Vec::new();
    for part in &parts {
        let ask = SetupAsk::plain(Setup::of(vec![*part]));
        let applied = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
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
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup: self.setups[at],
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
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

/// The path of `one` in `setup` at all its copies, as the view shows it.
pub(crate) fn path_shown(setup: SetupLaid, one: &SimOperation) -> Arc<PathOf> {
    let input = OperationInput {
        kind: &one.asked.kind,
        tool: &one.asked.tool,
        setup,
        parts: &one.parts,
        turn: one.asked.turn,
        found: StockFound::AsSetup,
    };
    Arc::new(qymcad_cam::laid_path(input, &one.asked.copies, &|| false).expect("a path"))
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
    laid_by(held, cut, &qymcad_cam::OpCopies::One)
}

/// The path of `cut` as it is computed with the spindle turning `turn`, or why it is not.
pub(crate) fn turned_by(held: &SetUp, cut: Cut<'_>, turn: qymcad_toolpath::SpindleTurn) -> Result<PathOf, CamRefusal> {
    laid_as(held, cut, &qymcad_cam::OpCopies::One, turn)
}

/// The path of `cut` on the first setup of `held` laid at `copies`, or why it is not.
pub(crate) fn laid_by(held: &SetUp, cut: Cut<'_>, copies: &qymcad_cam::OpCopies) -> Result<PathOf, CamRefusal> {
    laid_as(held, cut, copies, qymcad_toolpath::SpindleTurn::Clockwise)
}

/// The path of `cut` on the first setup of `held` laid at `copies`, the spindle turning `turn`.
fn laid_as(
    held: &SetUp,
    cut: Cut<'_>,
    copies: &qymcad_cam::OpCopies,
    turn: qymcad_toolpath::SpindleTurn,
) -> Result<PathOf, CamRefusal> {
    let mut setup = held.section.setup(held.setups[0]).expect("the setup").clone();
    setup.side = cut.side;
    let laid = held.section.measured(&setup).expect("measured");
    let parts = OperationParts::of(&held.section, cut.kind);
    qymcad_cam::laid_path(
        OperationInput { kind: cut.kind, tool: cut.tool, setup: laid, parts: &parts, turn, found: StockFound::AsSetup },
        copies,
        &|| false,
    )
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

/// Flights of 5000 mm/min across and 2000 up and down: the rates every run and check of a path is clocked at.
pub(crate) fn rates() -> AxisFeeds {
    AxisFeeds { xy: Feed::new(5000.0).expect("a feed"), z: Feed::new(2000.0).expect("a feed") }
}

/// A cut over the surface of `part` of every way, each with the cutter a fresh one cuts with.
pub(crate) fn of_every_way(part: PartCopyId) -> Vec<SurfaceBy> {
    let (mill, ball) = (CamTool::fresh_end_mill(), CamTool::fresh_ball());
    let ways = [
        (SurfaceWay::rough(&mill), mill),
        (SurfaceWay::waterline(&ball), ball.clone()),
        (SurfaceWay::parallel(), ball.clone()),
        (SurfaceWay::project(chain(part, 4)), CamTool::fresh_engraver()),
        (SurfaceWay::pencil(&ball), ball),
    ];
    ways.into_iter().map(|(way, tool)| SurfaceBy { record: SurfaceRecord::of(vec![part], way), tool }).collect()
}

/// A cut over a surface and the cutter it is cut with.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceBy {
    /// The cut.
    pub(crate) record: SurfaceRecord,
    /// The cutter.
    pub(crate) tool: CamTool,
}

/// An operation of every kind on `part` in `setup`, its rates those of a fresh one.
pub(crate) fn of_every_kind(part: PartCopyId, setup: SetupId) -> Vec<OperationDraft> {
    let mill = CamTool::fresh_end_mill();
    let draft = |tool: CamTool, kind| OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup,
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool,
        kind,
    };
    let hole = HoleTaken {
        faces: Vec::new(),
        top: Point3 { x: 5.0, y: 5.0, z: 10.0 },
        down: Unit3::Z.reversed(),
        diameter: Length::mm(5.0),
        depth: Length::mm(5.0),
        end: HoleEndKept::Through,
        mouth: HoleMouthKept::Plain,
    };
    let wide = HoleTaken { diameter: Length::mm(20.0), ..hole.clone() };
    let holes = HolesTaken { part, holes: vec![hole], from: HolesFrom::Copy { imports: 1 } };
    let chain = || chain(part, 4);
    let over = of_every_way(part).into_iter().map(|one| draft(one.tool, OperationKind::Surface(one.record)));
    let mut drafts = vec![
        draft(mill.clone(), OperationKind::Contour(ContourRecord::of(vec![chain()], &mill))),
        draft(mill.clone(), OperationKind::Pocket(PocketRecord::of(vec![chain()], &mill))),
        draft(mill.clone(), OperationKind::Flats(FlatsRecord::of(vec![flat(chain())], &mill))),
        draft(
            mill.clone(),
            OperationKind::Bore(
                BoreRecord::of(HolesTaken { part, holes: vec![wide], from: HolesFrom::Copy { imports: 1 } }, &mill)
                    .expect("a boring of a hole"),
            ),
        ),
        draft(
            CamTool::fresh_thread_mill(Length::mm(5.0)),
            OperationKind::Thread(
                ThreadRecord::of(holes.clone(), ThreadKept::for_hole(Length::mm(5.0)).expect("an M6 hole"))
                    .expect("a thread milling of a hole"),
            ),
        ),
        draft(mill, OperationKind::Engrave(EngraveRecord::of(chain()))),
        draft(CamTool::fresh_v_bit(), OperationKind::VCarve(EngraveRecord::carving(chain()))),
        draft(CamTool::fresh_chamfer(), OperationKind::Chamfer(ChamferRecord::of(vec![chain()]))),
        draft(
            CamTool::fresh_drill(Length::mm(5.0)),
            OperationKind::Drill(DrillRecord::of(holes).expect("a drilling of a hole")),
        ),
    ];
    drafts.extend(over);
    drafts
}
