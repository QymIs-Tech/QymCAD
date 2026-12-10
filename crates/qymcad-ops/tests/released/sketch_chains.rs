//! GENERATED CHAINS OF EDITS OF A SKETCH UNDER AN EXTRUSION, on the real kernel: two squares 8 x 8 extruded 5
//! together, then squares drawn, curves deleted or made construction aids, points deleted, steps undone and redone.
//! After every step: the audit of the document finds nothing; the extrusion is built exactly while one of its contours
//! is still usable ([`qymcad_doc::DocView::contour_use`]), of those alone - 320 mm^3 a square - and otherwise refused at
//! one of its contours as lost, never built of a contour that is gone. Reported behaviour: a feature whose sketch was
//! edited kept parts that were gone and the project saved with it did not open.

use proptest::prelude::*;
use qymcad_doc::{
    AnyId, ContourAsked, ContourRec, ContourUse, EntityUse, FeatureKind, Id, Node, RefusalPlace, SketchRec,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{OpRequest, SetUse, SketchItems, SketchOp};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Rect, delete_items};

/// The most steps of a chain.
const MOST_STEPS: usize = 8;

/// The chains a run makes: each builds on the kernel.
const CASES: u32 = 12;

/// The places a square of 8 is drawn at, 20 apart along X: the first two under the extrusion from the start.
const SPOTS: [Point2; 4] =
    [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }];

/// The volume one square of 8 extruded 5 makes, mm^3.
const ONE_SQUARE: f64 = 320.0;

/// How far the volume of the extrusion may stand off the squares it is built of, mm^3: the mesh of flat walls is
/// exact, the sum of its tetrahedra rounds.
const VOLUME_WITHIN: f64 = 1e-6;

/// One step of a chain; a curve or a point is taken modulo those the sketch holds when the step runs.
#[derive(Clone, Debug)]
enum Step {
    Square { spot: usize },
    DeleteCurve { which: prop::sample::Index },
    Construction { which: prop::sample::Index },
    DeletePoint { which: prop::sample::Index },
    Undo,
    Redo,
}

/// Any step.
fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0..SPOTS.len()).prop_map(|spot| Step::Square { spot }),
        any::<prop::sample::Index>().prop_map(|which| Step::DeleteCurve { which }),
        any::<prop::sample::Index>().prop_map(|which| Step::Construction { which }),
        any::<prop::sample::Index>().prop_map(|which| Step::DeletePoint { which }),
        Just(Step::Undo),
        Just(Step::Redo),
    ]
}

/// A square of 8 about `spot` drawn in `sketch`.
fn square(bench: &mut Bench, sketch: Id<SketchRec>, spot: usize) {
    let centre = SPOTS.get(spot).copied().unwrap_or(Point2::ORIGIN);
    bench.rect(sketch, Rect { centre, half: Vec2 { x: 4.0, y: 4.0 } });
}

/// `step` run on `sketch`; a step the session refuses changes nothing, which the checks after it see. A sketch undone
/// past its making takes no step of its own.
fn run(bench: &mut Bench, sketch: Id<SketchRec>, step: &Step) {
    match step {
        Step::Undo => {
            let _undone = bench.session.undo();
        }
        Step::Redo => {
            let _redone = bench.session.redo();
        }
        Step::Square { spot } => {
            if bench.doc(|doc| doc.sketch(sketch).is_some()) {
                square(bench, sketch, *spot);
            }
        }
        Step::DeleteCurve { which } => {
            if let Some(curve) = picked_curve(bench, sketch, *which) {
                let items = SketchItems { entities: vec![curve], ..SketchItems::default() };
                let _ran = bench.outcome(&delete_items(sketch, items));
            }
        }
        Step::Construction { which } => {
            if let Some(curve) = picked_curve(bench, sketch, *which) {
                let usage = EntityUse::Construction;
                let request = SketchOp::SetConstruction(SetUse { sketch, entities: vec![curve], usage });
                let _ran = bench.outcome(&OpRequest::Sketch(request));
            }
        }
        Step::DeletePoint { which } => {
            let points: Vec<_> =
                bench.doc(|doc| doc.sketch(sketch).map(|s| s.points.ids().collect()).unwrap_or_default());
            if !points.is_empty() {
                let items = SketchItems { points: vec![*which.get(&points)], ..SketchItems::default() };
                let _ran = bench.outcome(&delete_items(sketch, items));
            }
        }
    }
    bench.settle();
}

