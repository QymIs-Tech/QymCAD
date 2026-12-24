//! WHERE THE TOOL OF EACH OPERATION IS TOUCHED OFF for its Z zero: whatever is chosen, the cut stands at the same place
//! of the world and its program is measured from the level touched; an operation cut from the zero as set after one
//! touched off elsewhere tells to set the zero back; a face is refused when it is of another copy or looks away, and
//! doubted while the material is still over it; the choice is kept by a file, by a duplicate and not by a template.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, chain, places, span};
use qymcad_cam::{
    Before, CamOp, CamRefusal, CamSection, CamTool, ContourRecord, CopiesAsk, CopiesOrder, CopyCut, FaceRecord, FaceTo,
    FixturesLaid, HeightAt, HeightFrom, Margins, MarginsAsked, NcProgram, OpCopies, OpCut, OpHeights, OpTemplate,
    OpZero, OperationDraft, OperationId, OperationInput, OperationKind, OperationParts, PartCopyId, PathOf,
    ProgramNumber, ProgramOps, RecordOp, RoughWay, RowUse, RowsUseAsk, Setup, SetupAsk, SetupId, SetupLaid, SimAsk,
    SimOperation, Stock, StockStart, SurfaceRecord, SurfaceWay, TemplateStep, TouchDoubt, TouchFace, TouchFault,
    TouchOff, ZeroHeight, apply, laid_path, read_section, simulate, write_section,
};
use qymcad_doc::{NameId, PatternNumbers, RowNumbers};
use qymcad_math::{Length, Plane, Point3, Unit3, Vec2, Vec3, tol};
use qymcad_toolpath::{Coolant, FlatLevels, RunKind, SpindleTurn};

/// The stock over the part, mm: the top of the part at 10, the top of the stock at 16.
const TOP_MARGIN: f64 = 6.0;
/// The top of the part, in the world.
const PART_TOP: f64 = 10.0;
/// The floor of a step of the part, in the world and in the frame of the part.
const STEP: f64 = 4.0;

/// A section of two parts 20 x 20 x 10, the first on a setup whose stock stands `TOP_MARGIN` over it.
struct Bench {
    section: CamSection,
    part: PartCopyId,
    other: PartCopyId,
    setup: SetupId,
}

