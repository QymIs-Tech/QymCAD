//! THE CAM SECTION OVER ANY RUN OF OPERATIONS: bringing parts in, bringing one in again and taking one out, making,
//! changing, naming, copying and removing setups, adding, changing, naming, copying, leaving out, carrying and removing
//! operations and manual steps, in any order, on any bodies, keep after every step: one part per body of the CAD, ids
//! never given twice, the side files of the add-on's section exactly the copies of the parts, its main bytes the
//! section read back, every setup of parts the section holds with its stock around every one of them, every row of the
//! plan of a setup it holds, an operation on a part of that setup; a refused operation changes nothing and is refused
//! exactly when its check says so. The bytes of a section read back as written, older versions read through their
//! steps, and bytes of a later version or no section are refused in words.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::collections::BTreeSet;
use std::sync::Arc;

use common::{OwnKit, kit_of, with_own_kit};

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, CamTool, ContourRecord, CopyHeld, CopyPick, CopyTaken, CurveRun, CurvesFrom,
    CurvesTaken, DrillRecord, EngraveRecord, FaceRecord, FlatPasses, FlatTaken, FlatsRecord, HoleEndKept, HoleTaken,
    HolesTaken, ImportAsk, KitAsk, KitBytes, KitHeld, KitHome, KitPart, Made, ManualChangeAsk, ManualStep, Margins,
    MarginsAsked, OpEntry, OpLead, OpStart, OperationChangeAsk, OperationDraft, OperationId, OperationKind,
    OperationMoveAsk, PartCopyId, PartExtent, PartSource, PocketRecord, RecordOp, ReimportAsk, RemoveAsk, RenameAsk,
    Renamed, ResourceText, RowPlace, RowUse, RowsCarryAsk, RowsUseAsk, SECTION_VERSION, Setup, SetupAsk,
    SetupChangeAsk, SetupCopyAsk, SetupId, SetupKit, SetupSide, ShapeSource, SheetSource, SketchSource, SlotRecord,
    SourceOf, StepWords, TablePlace, ZeroAt, apply, check, copy_name, kit_name, read_section, write_section,
};
use qymcad_curve2::{Closure, Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, ComponentRec, Id, IdAlloc, Name, NameId, Node, Section};
use qymcad_home::ResourceId;
use qymcad_math::{Angle, Bits128, Frame3, Length, Point2, Point3, Span3, Unit3, Vec3, tol};
use qymcad_toolpath::{Coolant, InnerCorners};

/// The sources in the CAD the runs bring in: two bodies and the sheets of two sketches, of two parts.
struct World {
    bodies: Vec<PartSource>,
}

impl World {
    fn new() -> World {
        let mut ids = IdAlloc::past(1, None);
        let parts: Vec<Id<ComponentRec>> = (0..2).map(|_| ids.fresh()).collect();
        let body = |node: Id<Node>| ShapeSource::Body(BodyRef { node, slot: BodySlot { index: 0 } });
        let sheet =
            |sketch, mm| ShapeSource::Sheet(SheetSource::new(sketch, Length::mm(mm)).expect("a thickness of a sheet"));
        let shapes = [body(ids.fresh()), sheet(ids.fresh(), 3.0), body(ids.fresh()), sheet(ids.fresh(), 0.5)];
        let owners = parts.iter().flat_map(|part| [*part, *part]);
        let bodies = owners.zip(shapes).map(|(component, shape)| PartSource { component, shape }).collect();
        World { bodies }
    }

    /// The body of the world `draw` names, brought in with its shape and recipe.
    fn bring(&self, draw: BodyDraw) -> Bring {
        let BodyDraw { which, shape, recipe } = draw;
        let source = self.bodies[which % self.bodies.len()];
        Bring {
            source,
            name: Name::Given(format!("Part {which}")),
            recipe: Bits128::of(u128::from(recipe)),
            copy: CopyHeld::Taken(Arc::from(vec![shape; usize::from(shape % 3)])),
            placed: qymcad_math::Placement::shift(Vec3 { x: f64::from(recipe), y: 0.0, z: 0.0 }),
            extent: extent_of(which, recipe),
            outline: extent_of(which, recipe).corners()[..4].iter().map(|corner| corner.flat()).collect(),
        }
    }
}

/// The box a body drawn reaches: one of its own for every body and recipe, so stocks of different parts differ.
fn extent_of(which: usize, recipe: u8) -> Span3 {
    let at = f64::from(u8::try_from(which % 8).unwrap_or(0)) * 50.0 + f64::from(recipe);
    Span3 { min: Point3 { x: at, y: -10.0, z: 0.0 }, max: Point3 { x: at + 30.0, y: 10.0 + at / 10.0, z: 12.0 } }
}

/// The name of the edge `index` of a chain drawn.
fn edge_name(index: u8) -> NameId {
    ron::from_str(&format!("(hash: {index})")).expect("a name")
}

