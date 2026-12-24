//! A PART OF 20 x 20 x 10 IN A SETUP OF ITS OWN, its stock 2 mm wider a side and 1 mm higher, and a run of operations
//! over it: what the probes of a run and of a cut by the rest share.

use qymcad_cam::{
    CamSection, CamTool, ContourRecord, FixturesLaid, HeightAt, HeightFrom, OperationDraft, OperationId, OperationKind,
    OperationParts, PartCopyId, Setup, SetupId, SetupLaid, SetupSide, SimAsk, SimOperation, SimParts, Simulation,
    StockStart, simulate,
};
use qymcad_math::{Length, Point2, Point3, Vec3};
use qymcad_mesh::{Floors, HeightField, Mesh, Triangle3};
use qymcad_toolpath::{BlockLeft, Coolant};
use qymcad_value::CellSide;

use super::{brought, chain, span};

/// The part brought in and its setup.
pub(crate) struct Bench {
    /// The section that holds it.
    pub(crate) section: CamSection,
    /// The part.
    pub(crate) part: PartCopyId,
    /// The setup.
    pub(crate) setup: SetupLaid,
}

/// The part in a setup of its own, seen from `side`.
pub(crate) fn bench(side: SetupSide) -> Bench {
    let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 20.0, y: 20.0, z: 10.0 })]);
    let part = held.parts[0];
    let setup = held.section.measured(&Setup { side, ..Setup::of(vec![part]) }).expect("a setup measured");
    Bench { section: held.section, part, setup }
}

/// A height `offset` from the top of the stock.
pub(crate) fn under_stock(offset: f64) -> HeightAt {
    HeightAt { from: HeightFrom::StockTop, offset: Length::mm(offset) }
}

impl Bench {
    /// `kind` cut with `tool` as the row `row` of the plan.
    pub(crate) fn operation(&self, row: u64, tool: CamTool, kind: OperationKind) -> SimOperation {
        let parts = OperationParts::of(&self.section, &kind);
        let asked = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup: SetupId::of_raw(0),
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool,
            kind,
        };
        SimOperation {
            id: OperationId::of_raw(row),
            asked,
            cut: qymcad_cam::CopyCut::Every,
            parts,
            left_top: self.setup.left_top,
            laid: None,
        }
    }

    /// The wall of the part round as the row `row` of the plan, from the top of the stock down through it.
    pub(crate) fn wall(&self, row: u64) -> SimOperation {
        let mill = CamTool::fresh_end_mill();
        let mut record = ContourRecord::of(vec![chain(self.part, 4)], &mill);
        record.heights.bottom = under_stock(-11.0);
        self.operation(row, mill, OperationKind::Contour(record))
    }

    /// A run of `operations` from the stock of the setup.
    pub(crate) fn run(&self, operations: &[SimOperation]) -> Simulation {
        self.run_of(operations, None)
    }

    /// A run of `operations` held against the part `shape`.
    pub(crate) fn run_on(&self, shape: &SimParts, operations: &[SimOperation]) -> Simulation {
        self.run_of(operations, Some(shape))
    }

    fn run_of(&self, operations: &[SimOperation], parts: Option<&SimParts>) -> Simulation {
        simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup: self.setup,
            operations,
            rates: super::rates(),
            parts,
            start: StockStart::OfSetup,
            fixtures: &FixturesLaid::default(),
            nose: None,
            change: None,
        })
        .expect("a run")
    }

    /// The part 20 x 20 in squares of 5, `tops` their heights row by row, as its triangles stand in the setup.
    pub(crate) fn shape(&self, tops: [f32; 16]) -> SimParts {
        let field = HeightField {
            heights: &tops,
            stride: 4,
            columns: 4,
            rows: 4,
            cell: CellSide::new(5.0).expect("a side"),
            corner: Point2 { x: 0.0, y: 0.0 },
            far: Point2 { x: 20.0, y: 20.0 },
            bottom: 0.0,
            floors: Floors::Flat,
        };
        let mesh = Mesh::of_heights(&field).expect("a mesh");
        let stands = |one: Triangle3| Triangle3 { corners: one.corners.map(|corner| self.setup.in_setup(corner)) };
        SimParts { triangles: mesh.placed_triangles().map(stands).collect(), strays: Length::mm(0.0) }
    }

    /// The height left over the place `at` of the part seen from above in the world, under the top of the stock.
    pub(crate) fn under_top(&self, left: &BlockLeft, at: Point2) -> f64 {
        let seen = self.setup.in_setup(Point3 { x: at.x, y: at.y, z: 5.0 }).flat();
        f64::from(left.height_over(seen).expect("a place over the stock")) - self.setup.stock_top()
    }
}