fn bench(zero_height: ZeroHeight) -> Bench {
    let size = Vec3 { x: 20.0, y: 20.0, z: PART_TOP };
    let held = brought(&[span(Point3::ORIGIN, size), span(Point3 { x: 60.0, y: 0.0, z: 0.0 }, size)]);
    let part = held.parts[0];
    let asked = MarginsAsked { side: Length::mm(2.0), top: Length::mm(TOP_MARGIN), bottom: Length::mm(0.0) };
    let stock = Stock::AroundParts(Margins::new(asked).expect("margins"));
    let ask = SetupAsk::plain(Setup { stock, zero_height, ..Setup::of(vec![part]) });
    let applied = apply(&held.section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
    let qymcad_cam::Made::Setup(setup) = applied.made else { panic!("a setup made") };
    Bench { section: applied.section, part, other: held.parts[1], setup }
}

/// How deep the contour of a probe goes, over the foot of the part.
const DOWN_TO: f64 = 1.0;

impl Bench {
    /// A contour round the part down to `bottom` over its foot, its tool touched off as `zero` asks.
    fn contour(&self, bottom: f64, zero: OpZero) -> OperationDraft {
        let record = ContourRecord::of(vec![chain(self.part, 4)], &CamTool::fresh_end_mill());
        let bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(bottom) };
        let heights = OpHeights { bottom, ..record.heights };
        self.draft(OperationKind::Contour(ContourRecord { heights, ..record }), zero)
    }

    /// A facing down to the top of the part.
    fn facing(&self) -> OperationDraft {
        let record = FaceRecord::of(FaceTo::TopOf(self.part), &CamTool::fresh_end_mill());
        self.draft(OperationKind::Face(record), OpZero::AsSetup)
    }

    fn draft(&self, kind: OperationKind, zero: OpZero) -> OperationDraft {
        OperationDraft {
            setup: self.setup,
            name: None,
            tool: CamTool::fresh_end_mill(),
            kind,
            coolant: Coolant::Off,
            turn: SpindleTurn::Clockwise,
            copies: OpCopies::One,
            zero,
        }
    }

    fn add(&mut self, draft: OperationDraft) -> OperationId {
        let applied = apply(&self.section, &CamOp::Record(RecordOp::AddOperation(Box::new(draft)))).expect("a row");
        let qymcad_cam::Made::Operation(id) = applied.made else { panic!("a row made") };
        self.section = applied.section;
        id
    }

    /// The step of the part at [`STEP`], as a click on it is kept.
    fn step(&self) -> TouchFace {
        let origin = Point3 { x: 5.0, y: 5.0, z: STEP };
        let imports = self.section.part(self.part).expect("the part").imports;
        let face = ron::from_str::<NameId>("(hash: 7)").expect("a name");
        TouchFace { part: self.part, imports, face, plane: Plane { origin, normal: Unit3::Z } }
    }

    fn touch(&self, id: OperationId) -> TouchOff {
        self.touch_at(id, CopyCut::Every)
    }

    /// What is done for the zero before `id` is cut at the copies `cut`.
    fn touch_at(&self, id: OperationId, cut: CopyCut) -> TouchOff {
        self.section.touched_off(self.section.operation(id).expect("the row").zero_in(id), cut).expect("measured")
    }

    fn doubt(&self, id: OperationId) -> Option<TouchDoubt> {
        self.section.touch_doubted(self.section.operation(id).expect("the row").zero_in(id))
    }

    /// The setup as the program of the operation `id` reads it.
    fn to_cut(&self, id: OperationId) -> SetupLaid {
        self.section.measured_to_cut(self.section.operation(id).expect("the row").zero_in(id)).expect("measured")
    }

    /// The path of the operation `id`, in the axes its tool is touched off in.
    fn path(&self, id: OperationId) -> PathOf {
        let op = self.section.operation(id).expect("the row");
        let tool = self.section.tool(op.tool).expect("its tool");
        let parts = OperationParts::of(&self.section, &op.kind);
        laid_path(
            OperationInput {
                kind: &op.kind,
                tool,
                setup: self.to_cut(id),
                parts: &parts,
                turn: op.turn,
                found: qymcad_cam::StockFound::AsSetup,
            },
            &op.copies,
            &|| false,
        )
        .expect("a path")
    }

    /// The operation `id` as a run of the setup takes it, its path `laid` or left to the run.
    fn in_a_run(&self, id: OperationId, laid: Option<PathOf>) -> SimOperation {
        let op = self.section.operation(id).expect("the row");
        SimOperation {
            id,
            asked: OperationDraft {
                setup: op.setup,
                name: op.name.clone(),
                tool: self.section.tool(op.tool).expect("its tool").clone(),
                kind: op.kind.clone(),
                coolant: op.coolant,
                turn: op.turn,
                copies: op.copies.clone(),
                zero: op.zero,
            },
            cut: CopyCut::Every,
            parts: OperationParts::of(&self.section, &op.kind),
            left_top: self.to_cut(id).left_top,
            laid: laid.map(std::sync::Arc::new),
        }
    }

    /// The heights of the stock a run of `operations` leaves.
    fn left_by(&self, operations: &[SimOperation]) -> Vec<f32> {
        let setup = self.section.measured(self.section.setup(self.setup).expect("the setup")).expect("measured");
        let run = simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup,
            operations,
            rates: common::rates(),
            parts: None,
            start: StockStart::OfSetup,
            fixtures: &FixturesLaid::default(),
            nose: None,
            change: None,
        })
        .expect("a run");
        let left = run.stock_at(run.total(), None);
        left.left().tiles().iter().flat_map(|tile| tile.heights().to_vec()).collect()
    }

    /// The lowest the operation `id` cuts at.
    fn lowest(&self, id: OperationId) -> Lowest {
        let path = self.path(id);
        let low = |levels: Vec<f64>| levels.into_iter().fold(f64::INFINITY, f64::min);
        let cuts = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
        Lowest {
            from_zero: low(cuts.flat_map(|run| run.points).map(|at| at.z).collect()),
            world: low(places(&path, RunKind::Cut).iter().map(|at| at.z).collect()),
        }
    }

    /// The zero of the setup as it is set, in the world.
    fn as_set(&self) -> f64 {
        self.section.measured(self.section.setup(self.setup).expect("the setup")).expect("measured").zero.z
    }
}

