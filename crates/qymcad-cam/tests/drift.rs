//! THE DRIFT OF A PART over every way its source may stand: gone; its recipe the same; another recipe with the shape
//! not yet seen; another recipe and the same shape (rebuilt only); another recipe and another shape (changed). The same
//! recipe with another shape is the same part: the recipe holds every input of the shape.

use qymcad_cam::{Drift, Fingerprint, Seen, drift};
use qymcad_math::Bits128;

/// One row: what is seen of the source, and the drift it gives.
struct Row {
    seen: Seen,
    drift: Drift,
}

#[test]
fn every_way_a_source_stands_gives_its_one_drift() {
    let print = |recipe: u128, shape: u128| Fingerprint { recipe: Bits128::of(recipe), shape: Bits128::of(shape) };
    let kept = print(1, 10);
    let rows = [
        Row { seen: Seen::Gone, drift: Drift::SourceGone },
        Row { seen: Seen::Recipe(Bits128::of(1)), drift: Drift::Same },
        Row { seen: Seen::Recipe(Bits128::of(2)), drift: Drift::AskShape },
        Row { seen: Seen::Shape(print(1, 10)), drift: Drift::Same },
        Row { seen: Seen::Shape(print(1, 11)), drift: Drift::Same },
        Row { seen: Seen::Shape(print(2, 10)), drift: Drift::Rebuilt },
        Row { seen: Seen::Shape(print(2, 11)), drift: Drift::Changed },
        Row { seen: Seen::Shape(print(u128::MAX, 10)), drift: Drift::Rebuilt },
    ];
    for Row { seen, drift: wanted } in rows {
        assert_eq!(drift(kept, seen), wanted, "seen {seen:?}");
    }
}