/// A square chain of `size` mm of the part `part`, from its `imports`-th copy; three sides of it when open.
fn square(chain: ChainDraw, part: PartCopyId) -> CurvesTaken {
    let size = f64::from(chain.size) + 1.0;
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: size, y: 0.0 },
        Point2 { x: size, y: size },
        Point2 { x: 0.0, y: size },
    ];
    let taken = match chain.closure {
        Closure::Open => 3,
        Closure::Closed => 4,
    };
    let curves = (0..taken).map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % 4] })).collect();
    let edges = (0..taken).map(|k| edge_name(u8::try_from(k).unwrap_or(0))).collect();
    let from = CurvesFrom::Copy(CopyTaken { imports: u32::from(chain.imports), picked: CopyPick::Edges(edges) });
    CurvesTaken { part, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], from }
}

/// One operation drawn: what it is and the numbers it is made of.
#[derive(Clone, Debug)]
enum OpDraw {
    /// Bodies by their place in the world, each with a shape and a recipe.
    Import(Vec<BodyDraw>),
    /// A part by its place among the parts (or past them), with a shape and a recipe.
    Reimport { id: u64, body: BodyDraw },
    /// A part by its place among the parts (or past them).
    Remove { id: u64 },
    /// A setup of the parts at the places drawn.
    AddSetup(SetupDraw),
    /// A setup by its place among the setups (or past them), made of the setup drawn.
    ChangeSetup { id: u64, setup: SetupDraw },
    /// A setup by its place among the setups (or past them).
    RemoveSetup { id: u64 },
    /// An operation drawn.
    AddOperation(OperationDraw),
    /// Operations drawn, added as one step.
    AddOperations(Vec<OperationDraw>),
    /// A row by its place among the rows of the plan (or past them), made of the operation drawn.
    ChangeOperation { id: u64, op: OperationDraw },
    /// A manual step in a setup by its place.
    AddManual { setup: u64 },
    /// A row by its place among the rows of the plan (or past them), made a manual step of the setup drawn.
    ChangeManual { id: u64, setup: u64 },
    /// Rows by their places among the rows of the plan (or past them).
    RemoveRows(Vec<u64>),
    /// A setup or a row by its place, named one of two texts or blank.
    Rename { of: RenamedDraw, name: &'static str },
    /// A kit of the project ([`kit_drawn`]); at 0 the controller it has, no machine.
    ChooseKit(u8),
    /// Rows by their places, worked or left out.
    UseRows { rows: Vec<u64>, used: RowUse },
    /// A row by its place.
    DuplicateRow { id: u64 },
    /// A setup by its place, the bytes of its machine given or kept back.
    DuplicateSetup { id: u64, kit: KitGiven },
    /// Rows by their places, put into a setup by its place.
    CarryRows { rows: Vec<u64>, setup: u64 },
    /// A row by its place carried before or after another by its place.
    MoveOperation { id: u64, onto: u64, place: RowPlace },
}

/// What a draw names, by its place.
#[derive(Clone, Copy, Debug)]
enum RenamedDraw {
    Setup(u64),
    Row(u64),
}

/// Whether the copy of a setup is asked with the bytes of the machine the setup keeps.
#[derive(Clone, Copy, Debug)]
enum KitGiven {
    Given,
    KeptBack,
}

/// A setup drawn: its parts by their places, the margins (out of range at 9), the zero by its place, the kit chosen
/// with it for the project ([`kit_drawn`]), the side it cuts from, its place on the table (the middle at 0, out of
/// reach at 5).
#[derive(Clone, Debug)]
struct SetupDraw {
    parts: Vec<u64>,
    side: u8,
    top: u8,
    zero: usize,
    first: u8,
    from: SetupSide,
    material: u8,
    place: u8,
}

/// An operation drawn: the setup and the part by their places, its kind, the chain and the step (refused at 0).
#[derive(Clone, Copy, Debug)]
struct OperationDraw {
    setup: u64,
    part: u64,
    kind: KindDraw,
    chain: ChainDraw,
    step: u8,
}

/// The kind of an operation drawn.
#[derive(Clone, Copy, Debug)]
enum KindDraw {
    /// A contour along the chain.
    Contour,
    /// A pocket inside the chain round one island, closed or not.
    Pocket(Closure),
    /// The chain as two flat areas: the floor of a recess of its shape, and one with nothing over it.
    Flats,
    /// A facing down to the chain.
    Face,
    /// A drilling of a hole at each corner of the chain; none where the chain is open.
    Drill,
    /// An engraving along the chain, its curves broken where the chain is open and its last side is put first.
    Engrave,
    Slot,
}

/// A chain drawn: its size, the copy it was taken from (none at 0), open or closed.
#[derive(Clone, Copy, Debug)]
struct ChainDraw {
    size: u8,
    imports: u8,
    closure: Closure,
}

/// A body drawn.
#[derive(Clone, Copy, Debug)]
struct BodyDraw {
    which: usize,
    shape: u8,
    recipe: u8,
}

fn body_draw() -> impl Strategy<Value = BodyDraw> {
    (0usize..4, 0u8..6, 0u8..3).prop_map(|(which, shape, recipe)| BodyDraw { which, shape, recipe })
}

fn setup_draw() -> impl Strategy<Value = SetupDraw> {
    let from = prop_oneof![Just(SetupSide::Top), Just(SetupSide::Bottom)];
    (prop::collection::vec(0u64..4, 0..4), 0u8..10, 0u8..10, 0usize..5, 0u8..5, from, 0u8..3, 0u8..6).prop_map(
        |(parts, side, top, zero, first, from, material, place)| SetupDraw {
            parts,
            side,
            top,
            zero,
            first,
            from,
            material,
            place,
        },
    )
}

fn closure_draw() -> impl Strategy<Value = Closure> {
    prop_oneof![9 => Just(Closure::Closed), 1 => Just(Closure::Open)]
}

fn kind_draw() -> impl Strategy<Value = KindDraw> {
    prop_oneof![
        Just(KindDraw::Contour),
        closure_draw().prop_map(KindDraw::Pocket),
        Just(KindDraw::Face),
        Just(KindDraw::Flats),
        Just(KindDraw::Drill),
        Just(KindDraw::Engrave),
        Just(KindDraw::Slot),
    ]
}

fn operation_draw() -> impl Strategy<Value = OperationDraw> {
    (0u64..3, 0u64..4, kind_draw(), 0u8..40, 0u8..3, closure_draw(), 0u8..6).prop_map(
        |(setup, part, kind, size, imports, closure, step)| OperationDraw {
            setup,
            part,
            kind,
            chain: ChainDraw { size, imports, closure },
            step,
        },
    )
}

fn rows_draw() -> impl Strategy<Value = Vec<u64>> {
    prop::collection::vec(0u64..4, 0..3)
}

fn op_draw() -> impl Strategy<Value = OpDraw> {
    prop_oneof![
        prop::collection::vec(body_draw(), 0..3).prop_map(OpDraw::Import),
        (0u64..6, body_draw()).prop_map(|(id, body)| OpDraw::Reimport { id, body }),
        (0u64..6).prop_map(|id| OpDraw::Remove { id }),
        setup_draw().prop_map(OpDraw::AddSetup),
        (0u64..3, setup_draw()).prop_map(|(id, setup)| OpDraw::ChangeSetup { id, setup }),
        (0u64..3).prop_map(|id| OpDraw::RemoveSetup { id }),
        operation_draw().prop_map(OpDraw::AddOperation),
        prop::collection::vec(operation_draw(), 0..3).prop_map(OpDraw::AddOperations),
        (0u64..3, operation_draw()).prop_map(|(id, op)| OpDraw::ChangeOperation { id, op }),
        (0u64..3).prop_map(|setup| OpDraw::AddManual { setup }),
        (0u64..3, 0u64..3).prop_map(|(id, setup)| OpDraw::ChangeManual { id, setup }),
        rows_draw().prop_map(OpDraw::RemoveRows),
        (
            prop_oneof![(0u64..3).prop_map(RenamedDraw::Setup), (0u64..4).prop_map(RenamedDraw::Row)],
            prop_oneof![Just("Slot"), Just(" Slot 2 "), Just("  ")]
        )
            .prop_map(|(of, name)| OpDraw::Rename { of, name }),
        (rows_draw(), prop_oneof![Just(RowUse::Worked), Just(RowUse::Suppressed)])
            .prop_map(|(rows, used)| OpDraw::UseRows { rows, used }),
        (0u8..5).prop_map(OpDraw::ChooseKit),
        (0u64..4).prop_map(|id| OpDraw::DuplicateRow { id }),
        (0u64..3, prop_oneof![4 => Just(KitGiven::Given), 1 => Just(KitGiven::KeptBack)])
            .prop_map(|(id, kit)| OpDraw::DuplicateSetup { id, kit }),
        (rows_draw(), 0u64..3).prop_map(|(rows, setup)| OpDraw::CarryRows { rows, setup }),
        (0u64..3, 0u64..3, prop_oneof![Just(RowPlace::Before), Just(RowPlace::After)])
            .prop_map(|(id, onto, place)| OpDraw::MoveOperation { id, onto, place }),
    ]
}

/// The setup of a draw: margins of 9 are past a metre, refused.
fn setup_of(section: &CamSection, draw: &SetupDraw) -> Setup {
    let margin = |m: u8| Length::mm(if m == 9 { 2000.0 } else { f64::from(m) });
    let parts = draw.parts.iter().map(|at| pick(section, *at)).collect();
    Setup {
        stock: qymcad_cam::Stock::AroundParts(raw_margins(MarginsAsked {
            side: margin(draw.side),
            top: margin(draw.top),
        })),
        zero: ZeroAt::ALL[draw.zero % ZeroAt::ALL.len()],
        side: draw.from,
        material: material_of(draw.material),
        place: place_of(draw.place),
        ..Setup::of(parts)
    }
}

/// The place on the table a draw asks: its middle at 0, past ten metres at 5, else shifted and turned.
fn place_of(draw: u8) -> TablePlace {
    let far = if draw == 5 { 20_000.0 } else { f64::from(draw) * 30.0 };
    TablePlace { x: Length::mm(far), y: Length::mm(-far / 2.0), turn: Angle::degrees(f64::from(draw) * 37.0) }
}

/// The material a draw asks: none at 0, else one of two copied from a library.
fn material_of(draw: u8) -> Option<qymcad_cam::StockMaterial> {
    let from = qymcad_cam::LibraryRecord { library: ResourceId::declared("my-materials"), key: format!("m-{draw}") };
    let record = qymcad_toolpath::MaterialRecord {
        name: qymcad_toolpath::RecordName::Typed(format!("Material {draw}")),
        family: qymcad_toolpath::MaterialFamily::Softwood,
        also: vec!["pine".to_owned()],
        cutting: Vec::new(),
    };
    (draw > 0).then_some(qymcad_cam::StockMaterial { from, record })
}

/// The kit of the project a draw asks: none at 0, one of two machines, a controller with none at 3, a machine of no
/// bytes at 4.
fn kit_drawn(draw: u8) -> Option<KitAsk> {
    match draw {
        0 => None,
        3 => Some(KitAsk::Controller(ResourceId::declared("fanuc-0i"))),
        4 => {
            let mut kit = kit_of(1);
            kit.machine.bytes = Arc::from(Vec::new());
            Some(KitAsk::Machine(kit))
        }
        mark => Some(KitAsk::Machine(kit_of(mark))),
    }
}

/// The setup a draw asks, with the kit chosen with it.
fn ask_of(section: &CamSection, draw: &SetupDraw) -> SetupAsk {
    SetupAsk { setup: setup_of(section, draw), first: kit_drawn(draw.first) }
}

/// `asked` for the setup `id` with the machine of its own that setup keeps, as a tool reopened on it asks.
fn kept_kit(section: &CamSection, id: SetupId, asked: Setup) -> Setup {
    Setup { kit: section.setup(id).and_then(|held| held.kit.clone()), ..asked }
}

/// A section a run begins with, and its side files.
struct Begun {
    section: CamSection,
    files: Section,
}

/// What a run begins with: nothing at 0; else a project made before its machine was the project's, its one setup
/// keeping a machine of its own.
fn begun(world: &World, older: u8) -> Begun {
    let nothing = Begun { section: CamSection::default(), files: Section::default() };
    if older == 0 {
        return nothing;
    }
    let body = world.bring(BodyDraw { which: 0, shape: 1, recipe: 0 });
    let brought = apply(&nothing.section, &CamOp::Import(ImportAsk { bodies: vec![body] })).expect("brought in");
    let setup = Setup::of(vec![pick(&brought.section, 0)]);
    let made =
        apply(&brought.section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(setup)))).expect("a setup of it");
    let OwnKit { section, change } = with_own_kit(&made.section, 0, older);
    Begun { section, files: nothing.files.changed(&brought.change).changed(&change) }
}

