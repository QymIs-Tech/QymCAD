//! THE CUTS OF A SHEET MADE THICKER OR THINNER: a pocket over the sketches of two sheets goes through each, and the one
//! brought in again of another thickness is cut through it still, the other and a bottom typed elsewhere left as they
//! were. A pocket kept by a file with bottoms not one to each of its curves is refused.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::sync::Arc;

use common::{bring_of, chain, span};
use qymcad_cam::{
    CamOp, CamSection, CamTool, CopiesOrder, CopyHeld, CurvesFrom, CurvesTaken, HeightAt, HeightFrom, ImportAsk, Made,
    OpCopies, OpZero, OperationDraft, OperationId, OperationKind, PartCopyId, PartSource, PocketRecord, RecordOp,
    ReimportAsk, Setup, SetupAsk, ShapeSource, SheetSource, SketchSource, apply, runs_print,
};
use qymcad_doc::{ComponentRec, Id, IdAlloc, SketchRec};
use qymcad_math::{Bits128, Length, Point3, Vec3, tol};
use qymcad_toolpath::{Coolant, SpindleTurn};

/// Two sketches of one component, a sheet of each brought in and both set up.
struct TwoSheets {
    section: CamSection,
    component: Id<ComponentRec>,
    sketches: [Id<SketchRec>; 2],
    parts: [PartCopyId; 2],
}

/// The sheet of a sketch, and how thick, mm.
#[derive(Clone, Copy)]
struct SheetOf {
    component: Id<ComponentRec>,
    sketch: Id<SketchRec>,
    thick: f64,
}

/// The body of `sheet` brought in, its print by its thickness.
fn bring(sheet: SheetOf) -> qymcad_cam::Bring {
    let SheetOf { component, sketch, thick } = sheet;
    let source = SheetSource::new(sketch, Length::mm(thick)).expect("a sheet");
    let extent = span(Point3 { x: 0.0, y: 0.0, z: -thick }, Vec3 { x: 20.0, y: 20.0, z: thick });
    let recipe = Bits128::of(u128::from(thick.to_bits()));
    let copy = CopyHeld::Taken(qymcad_doc::SideFile::new(Arc::from(thick.to_le_bytes())));
    qymcad_cam::Bring { recipe, copy, ..bring_of(PartSource { component, shape: ShapeSource::Sheet(source) }, extent) }
}

fn two_sheets(thick: [f64; 2]) -> TwoSheets {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let sketches = [ids.fresh(), ids.fresh()];
    let bodies = [0, 1].map(|at| bring(SheetOf { component, sketch: sketches[at], thick: thick[at] })).to_vec();
    let brought =
        apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies, unseen: Vec::new() })).expect("brought in");
    let Made::Parts(parts) = brought.made else { panic!("parts brought in") };
    let parts = [parts[0], parts[1]];
    TwoSheets { section: brought.section, component, sketches, parts }
}

impl TwoSheets {
    /// The square of the sketch `at` on its sheet.
    fn drawn(&self, at: usize) -> CurvesTaken {
        let square = chain(self.parts[at], 4);
        let print = runs_print(square.plane, &square.runs);
        CurvesTaken {
            from: CurvesFrom::Sketch(SketchSource { sketch: self.sketches[at], picks: Vec::new(), print }),
            ..square
        }
    }

