//! THE POOL FOLLOWS THE BUDGET: OCCT's own pool computes on as many threads as the budget a call holds whole, whatever
//! budget the first kernel of the process was started on. A process of its own: the pool is one per process, and the
//! checks of the contract beside it run on budgets of their own.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_kernel_port::{
    BlockSize, BodyKey, BodyOperation, Combine, DiagnosticSink, GeomQuality, Intent, KernelFactory, KernelSettings,
    NameBook, NeverStop, NoNames, NodeKey, PrimitiveAsk, PrimitiveShape, RoleRecipe, RoleSources, Work,
};
use qymcad_math::{Length, Placement};
use qymcad_occt::OcctFactory;
use qymcad_threads::{ThreadCount, ThreadPool};

/// A block built on a session of `factory` over a budget of `threads`: a call that holds the budget whole.
fn a_block_on(factory: &OcctFactory, threads: ThreadCount) {
    let pool = ThreadPool::start(threads).expect("a pool of threads");
    let settings = KernelSettings {
        quality: GeomQuality::Normal,
        threads: pool.budget(),
        diagnostics: DiagnosticSink::silent(),
        scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("occt-scratch"),
    };
    let mut session = factory.session(settings);
    let side = Length::mm(10.0);
    let work = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Block { size: BlockSize { x: side, y: side, z: side } },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let op = BodyOperation {
        body: BodyKey::from_bits(1),
        source: None,
        work,
        roles: RoleRecipe {
            node: NodeKey::from_bits(1),
            book: NameBook::new(Arc::new(NoNames)),
            sources: RoleSources::NodeOnly,
        },
        intent: Intent::AddsVolume,
    };
    session.apply(&op, &NeverStop).expect("a block");
}

#[test]
fn the_pool_of_the_kernel_follows_the_budget_a_call_holds() {
    let first = ThreadPool::start(ThreadCount::new(3)).expect("a pool of threads");
    let factory = OcctFactory::start(&first.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    assert_eq!(factory.pool_threads(), ThreadCount::new(3), "the first start sizes the pool to its budget");
    // the setting of cores changed: the window's budget is another, and so is every session opened after it
    a_block_on(&factory, ThreadCount::new(2));
    assert_eq!(
        factory.pool_threads(),
        ThreadCount::new(2),
        "a call on a budget of two ran on the pool of the first start"
    );
    a_block_on(&factory, ThreadCount::new(5));
    assert_eq!(factory.pool_threads(), ThreadCount::new(5), "a call on a budget of five ran on a smaller pool");
}