/// `stock` grown by what a turn there and back loses.
fn grown(stock: Span3) -> Span3 {
    let by = Vec3 { x: tol::SAME_POINT.mm, y: tol::SAME_POINT.mm, z: tol::SAME_POINT.mm };
    Span3 { min: stock.min - by, max: stock.max + by }
}

/// Margins of any values, as a file could hold them: the reader and the check judge them, not the maker.
fn raw_margins(asked: MarginsAsked) -> Margins {
    Margins::new(asked).unwrap_or_else(|| {
        ron::from_str(&format!("(side: (mm: {}), top: (mm: {}))", asked.side.mm, asked.top.mm)).expect("margins")
    })
}

/// A way down of every sort in its turn, now and then one the toolpath does not take.
fn entry_drawn(step: u8) -> OpEntry {
    let slope = Angle::degrees(f64::from(step));
    match step % 4 {
        0 => OpEntry::default(),
        1 => OpEntry::Plunge,
        2 => OpEntry::Ramp { slope },
        _ => OpEntry::Helix { radius: Length::mm(f64::from(step) / 4.0), slope },
    }
}

/// The operation of a draw: its tool the fresh one of its kind - a drill along a wall, an end mill down a hole, where
/// the step drawn is a multiple of four, as a file could hold it - in a size the step draws.
fn operation_of(section: &CamSection, draw: OperationDraw) -> OperationDraft {
    let part = pick(section, draw.part);
    let step_down = Length::mm(f64::from(draw.step) / 2.0);
    let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(f64::from(draw.step) + 2.0));
    let drill = CamTool::fresh_drill(Length::mm(f64::from(draw.step) + 1.0));
    let unfit = draw.step.is_multiple_of(4);
    let setup = pick_setup(section, draw.setup);
    let coolant = match draw.step % 3 {
        0 => Coolant::Off,
        1 => Coolant::Flood,
        _ => Coolant::Mist,
    };
    let draft = |tool, kind| OperationDraft { setup, name: None, coolant, tool, kind };
    match draw.kind {
        KindDraw::Contour => {
            let layer = Length::mm(f64::from(draw.step) / 8.0);
            let record = ContourRecord {
                step_down,
                stock_to_leave: layer,
                finish: (draw.step % 2 == 1).then_some(layer),
                overcut: layer,
                lead_in: OpLead::Straight { length: layer },
                entry: entry_drawn(draw.step),
                start: (draw.step % 2 == 1).then_some(OpStart { part, at: Point3::ORIGIN }),
                corners: if draw.step.is_multiple_of(3) { InnerCorners::Relieved } else { InnerCorners::Rounded },
                ..ContourRecord::of(vec![square(draw.chain, part)], &mill)
            };
            draft(if unfit { drill } else { mill }, OperationKind::Contour(record))
        }
        KindDraw::Pocket(closure) => {
            let island = square(ChainDraw { size: draw.chain.size / 2, closure, ..draw.chain }, part);
            let mut curves = square(draw.chain, part);
            curves.runs.extend(island.runs);
            let entry = entry_drawn(draw.step);
            let finish = (draw.step % 2 == 1).then_some(Length::mm(0.2));
            let record = PocketRecord { step_down, finish, entry, ..PocketRecord::of(vec![curves], &mill) };
            draft(mill, OperationKind::Pocket(record))
        }
        KindDraw::Flats => {
            let passes = if unfit { FlatPasses::Last } else { FlatPasses::FromTop };
            let strays = Length::mm(f64::from(draw.step) / 100.0);
            let curves = square(draw.chain, part);
            let flats = vec![FlatTaken { over: curves.runs.clone(), curves: curves.clone() }, common::flat(curves)];
            let record = FlatsRecord { step_down, strays, passes, ..FlatsRecord::of(flats, &mill) };
            draft(mill, OperationKind::Flats(record))
        }
        KindDraw::Face => {
            let run_out = Length::mm(f64::from(draw.step));
            let record = FaceRecord { step_down, run_out, ..FaceRecord::of(square(draw.chain, part), &mill) };
            draft(mill, OperationKind::Face(record))
        }
        KindDraw::Drill => {
            let corners = square(draw.chain, part).runs.remove(0).curves;
            let holes = corners
                .iter()
                .zip(0u8..)
                .map(|(side, place)| HoleTaken {
                    faces: vec![edge_name(place)],
                    top: Point3 { x: side.at(0.0).x, y: side.at(0.0).y, z: 0.0 },
                    down: Unit3::Z.reversed(),
                    diameter: Length::mm(f64::from(draw.step) + 1.0),
                    depth: Length::mm(5.0),
                    end: HoleEndKept::Through,
                })
                .collect();
            let taken = HolesTaken { part, imports: u32::from(draw.chain.imports), holes };
            let mut record = DrillRecord::of(taken).expect("a drilling of the corners");
            // an open chain draws a drilling whose holes are gone, as a file could hold it
            if draw.chain.closure == Closure::Open {
                record.holes.holes.clear();
            }
            draft(if unfit { mill } else { drill }, OperationKind::Drill(record))
        }
        KindDraw::Slot => {
            let overcut = Length::mm(f64::from(draw.step) / 8.0);
            let entry = entry_drawn(draw.step);
            let width = (draw.step % 2 == 1).then_some(Length::mm(8.0));
            let record = SlotRecord::of(square(draw.chain, part), &mill);
            let record = SlotRecord { step_down, overcut, width, entry, ..record };
            draft(if unfit { drill } else { mill }, OperationKind::Slot(record))
        }
        KindDraw::Engrave => {
            let mut curves = square(draw.chain, part).runs.remove(0).curves;
            // an open chain drawn: its last side put first, a gap between it and the next
            if draw.chain.closure == Closure::Open {
                curves.rotate_right(1);
            }
            let sketch = ron::from_str("1").expect("an id");
            let source = SketchSource { sketch, picks: Vec::new(), print: Bits128::of(0) };
            let from = CurvesFrom::Sketch(source);
            let taken = CurvesTaken { part, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], from };
            draft(
                CamTool::fresh_engraver(),
                OperationKind::Engrave(EngraveRecord { step_down, ..EngraveRecord::of(taken) }),
            )
        }
    }
}

