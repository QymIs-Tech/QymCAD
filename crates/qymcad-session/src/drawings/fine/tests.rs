//! Which drawings within a length are let go: none asked lately, every one waited for by nobody, and of those drawn
//! only the oldest, only while all hold too many triangles.

use std::collections::BTreeMap;

use proptest::prelude::*;
use qymcad_math::Length;

use super::{FineAsked, FineKey, ROUNDS_UNASKED, Stands, TRIANGLES_KEPT, unasked};

/// A drawing asked in a round up to 40, waited for or holding up to half of the most.
fn any_asked() -> impl Strategy<Value = FineAsked> {
    let stands = prop_oneof![
        Just(Stands::Waiting),
        (0..TRIANGLES_KEPT / 2).prop_map(|triangles| Stands::Answered { triangles }),
    ];
    (0..=40_u64, stands).prop_map(|(round, stands)| FineAsked { round, stands })
}

proptest! {
    #[test]
    fn the_drawings_let_go_are_the_ones_waited_for_by_nobody_and_the_oldest_past_the_most(
        all in proptest::collection::vec(any_asked(), 0..20),
    ) {
        let round = 40;
        let asked: BTreeMap<FineKey, FineAsked> =
            all.iter().enumerate().map(|(n, one)| (FineKey::of(0, Length::mm(qymcad_value::real(n))), *one)).collect();
        let gone = unasked(&asked, round);
        let old = |one: &FineAsked| one.round + ROUNDS_UNASKED < round;
        let kept = || asked.iter().filter(|(key, _)| !gone.contains(key)).map(|(_, one)| one);
        let held: usize = kept().map(|one| one.stands.triangles()).sum();
        for key in &gone {
            prop_assert!(old(&asked[key]), "one asked lately is let go: {:?}", asked[key]);
        }
        prop_assert!(kept().all(|one| one.stands != Stands::Waiting || !old(one)), "a drawing nobody waits for runs on");
        let whole: usize = asked.values().map(|one| one.stands.triangles()).sum();
        let drawn_gone = gone.iter().filter(|key| asked[*key].stands != Stands::Waiting).count();
        prop_assert!(whole > TRIANGLES_KEPT || drawn_gone == 0, "a drawing let go with room for it");
        prop_assert!(
            held <= TRIANGLES_KEPT || kept().all(|one| !old(one) || one.stands.triangles() == 0),
            "{held} triangles kept with an old drawing among them"
        );
    }
}