/// The lowest a cut goes, in its program and in the world.
struct Lowest {
    from_zero: f64,
    world: f64,
}

/// Whether nothing stands between two levels.
fn none(between: f64) -> bool {
    between.abs() <= tol::WELD.mm
}

#[test]
fn whatever_an_operation_is_touched_off_on_it_cuts_one_place_and_counts_from_the_level_touched() {
    for by_setup in [ZeroHeight::AsSet, ZeroHeight::OnFaced] {
        let mut bench = bench(by_setup);
        bench.add(bench.facing());
        let as_set = bench.as_set();
        let setup_says = match by_setup {
            ZeroHeight::AsSet => as_set,
            ZeroHeight::OnFaced => PART_TOP,
        };
        let cases = [
            (OpZero::AsSetup, setup_says),
            (OpZero::AsSet, as_set),
            (OpZero::OnFaced, PART_TOP),
            (OpZero::OnFace(bench.step()), STEP),
        ];
        for (zero, level) in cases {
            let id = bench.add(bench.contour(DOWN_TO, zero));
            let low = bench.lowest(id);
            assert!(none(low.world - DOWN_TO), "{by_setup:?}, {zero:?}: the cut moved to {} in the world", low.world);
            assert!(
                none(low.from_zero - (DOWN_TO - level)),
                "{by_setup:?}, {zero:?}: the program goes to {}",
                low.from_zero
            );
        }
    }
}

/// A PATH LAID FROM A ZERO OF ITS OWN CUTS IN A RUN WHERE THE RUN'S OWN PATH DOES: a facing, then a contour touched off
/// on the floor it left or on a step of the part, its path given as the view shows it - the stock left is that of the
/// run that computes every path itself.
#[test]
fn a_run_given_a_path_laid_from_another_zero_leaves_the_stock_of_the_run_that_lays_its_own() {
    for zero in [OpZero::AsSetup, OpZero::OnFaced, OpZero::OnFace(bench(ZeroHeight::AsSet).step())] {
        let mut bench = bench(ZeroHeight::AsSet);
        let rows = [bench.facing(), bench.contour(DOWN_TO, zero)].map(|draft| bench.add(draft));
        let own = bench.left_by(&rows.map(|id| bench.in_a_run(id, None)));
        let given = bench.left_by(&rows.map(|id| bench.in_a_run(id, Some(bench.path(id)))));
        assert_eq!(own.len(), given.len(), "{zero:?}: another grid");
        let off = own.iter().zip(&given).map(|(one, other)| (one - other).abs()).fold(0.0, f32::max);
        // the heights are single: 1e-3 mm is far under a step of the zero and far over their rounding
        assert!(off < 1e-3, "{zero:?}: the stock stands {off} mm off");
    }
}

