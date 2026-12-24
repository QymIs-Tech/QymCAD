//! A list read each once holds what the list holds, no thing twice, in the order each first comes.

use proptest::prelude::*;
use qymcad_math::each_once;

proptest! {
    #[test]
    fn a_list_read_each_once_keeps_the_order_things_first_come_in(items in prop::collection::vec(0..12_u8, 0..40)) {
        let once = each_once(items.iter().copied());
        // the place each thing first comes at grows along the answer, and nothing of the list is left out
        let first: Vec<Option<usize>> = once.iter().map(|one| items.iter().position(|item| item == one)).collect();
        prop_assert!(first.windows(2).all(|pair| pair[0] < pair[1]), "{:?} of {:?}", once, items);
        prop_assert!(first.iter().all(Option::is_some) && items.iter().all(|item| once.contains(item)));
    }
}
