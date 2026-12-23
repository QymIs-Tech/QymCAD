//! THE DRAWING OF A COPY ASKED WITHIN A LENGTH, through the facts a tool reads: a drawing of its own beside the one of
//! the view, each drawn once however often it is asked; let go, never drawn, once nobody asks it while others are
//! asked; kept once drawn.

use std::sync::Arc;

use qymcad_doc::{Combine, FeatureKind, PrimitiveFeature, PrimitiveShape, SideFile, Target, Value};
use qymcad_kernel_port::{Drawn, Fineness};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Length, Placement};
use qymcad_ops::{DerivedFacts, ShapeDrawn, ShapeOf};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, Jobs};

/// Within `mm`.
fn within(mm: f64) -> Fineness {
    Fineness::Within(Length::mm(mm))
}

/// The copy of a cylinder of radius 30 built in `bench`, as an add-on keeps it in a side file.
fn round_copy(bench: &mut Bench) -> SideFile {
    let node = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: Value::literal(30.0), height: Value::literal(20.0) },
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    }));
    bench.settle();
    let copies = bench.session.read().copy_shapes(&[ShapeOf::Body(BodyKey::own(node).into())]).expect("copied");
    SideFile::new(Arc::clone(&copies[0].bytes))
}

/// What the facts answer of `side` now.
fn asked(bench: &Bench, side: &SideFile, fineness: Fineness) -> ShapeDrawn {
    bench.session.read().facts().drawn_shape(side, fineness)
}

/// The drawing of `side`, landed.
fn drawn(bench: &mut Bench, side: &SideFile, fineness: Fineness) -> Arc<Drawn> {
    let _asked = asked(bench, side, fineness);
    bench.settle();
    match asked(bench, side, fineness) {
        ShapeDrawn::Drawn(drawn) => drawn,
        other @ (ShapeDrawn::Waiting | ShapeDrawn::Refused(_) | ShapeDrawn::Unfinished) => {
            panic!("not drawn: {other:?}")
        }
    }
}

#[test]
fn a_copy_asked_within_a_length_is_drawn_once_beside_the_drawing_of_the_view() {
    // on threads of their own, as in the window: the work of a job is counted once, where it lands
    let mut bench = Bench::with_jobs("drawn-within", Jobs::OnWorkers);
    let side = round_copy(&mut bench);
    let done = counted(|| {
        let view = drawn(&mut bench, &side, Fineness::View);
        let fine = drawn(&mut bench, &side, within(0.005));
        assert!(fine.strays.mm <= 0.005, "the copy asked within 0.005 mm strays {:?}", fine.strays);
        assert!(view.strays.mm > 0.005, "GUARD: the view draws it as finely: {:?}", view.strays);
        for _ in 0..10 {
            assert!(Arc::ptr_eq(&view, &drawn(&mut bench, &side, Fineness::View)), "the view was drawn again");
            assert!(Arc::ptr_eq(&fine, &drawn(&mut bench, &side, within(0.005))), "the fine one was drawn again");
        }
    });
    assert_eq!(done.work.of(WorkKind::ShapeDrawn), 2, "two drawings asked");
}

/// A length typed over another while the first is not drawn yet: the first is let go and never drawn, the second lands.
#[test]
fn a_length_nobody_asks_any_more_is_never_drawn() {
    let mut bench = Bench::with_jobs("drawn-within-let-go", Jobs::OnWorkers);
    let side = round_copy(&mut bench);
    let hold = bench.hold_workers();
    assert!(matches!(asked(&bench, &side, within(0.01)), ShapeDrawn::Waiting));
    let _first = bench.session.tick(std::time::Instant::now());
    for _ in 0..8 {
        assert!(matches!(asked(&bench, &side, within(0.02)), ShapeDrawn::Waiting));
        let _tick = bench.session.tick(std::time::Instant::now());
    }
    drop(hold);
    bench.settle();
    assert!(matches!(asked(&bench, &side, within(0.02)), ShapeDrawn::Drawn(_)), "the one asked did not land");
    assert!(matches!(asked(&bench, &side, within(0.01)), ShapeDrawn::Waiting), "the one let go was drawn");
}

/// A drawing once made waits out others asked in its place: a tolerance typed there and back draws nothing twice.
#[test]
fn a_drawing_made_is_kept_while_another_length_is_asked() {
    let mut bench = Bench::new("drawn-within-kept");
    let side = round_copy(&mut bench);
    let first = drawn(&mut bench, &side, within(0.01));
    for _ in 0..8 {
        let _other = drawn(&mut bench, &side, within(0.02));
    }
    assert!(Arc::ptr_eq(&first, &drawn(&mut bench, &side, within(0.01))), "drawn again");
}
