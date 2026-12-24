//! THE STOCK LEFT ROUND A CONTOUR: a square part of 20 x 20 x 10 cut round from a standing bar wider than its diagonal
//! leaves thin walls of it beside the flats when it is cut one kerf wide - the run without a machine shows them and the
//! contour says how thick they are - and none with passes aside to the edge of the stock. A contour kept by a file of
//! before is cut along its walls alone, as it was.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, chain, rates, span};
use qymcad_cam::{
    BarAxis, BarEnds, BarOwn, BarSizes, CamRefusal, CamTool, ContourRecord, ContourSide, FixturesLaid, HeightAt,
    HeightFrom, OpCopies, OperationDraft, OperationId, OperationInput, OperationKind, OperationParts, RoundBar, Setup,
    SetupId, SetupLaid, SimAsk, SimOperation, Stock, StockForm, StockStart, laid_path, operation_path, simulate,
    thin_walls_left,
};
use qymcad_doc::{PatternNumbers, RowNumbers};
use qymcad_math::{Length, Point3, Vec2, Vec3, tol};
use qymcad_toolpath::{CellAt, Coolant, SpindleTurn};

/// The bar the part is cut from, mm: past its diagonal of 28.3, a flat of it 7 mm in from the edge at its middle.
const BAR: f64 = 34.0;

/// The part in its setup and the contour round it.
struct Cut {
    setup: SetupLaid,
    parts: OperationParts,
    tool: CamTool,
    record: ContourRecord,
}

/// The part cut round from a bar `across`, with passes `aside` apart.
fn cut(across: f64, aside: Option<f64>) -> Cut {
    let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 20.0, y: 20.0, z: 10.0 })]);
    let part = held.parts[0];
    let own =
        BarOwn { diameter: Length::mm(across), length: Length::mm(12.0), ends: BarEnds::TopOver(Length::mm(1.0)) };
    let stock = Stock::Bar(RoundBar::new(BarAxis::Z, BarSizes::Own(own)).expect("a bar"));
    let setup = held.section.measured(&Setup { stock, ..Setup::of(vec![part]) }).expect("a setup measured");
    assert_eq!(setup.form, StockForm::Bar(BarAxis::Z), "GUARD: the stock is a standing bar");
    let tool = CamTool::fresh_end_mill();
    let mut record = ContourRecord::of(vec![chain(part, 4)], &tool);
    record.heights.bottom = HeightAt { from: HeightFrom::StockTop, offset: Length::mm(-12.0) };
    record.aside = aside.map(Length::mm);
    let parts = OperationParts::of(&held.section, &OperationKind::Contour(record.clone()));
    Cut { setup, parts, tool, record }
}

impl Cut {
    /// How thick the thin walls it leaves are told to be.
    fn told(&self) -> Option<f64> {
        let kind = OperationKind::Contour(self.record.clone());
        let input = OperationInput {
            kind: &kind,
            tool: &self.tool,
            setup: self.setup,
            parts: &self.parts,
            turn: SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        };
        thin_walls_left(input).expect("the contour weighed").map(|thick| thick.mm)
    }

    /// How much of the stock the run leaves farther than two of its cells from the walls of the part, mm^3.
    fn left_outside(&self) -> f64 {
        let asked = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: OpCopies::One,
            setup: SetupId::of_raw(0),
            name: None,
            coolant: Coolant::Off,
            turn: SpindleTurn::Clockwise,
            tool: self.tool.clone(),
            kind: OperationKind::Contour(self.record.clone()),
        };
        let row = SimOperation {
            id: OperationId::of_raw(1),
            asked,
            parts: self.parts.clone(),
            left_top: self.setup.left_top,
            laid: None,
            cut: qymcad_cam::CopyCut::Every,
        };
        let run = simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup: self.setup,
            operations: &[row],
            rates: rates(),
            parts: None,
            start: StockStart::OfSetup,
            fixtures: &FixturesLaid::default(),
            nose: None,
            change: None,
        })
        .expect("a run");
        assert!(run.left_out().is_empty(), "the contour is not cut: {:?}", run.left_out());
        let end = run.stock_at(run.total(), None);
        let grid = end.left().grid();
        let floor = f64::from(end.left().bottom());
        let side = grid.cell().size();
        let half = 10.0 + 2.0 * side;
        let middle = self.setup.block.centre();
        let cells = (0..grid.rows()).flat_map(|row| (0..grid.columns()).map(move |column| CellAt { column, row }));
        let outside = cells.filter(|at| {
            let p = grid.middle_of(*at);
            (p.x - middle.x).abs() > half || (p.y - middle.y).abs() > half
        });
        let heights = outside.filter_map(|at| end.left().height(at));
        heights.map(|top| (f64::from(top) - floor).max(0.0) * side * side).sum()
    }
}

