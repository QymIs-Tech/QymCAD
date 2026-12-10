//! The ranges the operations declare for their numbers, read against the released fields.

use qymcad_doc::{Axis3, ConnectorField, JointKind, JointSlot, RelationKind};
use qymcad_value::LimitError;

/// THE RATIO OF A RELATION REACHES 10000 EITHER WAY, as the released field took it (-10000..10000): a ratio of a gear
/// and a travel per turn of a screw both take 10000 and refuse 20000, neither takes zero. Red before: any number was
/// taken.
#[test]
fn the_ratio_of_a_relation_reaches_ten_thousand_either_way() {
    let mut wrong = Vec::new();
    for kind in [RelationKind::Gear, RelationKind::Screw] {
        let spec = qymcad_ops::relation_spec(kind);
        if spec.judge(10_000.0) != Ok(10_000.0) || spec.judge(-10_000.0) != Ok(-10_000.0) {
            wrong.push(format!("{kind:?}: 10000 not taken"));
        }
        if !matches!(spec.judge(20_000.0), Err(LimitError::Above(_)))
            || !matches!(spec.judge(-20_000.0), Err(LimitError::Below(_)))
        {
            wrong.push(format!("{kind:?}: 20000 taken"));
        }
        if spec.judge(0.0) != Err(LimitError::Zero) {
            wrong.push(format!("{kind:?}: zero taken"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// THE DRIVES AND LIMITS OF A JOINT AND THE OFFSETS OF A CONNECTOR REACH 100000 EITHER WAY, as the released fields
/// took them (-100000..100000, `popup.rs` of the assembly): every slot of every kind and every offset take 100000 and
/// refuse 200000. Red before: any number was taken.
#[test]
fn the_numbers_of_a_joint_and_a_connector_reach_a_hundred_thousand_either_way() {
    let mut wrong = Vec::new();
    let mut specs: Vec<Judged> = Vec::new();
    let kinds = [
        JointKind::Rigid,
        JointKind::Revolute,
        JointKind::Slider,
        JointKind::Cylindrical,
        JointKind::Planar,
        JointKind::Ball,
        JointKind::PinSlot,
        JointKind::Parallel,
    ];
    for kind in kinds {
        for slot in JointSlot::ALL {
            specs.push(Judged { name: format!("{kind:?} {slot:?}"), spec: qymcad_ops::joint_spec(kind, slot) });
        }
    }
    for axis in Axis3::ALL {
        specs.push(Judged {
            name: format!("offset {axis:?}"),
            spec: qymcad_ops::connector_spec(ConnectorField::Offset(axis)),
        });
    }
    for Judged { name, spec } in specs {
        if spec.judge(100_000.0) != Ok(100_000.0) || spec.judge(-100_000.0) != Ok(-100_000.0) {
            wrong.push(format!("{name}: 100000 not taken"));
        }
        if !matches!(spec.judge(200_000.0), Err(LimitError::Above(_)))
            || !matches!(spec.judge(-200_000.0), Err(LimitError::Below(_)))
        {
            wrong.push(format!("{name}: 200000 taken"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A spec judged, by the name of the number it is of.
struct Judged {
    name: String,
    spec: qymcad_value::ValueSpec,
}

/// THE TURN OF A CONNECTOR REACHES TEN WHOLE TURNS EITHER WAY, as the released box of a connector took it
/// (-3600..3600, `popup.rs` of the assembly): 3600 taken, 3700 refused, either way. Red before: any angle was taken.
#[test]
fn the_turn_of_a_connector_reaches_ten_whole_turns_either_way() {
    let spec = qymcad_ops::connector_spec(ConnectorField::Turn);
    assert_eq!(spec.judge(3_600.0), Ok(3_600.0), "3600 deg");
    assert_eq!(spec.judge(-3_600.0), Ok(-3_600.0), "-3600 deg");
    assert!(matches!(spec.judge(3_700.0), Err(LimitError::Above(_))), "3700 deg taken");
    assert!(matches!(spec.judge(-3_700.0), Err(LimitError::Below(_))), "-3700 deg taken");
}

/// A RADIUS OF A FILLET TAKES 0.05 TO 1000 AT ITS EDGE, AT EVERY VERTEX AND AT EVERY POINT ALONG AN EDGE ALIKE, AND
/// ZERO AT A VERTEX ONLY: a hair above zero is refused before Enter at the edge, at each of four vertices and four
/// points; zero is refused at the edge, which builds no rounding, and at a point along it, as the bar refuses a rounding
/// brought to a point in the middle of its edge, and taken at a vertex, where the rounding is brought to a point; 0.05
/// and 1000 are taken and 1001 refused.
#[test]
fn a_radius_of_a_fillet_takes_its_span_everywhere_and_zero_only_at_a_vertex() {
    use qymcad_doc::{EdgeSlot, FeatureCode, FeatureField, PointSlot, VertexSlot};
    let mut fields = vec![FeatureField::Radius];
    fields.extend((0..4).map(|index| FeatureField::VertexRadius(VertexSlot { index })));
    fields.extend((0..4).map(|index| FeatureField::OwnRadius(EdgeSlot { index })));
    fields.extend((0..4).map(|index| FeatureField::PointRadius(PointSlot { index })));
    let mut wrong = Vec::new();
    for field in fields {
        let Some(spec) = qymcad_ops::kind_field_spec(FeatureCode::Fillet, field) else {
            wrong.push(format!("{field:?}: no span"));
            continue;
        };
        let at_vertex = matches!(field, FeatureField::VertexRadius(_));
        if spec.judge(0.0).is_ok() != at_vertex {
            wrong.push(format!("{field:?}: zero {}", if at_vertex { "refused" } else { "taken" }));
        }
        for refused in [0.01, 1001.0] {
            if spec.judge(refused).is_ok() {
                wrong.push(format!("{field:?}: {refused} taken"));
            }
        }
        for taken in [0.05, 1000.0] {
            if spec.judge(taken) != Ok(taken) {
                wrong.push(format!("{field:?}: {taken} not taken"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// WHERE A POINT ALONG AN EDGE OF A FILLET STANDS IS A SHARE STRICTLY INSIDE THE EDGE, a hundredth off either end: its
/// ends and past them are refused before Enter at each of four points, the hundredths and the middle taken.
#[test]
fn a_point_along_an_edge_of_a_fillet_stands_strictly_inside_it() {
    use qymcad_doc::{FeatureCode, FeatureField, PointSlot};
    let mut wrong = Vec::new();
    for index in 0..4 {
        let field = FeatureField::PointShare(PointSlot { index });
        let Some(spec) = qymcad_ops::kind_field_spec(FeatureCode::Fillet, field) else {
            wrong.push(format!("{field:?}: no span"));
            continue;
        };
        for refused in [0.0, 0.005, 0.995, 1.0, 1.5, -0.5] {
            if spec.judge(refused).is_ok() {
                wrong.push(format!("{field:?}: {refused} taken"));
            }
        }
        for taken in [0.01, 0.5, 0.99] {
            if spec.judge(taken) != Ok(taken) {
                wrong.push(format!("{field:?}: {taken} not taken"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// THE SPAN OF AN EDGE A FILLET ROUNDS RUNS FROM ITS VERY START TO ITS VERY END, IN PER CENT: the start and the end of
/// the span of the whole set and of each edge of its own take 0, a quarter and the whole, and refuse past either end;
/// every number of a fillet is judged in the quantity its field is shown in, the span and the points along an edge in
/// per cent. Reported behaviour: the field of the span said 0.1 .. 0.99, refused anything typed in per cent, and the
/// handle of the span switched it to per cent.
#[test]
fn the_span_of_an_edge_of_a_fillet_or_a_chamfer_runs_from_its_start_to_its_end_in_per_cent() {
    use qymcad_doc::{EdgeSlot, FeatureCode, FeatureField, PointSlot, VertexSlot};
    let mut spans = vec![FeatureField::PartStart, FeatureField::PartEnd];
    spans.extend((0..4).flat_map(|index| {
        [FeatureField::OwnPartStart(EdgeSlot { index }), FeatureField::OwnPartEnd(EdgeSlot { index })]
    }));
    let mut wrong = Vec::new();
    for kind in [FeatureCode::Fillet, FeatureCode::Chamfer] {
        for field in &spans {
            let Some(spec) = qymcad_ops::kind_field_spec(kind, *field) else {
                wrong.push(format!("{kind:?} {field:?}: no span"));
                continue;
            };
            if spec.quantity != qymcad_ops::field_spec(*field).quantity {
                wrong.push(format!("{kind:?} {field:?}: judged and shown apart"));
            }
            for taken in [0.0, 0.25, 1.0] {
                if spec.judge(taken) != Ok(taken) {
                    wrong.push(format!("{kind:?} {field:?}: {taken} not taken"));
                }
            }
            for refused in [-0.01, 1.01] {
                if spec.judge(refused).is_ok() {
                    wrong.push(format!("{kind:?} {field:?}: {refused} taken"));
                }
            }
        }
    }
    let mut every = spans;
    every.extend([FeatureField::Radius, FeatureField::Rho, FeatureField::TangencyWeight, FeatureField::ChordTilt]);
    every.extend((0..4).flat_map(|index| {
        [
            FeatureField::PointShare(PointSlot { index }),
            FeatureField::PointRadius(PointSlot { index }),
            FeatureField::OwnRadius(EdgeSlot { index }),
            FeatureField::VertexRadius(VertexSlot { index }),
        ]
    }));
    for field in every {
        let kind = qymcad_ops::kind_field_spec(FeatureCode::Fillet, field).map(|spec| spec.quantity);
        let shown = qymcad_ops::field_spec(field).quantity;
        if kind != Some(shown) {
            wrong.push(format!("{field:?}: judged as {kind:?}, shown as {shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
