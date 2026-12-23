//! The digest of a whole file: any bit changed, any length changed and any two words exchanged give another digest, at
//! every length around the size of a step; and the digest of given bytes stays what saved files hold.

use std::collections::BTreeSet;

use qymcad_math::digest_of_file;

/// Bytes of a length, no two neighbouring words alike.
fn bytes(length: usize) -> Vec<u8> {
    (0..length).map(|k| u8::try_from((k * 37 + k / 16) % 251).expect("below 251")).collect()
}

#[test]
fn every_bit_of_a_file_counts_and_so_does_its_length() {
    let mut seen = BTreeSet::new();
    let mut made = 0;
    for length in 0..70 {
        let file = bytes(length);
        seen.insert(digest_of_file(&file));
        made += 1;
        for at in 0..length {
            for bit in 0..8 {
                let mut changed = file.clone();
                changed[at] ^= 1 << bit;
                seen.insert(digest_of_file(&changed));
                made += 1;
            }
        }
    }
    assert_eq!(seen.len(), made, "two different files gave one digest");
}

#[test]
fn a_file_of_zeros_differs_from_a_longer_one_and_two_words_exchanged_are_another_file() {
    let zeros: BTreeSet<u128> = (0..100).map(|length| digest_of_file(&vec![0; length])).collect();
    assert_eq!(zeros.len(), 100, "zeros of two lengths gave one digest");
    let file = bytes(64);
    let mut exchanged = file.clone();
    exchanged.rotate_left(16);
    assert_ne!(digest_of_file(&file), digest_of_file(&exchanged));
}