#[test]
fn a_contour_from_a_bar_leaves_thin_walls_with_one_pass_and_none_with_passes_to_the_edge_of_the_stock() {
    let one = cut(BAR, None);
    // half the bar less half the part less the kerf of the 6 mm cutter
    let thick = BAR / 2.0 - 10.0 - 6.0;
    let told = one.told().expect("the thin walls are not told");
    assert!((told - thick).abs() <= tol::SAG_MAX.mm, "told {told} mm, {thick} stands");
    assert!(one.left_outside() > 10.0, "GUARD: one pass leaves nothing round the part");
    for stepover in [1.2, 2.4, 3.0] {
        let many = cut(BAR, Some(stepover));
        assert_eq!(many.told(), None, "thin walls are told with passes aside");
        let left = many.left_outside();
        assert!(left < 1e-6, "{left} mm^3 of the bar stay round the part with passes {stepover} apart");
    }
}

#[test]
fn a_bar_the_kerf_clears_and_one_it_stays_within_leave_no_thin_wall_to_tell() {
    // 28.4: the flats stand 4.2 in from the edge, the kerf takes 6; 60: the corners stand 15.9 in from it
    for across in [28.4, 60.0] {
        assert_eq!(cut(across, None).told(), None, "a bar {across} across");
    }
}

#[test]
fn a_contour_with_no_word_of_passes_aside_is_read_as_one_pass_and_written_as_it_was() {
    let one = cut(BAR, None);
    let text = ron::to_string(&one.record).expect("written");
    assert!(!text.contains("aside"), "a contour of one pass says something new in its file: {text}");
    let read: ContourRecord = ron::from_str(&text).expect("read");
    assert_eq!(read, one.record);
    let many = cut(BAR, Some(2.4));
    let read: ContourRecord = ron::from_str(&ron::to_string(&many.record).expect("written")).expect("read");
    assert_eq!(read, many.record, "the passes aside are lost by a file");
    let path = |cut: &Cut| {
        let kind = OperationKind::Contour(cut.record.clone());
        let input = OperationInput {
            kind: &kind,
            tool: &cut.tool,
            setup: cut.setup,
            parts: &cut.parts,
            turn: SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        };
        operation_path(input, &|| false).expect("a path")
    };
    assert_ne!(path(&one), path(&many), "GUARD: the passes aside change no path");
}

#[test]
fn a_contour_that_clears_the_stock_to_its_edge_is_not_cut_at_copies_and_one_of_one_pass_is() {
    let row = RowNumbers { count: 2, step: Vec2 { x: 40.0, y: 0.0 } };
    let two = OpCopies::Laid(PatternNumbers::Linear { first: row, second: None });
    let laid_on = |side, aside, copies: &OpCopies| {
        let mut cut = cut(BAR, aside);
        cut.record.side = side;
        let kind = OperationKind::Contour(cut.record.clone());
        let input = OperationInput {
            kind: &kind,
            tool: &cut.tool,
            setup: cut.setup,
            parts: &cut.parts,
            turn: SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        };
        laid_path(input, copies, &|| false).err()
    };
    let laid = |aside, copies: &OpCopies| laid_on(ContourSide::Outside, aside, copies);
    assert_eq!(laid(Some(2.4), &two), Some(CamRefusal::AsideCopied));
    assert_eq!(laid(Some(2.4), &OpCopies::One), None);
    assert_eq!(laid(None, &two), None);
    // inside a window there are no passes aside, whatever is asked
    assert_eq!(laid_on(ContourSide::Inside, Some(2.4), &two), None);
}