#[test]
fn an_operation_from_the_zero_as_set_after_one_touched_off_elsewhere_tells_to_set_it_back() {
    let mut bench = bench(ZeroHeight::AsSet);
    let first = bench.add(bench.contour(6.0, OpZero::AsSetup));
    let on_step = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
    let bare = bench.add(bench.contour(DOWN_TO, OpZero::AsSetup));
    bench.add(bench.facing());
    let faced = bench.add(bench.contour(DOWN_TO, OpZero::AsSet));
    let on_faced = bench.add(bench.contour(DOWN_TO, OpZero::OnFaced));
    let as_set = bench.as_set();
    assert_eq!(bench.touch(first), TouchOff::AsSet, "nothing moved the zero before it");
    let TouchOff::OnFace { level } = bench.touch(on_step) else { panic!("touched off on the step") };
    assert!(none(level - (STEP - as_set)), "the step stands at {level} over the zero as set");
    assert_eq!(bench.touch(bare), TouchOff::SetBack { faced: None });
    let TouchOff::SetBack { faced: Some(level) } = bench.touch(faced) else { panic!("set back on the faced floor") };
    assert!(none(level - (PART_TOP - as_set)), "the faced floor stands at {level} over the zero as set");
    assert_eq!(bench.touch(on_faced), TouchOff::OnFaced);
    // the one that moved the zero left out of the work: nothing to set back
    let leave = RowsUseAsk { rows: vec![on_step], used: RowUse::Suppressed };
    bench.section = apply(&bench.section, &CamOp::Record(RecordOp::UseRows(leave))).expect("a row left out").section;
    assert_eq!(bench.touch(bare), TouchOff::AsSet);
}

#[test]
fn operations_cut_copy_by_copy_tell_to_set_back_the_zero_the_copy_before_moved() {
    for order in [CopiesOrder::WholePart, CopiesOrder::EachOperation] {
        let mut bench = bench(ZeroHeight::AsSet);
        let first = bench.add(bench.contour(6.0, OpZero::AsSetup));
        let on_step = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
        let row = RowNumbers { count: 3, step: Vec2 { x: 0.0, y: 40.0 } };
        let copies = OpCopies::Laid(PatternNumbers::Linear { first: row, second: None });
        let ask = CopiesAsk { rows: vec![first, on_step], copies, order };
        bench.section = apply(&bench.section, &CamOp::Record(RecordOp::ChangeCopies(ask))).expect("copies").section;
        let after = bench.add(bench.contour(DOWN_TO, OpZero::AsSetup));
        let back = TouchOff::SetBack { faced: None };
        for one in bench.section.cuts_in(bench.setup) {
            let said = bench.touch_at(one.operation, one.cut);
            if one.operation == on_step {
                assert!(matches!(said, TouchOff::OnFace { .. }), "{one:?}: {said:?}");
                continue;
            }
            // the first operation finds the zero moved at every copy but the first; the one after both always
            let moved = one.operation == after || matches!(one.cut, CopyCut::At(copy) if copy > 0);
            assert_eq!(said, if moved { back } else { TouchOff::AsSet }, "{order:?}: {one:?}");
        }
        // the row of the sheet stands for all its copies
        let of_row = if order == CopiesOrder::WholePart { back } else { TouchOff::AsSet };
        assert_eq!(bench.touch(first), of_row, "{order:?}");
    }
}

/// A PROGRAM OF SOME OF THE OPERATIONS CUTS THEM WHEN THE SETUP DOES: with any of three left out - two cut by whole
/// parts, one between them or not, the last touched off on a face - every file of the program tells what is done for
/// the zero as it is found then, and the files run in the order of the setup.
#[test]
fn a_program_of_some_operations_tells_of_the_zero_as_the_whole_setup_leaves_it() {
    for between_copied in [false, true] {
        let mut bench = bench(ZeroHeight::AsSet);
        let first = bench.add(bench.contour(6.0, OpZero::AsSetup));
        let between = bench.add(bench.contour(5.0, OpZero::AsSetup));
        let on_step = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
        let row = RowNumbers { count: 2, step: Vec2 { x: 0.0, y: 40.0 } };
        let copies = OpCopies::Laid(PatternNumbers::Linear { first: row, second: None });
        let rows = if between_copied { vec![first, between, on_step] } else { vec![first, on_step] };
        let ask = CopiesAsk { rows, copies, order: CopiesOrder::WholePart };
        bench.section = apply(&bench.section, &CamOp::Record(RecordOp::ChangeCopies(ask))).expect("copies").section;
        let whole = bench.section.cuts_in(bench.setup);
        let number = ProgramNumber::new(1000).expect("a number");
        let program =
            NcProgram { name: None, setup: bench.setup, ops: ProgramOps::Chosen(vec![first, on_step]), number };
        let made = apply(&bench.section, &CamOp::Record(RecordOp::AddProgram(program))).expect("a program").section;
        let plans = made.program_plans();
        let files: Vec<OpCut> =
            plans[0].files.iter().map(|file| OpCut { operation: file.operation, cut: file.cut }).collect();
        let wanted: Vec<OpCut> = whole.into_iter().filter(|one| one.operation != between).collect();
        assert_eq!(files, wanted, "the operation between copied: {between_copied}");
        // cut copy by copy the first one finds the zero moved at the second copy
        let back = files.iter().filter(|one| {
            one.operation == first && bench.touch_at(one.operation, one.cut) == TouchOff::SetBack { faced: None }
        });
        assert_eq!(back.count(), usize::from(between_copied), "the operation between copied: {between_copied}");
        // one of them alone has nothing between its copies: one file for every copy
        let alone = ProgramOps::Chosen(vec![first]);
        let program = NcProgram { name: None, setup: bench.setup, ops: alone, number };
        let made = apply(&bench.section, &CamOp::Record(RecordOp::AddProgram(program))).expect("a program").section;
        let cuts: Vec<CopyCut> = made.program_plans()[0].files.iter().map(|file| file.cut).collect();
        assert_eq!(cuts, [CopyCut::Every], "the operation between copied: {between_copied}");
    }
}

