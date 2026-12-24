//! A RUN ON MANY THREADS IS THE RUN ON ONE: its events, its time, the stock at any time of it and the work it took,
//! over a part cut by layers and by rows and held against its shape.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::sync::Arc;

use common::solid::{HEIGHTS, SIDE, heights_solid};
use common::{Brought, brought, of_every_way, span};
use qymcad_cam::{
    CopyCut, FixturesLaid, OpCopies, OpZero, OperationDraft, OperationId, OperationKind, OperationParts, PartMesh,
    Setup, SetupId, SimAsk, SimOperation, SimParts, Simulation, StockStart, SurfaceWay, simulate,
};
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_math::{Length, Point3, Vec3};
use qymcad_mesh::{Built, Mesh, Triangle3};
use qymcad_threads::{ThreadBudget, ThreadCount, ThreadPool};
use qymcad_toolpath::{Coolant, SpindleTurn};

/// How far over the part the shape stands that the cuts are held against, mm: more than the rows may stray from it and
/// than a slope is let down where the shape is drawn in by a cell, so the rows are told to go into it.
const OVER: f64 = 1.0;

/// How high the part is, mm.
const HIGH: f64 = 12.0;

/// A part of steps going up from corner to corner.
fn steps() -> Mesh {
    let height =
        |k: usize| 4.0 + 8.0 * qymcad_value::real((k % HEIGHTS) + (k / HEIGHTS)) / qymcad_value::real(2 * HEIGHTS);
    heights_solid(&(0..HEIGHTS * HEIGHTS).map(height).collect::<Vec<_>>())
}

/// The part roughed and finished by rows, and the shape it is held against.
struct Asked {
    setup: qymcad_cam::SetupLaid,
    operations: Vec<SimOperation>,
    shape: SimParts,
}

fn asked() -> Asked {
    let Brought { section, parts } = brought(&[span(Point3::ORIGIN, Vec3 { x: SIDE, y: SIDE, z: HIGH })]);
    let part = parts[0];
    let setup = section.measured(&Setup::of(vec![part])).expect("a setup measured");
    let built = Arc::new(Built::new(steps(), Vec::new(), Vec::new()).expect("a body"));
    let mesh = PartMesh { part, built: Arc::clone(&built), strays: Length::mm(0.0) };
    let ways = of_every_way(part).into_iter();
    let cut = ways.filter(|cut| matches!(cut.record.way, SurfaceWay::Rough(_) | SurfaceWay::Parallel(_)));
    let operation = |row: u64, mut cut: common::SurfaceBy| {
        // down to the foot of the part: a new cut stops at its top
        cut.record.heights.bottom.offset = Length::mm(-HIGH);
        let kind = OperationKind::Surface(cut.record);
        SimOperation {
            id: OperationId::of_raw(row),
            cut: CopyCut::Every,
            parts: OperationParts::of(&section, &kind).meshed(vec![mesh.clone()]),
            left_top: setup.left_top,
            laid: None,
            asked: OperationDraft {
                zero: OpZero::AsSetup,
                copies: OpCopies::One,
                setup: SetupId::of_raw(0),
                name: None,
                coolant: Coolant::Off,
                turn: SpindleTurn::Clockwise,
                tool: cut.tool,
                kind,
            },
        }
    };
    // the last of them is laid already, as the view shows it
    let mut operations: Vec<SimOperation> = (1..).zip(cut).map(|(row, cut)| operation(row, cut)).collect();
    let last = operations.last_mut().expect("a cut");
    last.laid = Some(common::path_shown(setup, last));
    let placed = section.part(part).expect("the part").placed.then(setup.frame.inverse());
    let over = |at: Point3| Point3 { z: at.z + OVER, ..at };
    let raised = |one: Triangle3| Triangle3 { corners: one.moved(placed).corners.map(over) };
    let triangles = built.mesh().placed_triangles().map(raised).collect();
    Asked { setup, operations, shape: SimParts { triangles, strays: Length::mm(0.0) } }
}

/// The run of `asked` on `threads` and its work.
fn run(asked: &Asked, threads: Option<&ThreadBudget>) -> Ran {
    let Asked { setup, operations, shape } = asked;
    let done = counted(|| {
        simulate(SimAsk {
            stopped: &|| false,
            threads,
            setup: *setup,
            operations,
            rates: common::rates(),
            parts: Some(shape),
            start: StockStart::OfSetup,
            fixtures: &FixturesLaid::default(),
            nose: None,
            change: None,
        })
        .expect("a run")
    });
    Ran { run: done.answer, work: done.work }
}

/// A run and the work it took.
struct Ran {
    run: Simulation,
    work: WorkDone,
}

/// The heights of the stock of `run` at the share `at` of its time.
fn heights(run: &Simulation, at: f64) -> Vec<f32> {
    let stock = run.stock_at(run.total() * at, None);
    let left = stock.left();
    left.grid().cells().map(|cell| left.height(cell).expect("a cell of the grid")).collect()
}

#[test]
fn a_run_over_a_surface_is_the_same_on_any_number_of_threads() {
    let asked = asked();
    let alone = run(&asked, None);
    assert_eq!(alone.run.left_out(), &[], "GUARD: an operation has no path");
    assert!(!alone.run.events().is_empty(), "GUARD: the shape stands {OVER} mm over the rows and nothing is told");
    let pool = ThreadPool::start(ThreadCount::new(4)).expect("a pool");
    let abreast = run(&asked, Some(&pool.budget()));
    assert_eq!(alone.run.events(), abreast.run.events());
    assert_eq!(alone.run.total().to_bits(), abreast.run.total().to_bits());
    for at in [0.1, 0.45, 0.8, 1.0] {
        assert!(heights(&alone.run, at) == heights(&abreast.run, at), "the stock at {at} of the run");
    }
    for kind in [WorkKind::CellSwept, WorkKind::CellRead] {
        assert_eq!(alone.work.of(kind), abreast.work.of(kind), "{kind:?}");
    }
}