/// The section as a run left it, with the side files its changes put.
#[derive(Clone, Copy)]
struct Stands<'a> {
    section: &'a CamSection,
    files: &'a Section,
}

/// The bytes of the machine the setup `id` keeps of its own, read off the side files of the section; none of a setup
/// of none.
fn kit_kept(stands: Stands<'_>, setup: SetupId) -> Option<KitBytes> {
    let Some(SetupKit::Copied(copy)) = &stands.section.setup(setup)?.kit else { return None };
    let text = |part, id: &ResourceId| {
        let name = kit_name(KitHome::Setup(setup), copy.rev, part)?;
        Some(ResourceText { id: id.clone(), bytes: Arc::clone(stands.files.side(&name)?.bytes()) })
    };
    Some(KitBytes {
        machine: text(KitPart::Machine, &copy.machine)?,
        controller: text(KitPart::Controller, &copy.controller)?,
    })
}

/// The operation of a draw.
fn op_of(world: &World, stands: Stands<'_>, draw: &OpDraw) -> CamOp {
    let section = stands.section;
    let rows = |places: &[u64]| places.iter().map(|place| pick_operation(section, *place)).collect::<Vec<_>>();
    let bring = |b: &BodyDraw| world.bring(*b);
    match draw {
        OpDraw::Import(bodies) => CamOp::Import(ImportAsk { bodies: bodies.iter().map(bring).collect() }),
        OpDraw::Reimport { id, body } => CamOp::Reimport(ReimportAsk { part: pick(section, *id), body: bring(body) }),
        OpDraw::Remove { id } => CamOp::Remove(RemoveAsk { part: pick(section, *id) }),
        OpDraw::AddSetup(setup) => CamOp::Record(RecordOp::AddSetup(ask_of(section, setup))),
        OpDraw::ChangeSetup { id, setup } => CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk {
            id: pick_setup(section, *id),
            setup: kept_kit(section, pick_setup(section, *id), setup_of(section, setup)),
        })),
        OpDraw::ChooseKit(draw) => {
            let held = || section.project_kit().kit.controller().clone();
            CamOp::Record(RecordOp::ChooseKit(kit_drawn(*draw).unwrap_or_else(|| KitAsk::Controller(held()))))
        }
        OpDraw::RemoveSetup { id } => CamOp::Record(RecordOp::RemoveSetup(pick_setup(section, *id))),
        OpDraw::AddOperation(op) => CamOp::Record(RecordOp::AddOperation(Box::new(operation_of(section, *op)))),
        OpDraw::AddOperations(ops) => {
            CamOp::Record(RecordOp::AddOperations(ops.iter().map(|op| operation_of(section, *op)).collect()))
        }
        OpDraw::ChangeOperation { id, op } => CamOp::Record(RecordOp::ChangeOperation(Box::new(OperationChangeAsk {
            id: pick_operation(section, *id),
            op: operation_of(section, *op),
        }))),
        OpDraw::AddManual { setup } => CamOp::Record(RecordOp::AddManual(step_of(section, *setup))),
        OpDraw::ChangeManual { id, setup } => CamOp::Record(RecordOp::ChangeManual(ManualChangeAsk {
            id: pick_operation(section, *id),
            step: step_of(section, *setup),
        })),
        OpDraw::RemoveRows(places) => CamOp::Record(RecordOp::RemoveRows(rows(places))),
        OpDraw::Rename { of, name } => CamOp::Record(RecordOp::Rename(RenameAsk {
            of: match of {
                RenamedDraw::Setup(id) => Renamed::Setup(pick_setup(section, *id)),
                RenamedDraw::Row(id) => Renamed::Operation(pick_operation(section, *id)),
            },
            name: (*name).to_owned(),
        })),
        OpDraw::UseRows { rows: places, used } => {
            CamOp::Record(RecordOp::UseRows(RowsUseAsk { rows: rows(places), used: *used }))
        }
        OpDraw::DuplicateRow { id } => CamOp::Record(RecordOp::DuplicateRow(pick_operation(section, *id))),
        OpDraw::DuplicateSetup { id, kit } => {
            let id = pick_setup(section, *id);
            let kit = match kit {
                KitGiven::Given => kit_kept(stands, id),
                KitGiven::KeptBack => None,
            };
            CamOp::Record(RecordOp::DuplicateSetup(SetupCopyAsk { id, kit }))
        }
        OpDraw::CarryRows { rows: places, setup } => {
            CamOp::Record(RecordOp::CarryRows(RowsCarryAsk { rows: rows(places), setup: pick_setup(section, *setup) }))
        }
        OpDraw::MoveOperation { id, onto, place } => CamOp::Record(RecordOp::MoveOperation(OperationMoveAsk {
            id: pick_operation(section, *id),
            onto: pick_operation(section, *onto),
            place: *place,
        })),
    }
}