#[test]
fn a_face_with_the_material_over_it_is_doubted_until_a_cut_leaves_a_floor_at_it() {
    let mut bench = bench(ZeroHeight::AsSet);
    let first = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
    assert_eq!(bench.doubt(first), Some(TouchDoubt::Covered), "nothing is cut before it");
    let short = bench.add(bench.contour(STEP + 1.0, OpZero::AsSetup));
    bench.section =
        apply(&bench.section, &CamOp::Record(RecordOp::RemoveRows(vec![first]))).expect("the row taken out").section;
    let over = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
    assert_eq!(bench.doubt(over), Some(TouchDoubt::Covered), "a cut that stops 1 mm over the face uncovers it");
    let past = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
    assert_eq!(bench.doubt(past), Some(TouchDoubt::Covered), "a cut running past the face uncovers what lies on it");
    bench.add(bench.contour(STEP, OpZero::AsSetup));
    let after = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
    assert_eq!(bench.doubt(after), None, "a cut that leaves its floor at the face leaves it covered");
    let of_plan: Vec<OperationId> = bench.section.touches_doubted().iter().map(|one| one.operation).collect();
    assert_eq!(of_plan, [over, past], "the plan doubts other operations than its rows");
    assert_eq!(bench.doubt(short), None, "an operation touched off on no face is doubted");
    // a face over the floor of a facing is cut away
    let mut high = bench.step();
    high.plane.origin.z = PART_TOP + 2.0;
    bench.add(bench.facing());
    let gone = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(high)));
    assert_eq!(bench.doubt(gone), Some(TouchDoubt::CutAway));
}

#[test]
fn a_floor_is_bared_by_a_roughing_that_cuts_it_clean_and_by_no_other_cut_over_the_surface() {
    let mill = CamTool::fresh_end_mill();
    let foot = SurfaceRecord::bottom_under(Length::mm(PART_TOP - DOWN_TO));
    let over = SurfaceRecord::bottom_under(Length::mm(PART_TOP - STEP - 1.0));
    let clean = Length::mm(0.0);
    let rough = |leave: Length, bottom: HeightAt, change: fn(&mut RoughWay)| {
        let SurfaceWay::Rough(mut way) = SurfaceWay::rough(&mill) else { panic!("a roughing") };
        change(&mut way);
        let record = SurfaceRecord::of(Vec::new(), SurfaceWay::Rough(way));
        SurfaceRecord { leave, heights: OpHeights { bottom, ..record.heights }, ..record }
    };
    let waterline = SurfaceRecord::of(Vec::new(), SurfaceWay::waterline(&mill));
    let waterline = SurfaceRecord { heights: OpHeights { bottom: foot, ..waterline.heights }, ..waterline };
    let covered = Some(TouchDoubt::Covered);
    for (record, doubt, why) in [
        (rough(clean, foot, |_| {}), None, "cut clean"),
        (rough(Length::mm(0.5), foot, |way| way.leave_floors = Some(Length::mm(0.0))), None, "its floors clean"),
        (rough(Length::mm(0.5), foot, |_| {}), covered, "half a millimetre left"),
        (rough(clean, foot, |way| way.flats = FlatLevels::Passed), covered, "the floors have no layers"),
        (rough(clean, over, |_| {}), covered, "stopped over it"),
        (waterline, covered, "a finishing"),
    ] {
        let mut bench = bench(ZeroHeight::AsSet);
        let record = SurfaceRecord { parts: vec![bench.part], ..record };
        bench.add(bench.draft(OperationKind::Surface(record), OpZero::AsSetup));
        let after = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(bench.step())));
        assert_eq!(bench.doubt(after), doubt, "{why}");
    }
}

