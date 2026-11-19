//! A QUESTION OR A TRIAL ASKED WHILE A REBUILD HOLDS THE KERNEL IS NOT WAITED FOR: a question of the window and the
//! trial a tool's preview asks get `Busy` while a job holds the session, and are answered once it is free - a frame
//! never blocks on a rebuild. The trial asked is of a block; the trial of every tool, a sweep's run included, goes
//! through the one door `KernelHost::trial_if_free`.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BlockSize, BodyKey, BodyOperation, Combine, DiagnosticSink, GeomQuality, Intent, KernelFactory,
    KernelSettings, NameBook, NeverStop, NoNames, NodeKey, PrimitiveAsk, PrimitiveShape, Question, RoleRecipe,
    RoleSources, Work,
};
use qymcad_math::{Length, Placement};
use qymcad_occt::OcctFactory;
use qymcad_rebuild::{AskAnswer, KernelHost, TrialTry};
use qymcad_threads::{ThreadCount, ThreadPool};

/// A block of 10 built from nothing as the body `body`.
fn block(body: u64) -> BodyOperation {
    let side = Length::mm(10.0);
    let shape = PrimitiveShape::Block { size: BlockSize { x: side, y: side, z: side } };
    BodyOperation {
        body: BodyKey::from_bits(body),
        source: None,
        work: Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody }),
        roles: RoleRecipe {
            node: NodeKey::from_bits(body),
            book: NameBook::new(Arc::new(NoNames)),
            sources: RoleSources::NodeOnly,
        },
        intent: Intent::AddsVolume,
    }
}

/// What a question and a trial got while a job held the kernel.
struct Beside {
    asked: AskAnswer,
    tried: TrialTry,
}

#[test]
fn a_question_and_a_trial_are_not_waited_for_beside_a_rebuild() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let factory = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    let settings = KernelSettings {
        quality: GeomQuality::Normal,
        threads: pool.budget(),
        diagnostics: DiagnosticSink::silent(),
        scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("host-busy-scratch"),
    };
    let host = KernelHost::new(factory.session(settings));
    let landed = host.with(|session| session.apply(&block(1), &NeverStop));
    assert!(landed.is_ok(), "GUARD: the block lands: {landed:?}");
    let volume = Question::Volume { body: BodyKey::from_bits(1) };
    let Beside { asked, tried } =
        host.with(|_| Beside { asked: host.ask_if_free(&volume), tried: host.trial_if_free(&block(2), &NeverStop) });
    assert!(matches!(asked, AskAnswer::Busy), "a question was asked while a rebuild held the kernel: {asked:?}");
    assert!(matches!(tried, TrialTry::Busy), "a trial was run while a rebuild held the kernel");
    let answered = host.ask_if_free(&volume);
    assert!(
        matches!(answered, AskAnswer::Answer(Answer::Volume(v)) if (v.mm3 - 1000.0).abs() < 1e-6),
        "with the kernel free the block's volume is {answered:?}, not 1 000"
    );
    assert!(
        matches!(host.trial_if_free(&block(2), &NeverStop), TrialTry::Tried(Ok(_))),
        "with the kernel free no trial"
    );
}