/// A setup of the section by its place, or an id no setup holds.
fn pick_setup(section: &CamSection, place: u64) -> SetupId {
    let held: Vec<SetupId> = section.setups().map(|entry| entry.id).collect();
    usize::try_from(place).ok().and_then(|place| held.get(place).copied()).unwrap_or(SetupId::of_raw(u64::MAX))
}

/// A manual step in the setup at the place `setup`.
fn step_of(section: &CamSection, setup: u64) -> ManualStep {
    ManualStep { setup: pick_setup(section, setup), words: StepWords::new("turn the clamp").expect("words") }
}

/// A row of the plan of the section by its place, or an id no row holds.
fn pick_operation(section: &CamSection, place: u64) -> OperationId {
    let held: Vec<OperationId> = section.rows().map(|entry| entry.id).collect();
    usize::try_from(place).ok().and_then(|place| held.get(place).copied()).unwrap_or(OperationId::of_raw(u64::MAX))
}

/// A part of the section by the place `place` among its parts, or the id no part holds yet when there is none there.
fn pick(section: &CamSection, place: u64) -> PartCopyId {
    let held: Vec<PartCopyId> = section.parts().map(|entry| entry.id).collect();
    usize::try_from(place).ok().and_then(|place| held.get(place).copied()).unwrap_or_else(|| section.next())
}

