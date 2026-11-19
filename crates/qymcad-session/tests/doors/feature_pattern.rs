//! A PATTERN OF FEATURES OPENED FROM ITS FILE AND CHANGED: the bodies the features stand between are read from the
//! file and built again where needed, as the bodies a node reads are.

use qymcad_doc::{ArrayDirection, FeatureField, FeatureValue, ValueInput, ValueKey};
use qymcad_math::{Length, Vec3};
use qymcad_rebuild::{BodyKey, NodeOutcome};

use crate::bench::{Bench, Pocket, row_of};

/// A PATTERN OF A POCKET TAKES A FOURTH COPY ONCE ITS FILE IS OPENED: the block 60 x 20 x 10 with a pocket 4 x 4 cut 2
/// deep at its middle, a pattern of the pocket in three copies 8 apart, saved and opened in the next run, its count set
/// to 4: the block holds four pockets, 12000 - 4 x 32 = 11872 mm^3.
#[test]
fn a_pattern_of_a_pocket_takes_a_fourth_copy_once_its_file_is_opened() {
    let mut first = Bench::new("feature-pattern-opened");
    let block = first.block(Vec3 { x: 60.0, y: 20.0, z: 10.0 });
    let pocket = first.pocket(block, Pocket { half: 2.0, depth: Length::mm(2.0) });
    let pattern = first.feature(row_of(pocket, Bench::body_ref(pocket), 3.0));
    first.settle();
    let mut bench = first.reopened("pattern.qcad");
    let count = ValueKey::Feature(FeatureValue { node: pattern, field: FeatureField::Count(ArrayDirection::First) });
    let set = bench.set(count, ValueInput::Literal(4.0));
    bench.settle();
    let state = bench.state(pattern);
    let left = matches!(state, Some(NodeOutcome::Built)).then(|| bench.exact_volume(BodyKey::own(pattern)));
    assert!(left.is_some_and(|v| (v - 11872.0).abs() < 1e-3), "{set:?}, {state:?}, {left:?} mm^3, wanted 11872");
}
