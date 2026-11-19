//! A tool's own record kept as numbers ([`qymcad_tool::Memo::of_numbers`]): what a tool writes it reads back, for every
//! list of numbers (every bit of each, NaN and the infinities among them), and a record of bytes that are no whole
//! numbers reads as no numbers rather than as numbers cut short.

use proptest::prelude::*;
use qymcad_tool::Memo;

/// The bits of each number, so a NaN is compared as written.
fn bits(numbers: &[f64]) -> Vec<u64> {
    numbers.iter().map(|number| number.to_bits()).collect()
}

proptest! {
    #[test]
    fn every_list_of_numbers_reads_back_as_written(raw in prop::collection::vec(any::<u64>(), 0..16)) {
        let numbers: Vec<f64> = raw.iter().map(|bits| f64::from_bits(*bits)).collect();
        let memo = Memo::of_numbers(&numbers);
        prop_assert_eq!(bits(&memo.numbers()), bits(&numbers));
        prop_assert_eq!(memo.bytes().len(), numbers.len() * 8);
    }

    #[test]
    fn a_record_of_bytes_that_are_no_whole_numbers_reads_as_none(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
        let memo = Memo::of(bytes.clone());
        let read = memo.numbers();
        if bytes.len().is_multiple_of(8) {
            prop_assert_eq!(read.len(), bytes.len() / 8);
        } else {
            prop_assert!(read.is_empty());
        }
    }
}