proptest! {
    #[test]
    fn any_run_of_operations_keeps_the_section_whole_after_every_step(
        older in 0u8..3,
        draws in prop::collection::vec(op_draw(), 0..12),
    ) {
        let world = World::new();
        let Begun { mut section, mut files } = begun(&world, older);
        let mut given: BTreeSet<PartCopyId> = section.parts().map(|entry| entry.id).collect();
        for draw in &draws {
            let op = op_of(&world, Stands { section: &section, files: &files }, draw);
            let checked = check(&section, &op);
            match apply(&section, &op) {
                Ok(applied) => {
                    prop_assert_eq!(checked, None, "applied though its check refused");
                    files = files.changed(&applied.change);
                    section = applied.section;
                    if let Made::Parts(made) = &applied.made
                        && matches!(op, CamOp::Import(_))
                    {
                        for made in made {
                            prop_assert!(given.insert(*made), "the id {made:?} was given twice");
                        }
                    }
                }
                Err(refusal) => prop_assert_eq!(Some(refusal), checked, "refused for another reason than its check"),
            }
            // the invariants after every step
            let bodies: Vec<SourceOf> = section.parts().map(|entry| entry.part.source.shape.of()).collect();
            let distinct: BTreeSet<SourceOf> = bodies.iter().copied().collect();
            prop_assert_eq!(bodies.len(), distinct.len(), "two parts of one body");
            prop_assert!(section.whole(), "the section does not hold its invariants");
            let mut wanted: BTreeSet<String> = section
                .parts()
                .map(|entry| copy_name(entry.id, entry.part.imports).expect("a name").as_str().to_owned())
                .collect();
            for KitHeld { home, kit } in section.setups().map(|entry| section.kit_in(entry.id)).chain([section.project_kit()]) {
                if let SetupKit::Copied(copy) = kit {
                    for part in [KitPart::Machine, KitPart::Controller] {
                        wanted.insert(kit_name(home, copy.rev, part).expect("a name").as_str().to_owned());
                    }
                }
            }
            let held: BTreeSet<String> = files.sides().map(|side| side.name.as_str().to_owned()).collect();
            prop_assert_eq!(&held, &wanted, "the side files are not the copies of the parts and of the machines");
            let read = read_section(files.main());
            prop_assert_eq!(read, Ok(section.clone()), "the main bytes do not read back");
            for entry in section.setups() {
                let laid = section.measured(entry.setup).expect("a setup kept measures");
                for part in &entry.setup.parts {
                    let PartExtent::Measured(extent) = section.part(*part).expect("a part of a setup").extent else {
                        panic!("a part brought in now is measured");
                    };
                    prop_assert!(grown(common::stock_of(laid)).holds(extent), "the stock {:?} does not hold {:?}", common::stock_of(laid), extent);
                }
                let face = if entry.setup.side == SetupSide::Bottom { common::stock_of(laid).min.z } else { common::stock_of(laid).max.z };
                let off = (laid.zero.z - face).abs();
                prop_assert!(off <= tol::SAME_POINT.mm, "the zero is off the face toward the spindle by {}", off);
            }
            for entry in section.operations() {
                let setup = section.setup(entry.op.setup).expect("an operation of a setup held");
                for part in entry.op.parts() {
                    prop_assert!(setup.parts.contains(&part), "an operation on a part not of its setup");
                }
            }
        }
    }
}