    /// A pocket over both sketches down to `down` under each, on one setup.
    fn pocket(&mut self, down: [f64; 2]) -> OperationId {
        let ask = SetupAsk::plain(Setup::of(self.parts.to_vec()));
        let made = apply(&self.section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
        let Made::Setup(setup) = made.made else { panic!("a setup made") };
        let tool = CamTool::fresh_end_mill();
        let mut record = PocketRecord::of(vec![self.drawn(0), self.drawn(1)], &tool);
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-down[0]) };
        if (down[0] - down[1]).abs() > tol::SAME_POINT.mm {
            record.bottoms = down.map(|down| Length::mm(-down)).to_vec();
        }
        let draft = OperationDraft {
            setup,
            name: None,
            tool,
            kind: OperationKind::Pocket(record),
            coolant: Coolant::Off,
            turn: SpindleTurn::Clockwise,
            copies: OpCopies::One,
            zero: OpZero::AsSetup,
        };
        let made = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(Box::new(draft)))).expect("a pocket");
        let Made::Operation(id) = made.made else { panic!("a pocket made") };
        self.section = made.section;
        id
    }

    /// The sheet `at` brought in again `thick` thick.
    fn made(&mut self, at: usize, thick: f64) {
        let body = bring(SheetOf { component: self.component, sketch: self.sketches[at], thick });
        let ask = ReimportAsk { part: self.parts[at], body };
        self.section = apply(&self.section, &CamOp::Reimport(Box::new(ask))).expect("brought in again").section;
    }

    /// How deep the pocket `id` goes under each sketch.
    fn deep(&self, id: OperationId) -> [f64; 2] {
        let op = self.section.operation(id).expect("the pocket");
        assert_eq!(op.order, CopiesOrder::EachOperation, "GUARD: a plain operation");
        [0, 1].map(|at| -op.kind.bottom_over(at).expect("its bottom").offset.mm)
    }
}

/// The sheets, how deep they are cut, which is made how thick, and how deep they are cut then.
struct Case {
    thick: [f64; 2],
    down: [f64; 2],
    changed: usize,
    now: f64,
    then: [f64; 2],
}

#[test]
fn a_pocket_through_two_sheets_goes_through_the_one_made_thicker_and_leaves_the_other_as_deep() {
    let cases = [
        // one bottom through both parts in two, and one of its own moves alone
        Case { thick: [3.0, 3.0], down: [3.0, 3.0], changed: 1, now: 8.0, then: [3.0, 8.0] },
        Case { thick: [3.0, 3.0], down: [3.0, 3.0], changed: 0, now: 2.0, then: [2.0, 3.0] },
        Case { thick: [3.0, 8.0], down: [3.0, 8.0], changed: 1, now: 6.0, then: [3.0, 6.0] },
        Case { thick: [3.0, 8.0], down: [3.0, 8.0], changed: 1, now: 3.0, then: [3.0, 3.0] },
        // a bottom short of the far side is no cut through
        Case { thick: [3.0, 8.0], down: [1.5, 4.0], changed: 1, now: 6.0, then: [1.5, 4.0] },
        // as deep as the other sheet is thick, it goes not through its own
        Case { thick: [3.0, 8.0], down: [3.0, 3.0], changed: 1, now: 6.0, then: [3.0, 3.0] },
    ];
    for Case { thick, down, changed, now, then } in cases {
        let mut sheets = two_sheets(thick);
        let id = sheets.pocket(down);
        sheets.made(changed, now);
        let got = sheets.deep(id);
        let near = got.iter().zip(then).all(|(got, wanted)| (got - wanted).abs() < 1e-9);
        assert!(near, "{thick:?} cut {down:?}, {changed} made {now}: {got:?}, not {then:?}");
    }
}

#[test]
fn a_pocket_of_bottoms_not_one_to_each_of_its_curves_is_not_read() {
    let sheets = two_sheets([3.0, 8.0]);
    let of = |bottoms: &[f64]| {
        let mut record = PocketRecord::of(vec![sheets.drawn(0), sheets.drawn(1)], &CamTool::fresh_end_mill());
        record.bottoms = bottoms.iter().map(|down| Length::mm(-down)).collect();
        let text = ron::to_string(&record).expect("written");
        ron::from_str::<PocketRecord>(&text).map(|read| read == record)
    };
    for kept in [&[][..], &[3.0, 8.0]] {
        assert_eq!(of(kept).ok(), Some(true), "{kept:?}");
    }
    for unlike in [&[3.0][..], &[3.0, 8.0, 1.0]] {
        let refused = of(unlike).expect_err("read");
        assert!(refused.to_string().contains("one to each"), "{unlike:?}: {refused}");
    }
}
