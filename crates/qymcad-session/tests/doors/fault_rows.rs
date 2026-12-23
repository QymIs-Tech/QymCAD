//! EVERY KIND OF FAULT HAS ITS ROW AND ITS ROAD: a node the rebuild refused, a value with no number and a joint the
//! assembly leaves out each stand in the list of faults once, with the source a click on the row leads to - the
//! node, the value, the joint.

use qymcad_doc::{AnyId, FeatureField, FeatureValue, JointHold, JointKind, JointScope, ValueInput, ValueKey};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Point2, Vec2};
use qymcad_notice::FaultSource;
use qymcad_ops::{AssemblyOp, DragPoints, NewJoint, OpRequest, SketchOp, ValueOp};
use qymcad_session::{GestureStep, OpOutcome};

use crate::assembly::{at_origin, face_of, slide, two_in_sub};
use crate::bench::{Bench, connector_on};

#[test]
fn every_kind_of_fault_has_its_row_and_its_road() {
    let mut bench = Bench::new("fault-rows");
    let parts = two_in_sub(&mut bench);
    let anchor = face_of(&bench, parts.moving_block);
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(parts.outside),
        second: connector_on(parts.sub, anchor),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    slide(&mut bench, &parts);
    bench.enter(parts.outside);
    let rounding = crate::failed_once::refused_rounding(&mut bench);
    // the value lost is a block's below the rounding: a value lost above it leaves the rounding nothing to stand on,
    // unbuilt as the block is, and said by the block's row alone
    let later = bench.block(qymcad_math::Vec3 { x: 5.0, y: 5.0, z: 20.0 });
    bench.param("a", 10.0);
    let height = ValueKey::Feature(FeatureValue { node: later, field: FeatureField::Distance });
    let _set = bench.set(height.clone(), ValueInput::of_text("a").expect("a formula"));
    let param = bench.param_id("a");
    let _removed = bench.run(&OpRequest::Value(ValueOp::RemoveParam(param)));
    bench.settle();
    let rows = bench.session.faults();
    let count = |source: &FaultSource| rows.iter().filter(|r| &r.source == source).count();
    let mut faults = Vec::new();
    let wanted = [
        FaultSource::Node { node: rounding },
        FaultSource::Value { key: height },
        FaultSource::Assembly { at: AnyId::Joint(joint) },
    ];
    for source in &wanted {
        if count(source) != 1 {
            faults.push(format!("{source:?} stands in {} rows", count(source)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}\nthe rows: {rows:#?}");
}

/// THE FAULTS OF A DRAG OF SKETCH POINTS ARE THOSE IT BEGAN WITH: over the frames of the drag the document is not
/// checked again for its rows, and let go they are read of what it left. Reported behaviour: every frame of a drag of an
/// imported drawing checked the whole document, 7 ms of the frame.
#[test]
fn a_drag_of_sketch_points_checks_the_document_at_its_end_alone() {
    let mut bench = Bench::new("fault-rows-drag");
    let sketch = bench.sketch();
    bench.square(sketch, 10.0);
    bench.settle();
    let corner = Point2 { x: 10.0, y: 10.0 };
    let point = crate::bench::point_at(&bench.sketch_held(sketch), corner).expect("a corner of the square");
    let drag = |to: Point2| OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to }));
    let before = bench.session.faults();
    let mut audited = Vec::new();
    for k in 1..=5_u32 {
        let request = drag(corner + Vec2 { x: f64::from(k), y: 0.5 });
        let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let _framed = bench.session.gesture(step);
        let read = counted(|| bench.session.faults());
        assert_eq!(read.answer, before, "frame {k}");
        audited.push(read.work.of(WorkKind::RecordAudited));
    }
    assert_eq!(audited, [0; 5], "the frames of the drag checked the document");
    assert!(matches!(bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }));
    let after = counted(|| bench.session.faults());
    assert!(after.work.of(WorkKind::RecordAudited) > 0, "let go, the document is checked as it was left");
}