#[test]
fn bringing_in_again_the_same_shape_and_recipe_is_refused_as_unchanged_and_another_shape_is_taken() {
    let world = World::new();
    let brought = apply(
        &CamSection::default(),
        &CamOp::Import(ImportAsk { bodies: vec![world.bring(BodyDraw { which: 0, shape: 4, recipe: 1 })] }),
    )
    .expect("brought in");
    let Made::Parts(made) = brought.made else { panic!("parts brought in") };
    let part = made[0];
    let same = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 4, recipe: 1 }) });
    assert_eq!(check(&brought.section, &same), Some(CamRefusal::Unchanged { part }));
    // another recipe, the same shape: rebuilt only, refused as unchanged
    let rebuilt = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 4, recipe: 2 }) });
    assert_eq!(check(&brought.section, &rebuilt), Some(CamRefusal::Unchanged { part }));
    let other = CamOp::Reimport(ReimportAsk { part, body: world.bring(BodyDraw { which: 0, shape: 5, recipe: 2 }) });
    let again = apply(&brought.section, &other).expect("another shape is brought in again");
    assert_eq!(again.section.part(part).map(|held| held.imports), Some(2));
    assert_eq!(again.change.drop, vec![copy_name(part, 1).expect("a name")], "the old copy goes");
    assert_eq!(
        again.change.put.iter().map(|put| put.name.clone()).collect::<Vec<_>>(),
        vec![copy_name(part, 2).expect("a name")]
    );
}