#[test]
fn a_face_looking_away_or_of_another_part_or_copy_is_refused_and_the_material_of_its_setup_is_still_read() {
    let mut bench = bench(ZeroHeight::AsSet);
    let step = bench.step();
    for normal in [Unit3::Z.reversed(), Unit3::X] {
        let away = TouchFace { plane: Plane { normal, ..step.plane }, ..step };
        let id = bench.add(bench.contour(DOWN_TO, OpZero::OnFace(away)));
        let refused = Err(CamRefusal::TouchFace { fault: TouchFault::NotUp });
        assert_eq!(bench.section.measured_to_cut(bench.section.operation(id).expect("the row").zero_in(id)), refused);
        let found = bench.section.setups_found();
        let found = found[&id].as_ref().expect("the material left is read without the face");
        assert_eq!(found.to_cut, refused);
        assert_eq!(found.found, bench.section.measured_before(bench.setup, Before::Op(id)).expect("measured"));
    }
    let refusal = |face| {
        let ask = CamOp::Record(RecordOp::AddOperation(Box::new(bench.contour(DOWN_TO, OpZero::OnFace(face)))));
        apply(&bench.section, &ask).expect_err("the face taken")
    };
    let of_other = refusal(TouchFace { part: bench.other, ..step });
    assert_eq!(of_other, CamRefusal::PartNotInSetup { part: bench.other, setup: bench.setup });
    let of_later = refusal(TouchFace { imports: step.imports + 1, ..step });
    assert_eq!(of_later, CamRefusal::TouchFace { fault: TouchFault::OtherCopy });
}

#[test]
fn the_choice_is_read_back_from_a_file_unwritten_where_the_setup_says_it_and_a_template_forgets_a_face() {
    let step = bench(ZeroHeight::AsSet).step();
    for zero in [OpZero::AsSetup, OpZero::AsSet, OpZero::OnFaced, OpZero::OnFace(step)] {
        let mut bench = bench(ZeroHeight::AsSet);
        let id = bench.add(bench.contour(DOWN_TO, zero));
        let bytes = write_section(&bench.section).expect("written");
        let text: String = String::from_utf8_lossy(&bytes).split_whitespace().collect();
        let read = read_section(&bytes).expect("read");
        assert_eq!(read.operation(id).map(|op| op.zero), Some(zero), "{zero:?}");
        for word in ["AsSetup", "OnFaced", "OnFace("] {
            let of_it = format!("{zero:?}").starts_with(word) && word != "AsSetup";
            assert_eq!(text.contains(&format!("zero:{word}")), of_it, "{zero:?}: {word}");
        }
        let name = qymcad_toolpath::RecordName::Typed("Round".to_owned());
        let template = OpTemplate::of_rows(&bench.section, &[id], name).expect("a template");
        let [TemplateStep::Operation(step)] = template.steps() else { panic!("one step") };
        let kept = if zero.face().is_some() { OpZero::AsSetup } else { zero };
        assert_eq!(step.zero, kept, "{zero:?}");
    }
}
