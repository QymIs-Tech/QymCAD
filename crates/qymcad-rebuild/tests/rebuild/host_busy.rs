//! A QUESTION, A TRIAL OR A SAVE ASKED WHILE A REBUILD HOLDS THE KERNEL IS NOT WAITED FOR: a question of the window,
//! the trial a tool's preview asks and the save of the shapes a file writes get `Busy` while a job holds the session,
//! and are answered once it is free - a frame never blocks on a rebuild, and a save never on a run that does not hear
//! its stop. The trial asked is of a block; the trial of every tool, a sweep's run included, goes through the one door
//! `KernelHost::trial_if_free`, the shapes of every save through `KernelHost::save_bodies_if_free`. Reported
//! behaviour: after a hung rebuild was cancelled, the project never saved.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BlockSize, BodyKey, BodyOperation, Combine, DiagnosticSink, GeomQuality, Intent, KernelFactory,
    KernelSettings, NameBook, NeverStop, NoNames, NodeKey, PrimitiveAsk, PrimitiveShape, Question, RoleRecipe,
    RoleSources, Work,
};
use qymcad_math::{Length, Placement};
use qymcad_occt::OcctFactory;
use qymcad_rebuild::{AskAnswer, KernelHost, SaveTry, TrialTry};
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

/// What a question, a trial and a save got while a job held the kernel.
struct Beside {
    asked: AskAnswer,
    tried: TrialTry,
    saved: SaveTry,
}

#[test]
fn a_question_a_trial_and_a_save_are_not_waited_for_beside_a_rebuild() {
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
    let held = [BodyKey::from_bits(1)];
    let Beside { asked, tried, saved } = host.with(|_| Beside {
        asked: host.ask_if_free(&volume),
        tried: host.trial_if_free(&block(2), &NeverStop),
        saved: host.save_bodies_if_free(&held),
    });
    assert!(matches!(asked, AskAnswer::Busy), "a question was asked while a rebuild held the kernel: {asked:?}");
    assert!(matches!(tried, TrialTry::Busy), "a trial was run while a rebuild held the kernel");
    assert!(matches!(saved, SaveTry::Busy), "a save waited for or ran inside a rebuild holding the kernel");
    let answered = host.ask_if_free(&volume);
    assert!(
        matches!(answered, AskAnswer::Answer(Answer::Volume(v)) if (v.mm3 - 1000.0).abs() < 1e-6),
        "with the kernel free the block's volume is {answered:?}, not 1 000"
    );
    assert!(
        matches!(host.trial_if_free(&block(2), &NeverStop), TrialTry::Tried(Ok(_))),
        "with the kernel free no trial"
    );
    let saved = host.save_bodies_if_free(&held);
    assert!(
        matches!(&saved, SaveTry::Saved(Ok(blobs)) if blobs.blobs.iter().any(|blob| blob.body == held[0])),
        "with the kernel free the block's shape is not saved: {saved:?}"
    );
}