#[test]
fn the_bytes_of_a_section_are_refused_when_they_are_none_or_of_a_later_version() {
    assert_eq!(read_section(b""), Ok(CamSection::default()), "no bytes are the empty section");
    assert_eq!(read_section(b"not a section"), Err(CamRefusal::Unreadable));
    let later = format!("(version: {}, section: (parts: {{}}, next: 0))", SECTION_VERSION + 1);
    assert_eq!(
        read_section(later.as_bytes()),
        Err(CamRefusal::Newer { found: SECTION_VERSION + 1, reads: SECTION_VERSION })
    );
    // a section whose ids, bodies or counts do not hold is refused where it enters: a section of two parts as written,
    // then one field of its text broken
    let world = World::new();
    let two = vec![
        world.bring(BodyDraw { which: 0, shape: 1, recipe: 0 }),
        world.bring(BodyDraw { which: 2, shape: 1, recipe: 0 }),
    ];
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies: two })).expect("two parts");
    let text = String::from_utf8(applied.change.main.to_vec()).expect("text");
    assert_eq!(read_section(text.as_bytes()), Ok(applied.section.clone()), "the whole section reads");
    let nodes: Vec<&str> = text
        .match_indices("node: ")
        .map(|(at, _)| &text[at + 6..])
        .map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next().unwrap_or(""))
        .collect();
    assert_eq!(nodes.len(), 2, "two bodies in {text}");
    let second_node = text.rfind(&format!("node: {}", nodes[1])).expect("the second node");
    let one_body = format!("{}node: {}{}", &text[..second_node], nodes[0], &text[second_node + 6 + nodes[1].len()..]);
    for broken in [text.replacen("next: 2", "next: 1", 1), one_body, text.replacen("imports: 1", "imports: 0", 1)] {
        assert_ne!(broken, text, "the text was broken");
        assert_eq!(read_section(broken.as_bytes()), Err(CamRefusal::Unreadable), "read: {broken}");
    }
    let written = write_section(&CamSection::default()).expect("written");
    assert_eq!(read_section(&written), Ok(CamSection::default()));
}

#[test]
fn a_copy_not_taken_yet_is_judged_by_its_sources_and_not_applied() {
    let world = World::new();
    let pending =
        |which: usize| Bring { copy: CopyHeld::Pending, ..world.bring(BodyDraw { which, shape: 1, recipe: 0 }) };
    let brought = apply(
        &CamSection::default(),
        &CamOp::Import(ImportAsk { bodies: vec![world.bring(BodyDraw { which: 0, shape: 1, recipe: 0 })] }),
    )
    .expect("brought in");
    let Made::Parts(made) = brought.made else { panic!("parts brought in") };
    let part = made[0];
    // the sources alone: a body not brought in passes, one brought in is refused, one named twice is refused
    let fresh = CamOp::Import(ImportAsk { bodies: vec![pending(1)] });
    assert_eq!(check(&brought.section, &fresh), None);
    assert_eq!(apply(&brought.section, &fresh), Err(CamRefusal::NoShape), "applied with no copy taken");
    let held = CamOp::Import(ImportAsk { bodies: vec![pending(0)] });
    assert_eq!(check(&brought.section, &held), Some(CamRefusal::AlreadyImported { part }));
    let twice = CamOp::Import(ImportAsk { bodies: vec![pending(1), pending(1)] });
    assert_eq!(check(&brought.section, &twice), Some(CamRefusal::Twice));
    // bringing in again with no copy: whether it changed is told when the copy is taken
    let again = CamOp::Reimport(ReimportAsk { part, body: pending(0) });
    assert_eq!(check(&brought.section, &again), None);
    assert_eq!(apply(&brought.section, &again), Err(CamRefusal::NoShape));
}

proptest! {
    /// A SECTION OF VERSION 1 READS AS ITS PARTS LAID IN THE FRAME OF THEIR BODIES: any parts brought in, written now,
    /// then written as version 1 wrote them (no place kept), read back as the same parts, every one placed at the
    /// origin, the ids and counts as they were.
    #[test]
    fn a_section_of_version_one_reads_with_every_part_laid_in_the_frame_of_its_body(
        draws in prop::collection::vec(body_draw(), 1..4),
    ) {
        let world = World::new();
        let mut bodies: Vec<Bring> = Vec::new();
        for draw in draws {
            // a shape of one byte at least: a copy of no bytes is refused as no shape
            let bring = world.bring(BodyDraw { shape: draw.shape * 3 + 1, ..draw });
            if !bodies.iter().any(|held| held.source.shape.of() == bring.source.shape.of()) {
                bodies.push(bring);
            }
        }
        let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies })).expect("brought in");
        let text = String::from_utf8(applied.change.main.to_vec()).expect("text");
        let later = ["setups", "next_setup", "operations", "next_operation", "tools", "next_tool"];
        let fields = [["placed", "extent", "outline", "laid_by"].as_slice(), later.as_slice()].concat();
        let old = common::as_version(&text, &fields, 1);
        prop_assert!(!old.contains("placed"), "the place was not taken out: {old}");
        let read = read_section(old.as_bytes()).expect("a section of version 1 reads");
        prop_assert_eq!(read.parts().count(), applied.section.parts().count());
        for (was, now) in applied.section.parts().zip(read.parts()) {
            prop_assert_eq!(was.id, now.id);
            prop_assert_eq!(was.part.source, now.part.source);
            prop_assert_eq!(was.part.imports, now.part.imports);
            prop_assert_eq!(now.part.placed, qymcad_math::Placement::IDENTITY, "a part of version 1 placed elsewhere");
        }
        prop_assert_eq!(read.next(), applied.section.next(), "the next id moved");
    }
}
