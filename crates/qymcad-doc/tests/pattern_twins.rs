//! THE TIE OF THE SOURCE A TIE OF A COPY OF A PATTERN STANDS FOR, read through the images of the copy's points: a tie
//! carried from the source finds its twin there; one laid by hand between two copies finds none and stays the
//! person's.

use qymcad_doc::{ConstraintKind, ConstraintRec, IdAlloc, PointImage, TwinBy, twin_in_source};

#[test]
fn a_carried_tie_finds_its_twin_and_a_tie_between_copies_finds_none() {
    let mut ids = IdAlloc::past(1, None);
    let a = ids.fresh();
    let b = ids.fresh();
    let a1 = ids.fresh();
    let b1 = ids.fresh();
    let a2 = ids.fresh();
    let b2 = ids.fresh();
    let images = vec![
        PointImage { source: a, image: a1, instance: 1 },
        PointImage { source: b, image: b1, instance: 1 },
        PointImage { source: a, image: a2, instance: 2 },
        PointImage { source: b, image: b2, instance: 2 },
    ];
    let mut tie = |first, second| ConstraintRec {
        id: ids.fresh(),
        kind: ConstraintKind::Horizontal { first, second },
        dimension: None,
    };
    let source = tie(a, b);
    let carried = tie(a1, b1);
    let between = tie(a1, b2);
    let all = [source.clone(), carried.clone(), between.clone()];
    assert_eq!(
        twin_in_source(&images, &carried, all.iter(), TwinBy::Alike),
        Some(source.id),
        "the carried tie finds the source's"
    );
    assert_eq!(
        twin_in_source(&images, &between, all.iter(), TwinBy::Alike),
        None,
        "a tie between two copies stands for none"
    );
}

/// A LEVEL DISTANCE AND AN UPRIGHT ONE ON ONE PAIR OF POINTS ARE TWO TWINS: in a pattern that shifts, the copy's
/// upright distance finds the source's upright one, not the level one laid first. Reported behaviour: a value typed for
/// the copy's upright distance was written into the source's level one.
#[test]
fn an_upright_distance_of_a_copy_finds_the_upright_one_of_its_source() {
    use qymcad_doc::DistanceAxis;
    let mut ids = IdAlloc::past(1, None);
    let a = ids.fresh();
    let b = ids.fresh();
    let a1 = ids.fresh();
    let b1 = ids.fresh();
    let images =
        vec![PointImage { source: a, image: a1, instance: 1 }, PointImage { source: b, image: b1, instance: 1 }];
    let mut distance = |first, second, axis| ConstraintRec {
        id: ids.fresh(),
        kind: ConstraintKind::Distance { first, second, axis },
        dimension: None,
    };
    let level = distance(a, b, DistanceAxis::Horizontal);
    let upright = distance(a, b, DistanceAxis::Vertical);
    let copy = distance(a1, b1, DistanceAxis::Vertical);
    let all = [level.clone(), upright.clone(), copy.clone()];
    assert_eq!(
        twin_in_source(&images, &copy, all.iter(), TwinBy::Same),
        Some(upright.id),
        "the upright twin, not the level one"
    );
}

/// IN A PATTERN THAT ONLY SHIFTS, A TIE OF A COPY STANDS FOR THE SAME TIE ONLY: the copy's upright distance laid by
/// hand, the source holding only a level one on those points - no twin, read by [`TwinBy::Same`]. Reported by the
/// review of the twin: a value typed for the copy's upright distance was written into the source's level one.
#[test]
fn a_shifted_copy_finds_no_twin_of_another_axis() {
    use qymcad_doc::DistanceAxis;
    let mut ids = IdAlloc::past(1, None);
    let a = ids.fresh();
    let b = ids.fresh();
    let a1 = ids.fresh();
    let b1 = ids.fresh();
    let images =
        vec![PointImage { source: a, image: a1, instance: 1 }, PointImage { source: b, image: b1, instance: 1 }];
    let mut distance = |first, second, axis| ConstraintRec {
        id: ids.fresh(),
        kind: ConstraintKind::Distance { first, second, axis },
        dimension: None,
    };
    let level = distance(a, b, DistanceAxis::Horizontal);
    let copy = distance(a1, b1, DistanceAxis::Vertical);
    let all = [level.clone(), copy.clone()];
    assert_eq!(twin_in_source(&images, &copy, all.iter(), TwinBy::Same), None, "no twin of another axis");
}