/// The curve of `sketch` `which` takes; none while the sketch holds none, or is undone.
fn picked_curve(bench: &Bench, sketch: Id<SketchRec>, which: prop::sample::Index) -> Option<Id<qymcad_doc::EntityRec>> {
    let curves: Vec<_> = bench.doc(|doc| doc.sketch(sketch).map(|s| s.entities.ids().collect()).unwrap_or_default());
    (!curves.is_empty()).then(|| *which.get(&curves))
}

/// The faults of the document and of the extrusion `node` after a step: the audit's; an extrusion built while no
/// contour of it is usable, or not of the usable ones alone; refused while one is, or refused elsewhere than at one of
/// its contours.
fn faults_after(bench: &Bench, node: Id<Node>) -> Vec<String> {
    let mut faults: Vec<String> = bench.session.read().head().doc.audit().iter().map(|f| format!("{f:?}")).collect();
    let Some(FeatureKind::Prism(prism)) = bench.doc(|doc| doc.node(node).map(|n| n.kind.clone())) else {
        // undone past its making: no extrusion to check
        return faults;
    };
    let usable: Vec<Id<ContourRec>> = bench.doc(|doc| {
        prism
            .profiles
            .iter()
            .copied()
            .filter(|c| doc.contour_use(*c, ContourAsked::Region) == ContourUse::Usable)
            .collect()
    });
    let state = bench.state(node);
    match &state {
        Some(NodeOutcome::Built) => {
            let wanted = ONE_SQUARE * f64::from(u32::try_from(usable.len()).unwrap_or(u32::MAX));
            let volume = bench.node_volume(node);
            if usable.is_empty() || (volume - wanted).abs() > VOLUME_WITHIN {
                faults.push(format!("built of {} usable contours, {volume} mm^3 not {wanted}", usable.len()));
            }
        }
        Some(NodeOutcome::Failed { refusal, .. }) => {
            let at_a_profile =
                matches!(refusal.at, RefusalPlace::Record(AnyId::Contour(c)) if prism.profiles.contains(&c));
            if !usable.is_empty() || !at_a_profile {
                faults.push(format!("refused with {} usable contours: {refusal:?}", usable.len()));
            }
        }
        Some(NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed | NodeOutcome::PastBar) | None => {
            faults.push(format!("the extrusion {state:?}"));
        }
    }
    faults
}

proptest! {
    #![proptest_config(ProptestConfig { cases: CASES, ..ProptestConfig::default() })]

    /// EVERY CHAIN OF EDITS OF THE SKETCH LEAVES A SOUND DOCUMENT AND AN EXTRUSION BUILT EXACTLY WHILE A CONTOUR OF IT
    /// IS USABLE, of those alone, whatever the steps and their order.
    #[test]
    fn every_chain_of_edits_of_a_sketch_leaves_the_extrusion_built_exactly_while_a_contour_of_it_is_usable(
        steps in proptest::collection::vec(step(), 1..=MOST_STEPS),
    ) {
        let mut bench = Bench::new("sketch-chains");
        let sketch = bench.sketch();
        square(&mut bench, sketch, 0);
        square(&mut bench, sketch, 1);
        let node = bench.extrude(sketch, 5.0);
        bench.settle();
        let first = faults_after(&bench, node);
        prop_assert!(first.is_empty(), "GUARD: {first:?}");
        for at in 0..steps.len() {
            let Some(step) = steps.get(at) else { continue };
            run(&mut bench, sketch, step);
            let faults = faults_after(&bench, node);
            prop_assert!(faults.is_empty(), "after step {at} {step:?} of {steps:?}: {faults:?}");
        }
    }
}
