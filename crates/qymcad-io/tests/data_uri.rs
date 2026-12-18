//! BASE64 BOTH WAYS: the vectors of RFC 4648 written and read; any bytes written are read back the same, by the door
//! of the crate and by a reading of the bits done here; what is written is whole groups of four of the standard
//! alphabet, padded; the URL-safe alphabet, whitespace and padding are read too, and a character of neither alphabet
//! is refused.

use proptest::prelude::*;
use qymcad_io::data_uri::{base64_of, bytes_of_base64};

/// The standard alphabet of RFC 4648, in the order of the values of its characters.
const STANDARD: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes and their base64.
struct Vector {
    /// The bytes.
    bytes: &'static [u8],
    /// Their base64.
    text: &'static str,
}

/// The test vectors of RFC 4648, section 10, and every byte value's ends.
const VECTORS: &[Vector] = &[
    Vector { bytes: b"", text: "" },
    Vector { bytes: b"f", text: "Zg==" },
    Vector { bytes: b"fo", text: "Zm8=" },
    Vector { bytes: b"foo", text: "Zm9v" },
    Vector { bytes: b"foob", text: "Zm9vYg==" },
    Vector { bytes: b"fooba", text: "Zm9vYmE=" },
    Vector { bytes: b"foobar", text: "Zm9vYmFy" },
    Vector { bytes: &[0, 0, 0], text: "AAAA" },
    Vector { bytes: &[255, 255, 255], text: "////" },
    Vector { bytes: &[0xfb, 0xff], text: "+/8=" },
];

/// THE BYTES OF `text` READ BIT BY BIT: every character of the standard alphabet six bits, gathered most significant
/// first and given out a byte at a time, padding passed over - a reading apart from the crate's own, so the two cannot
/// share a fault; `None` for any other character.
fn read_by_bits(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut gathered: u32 = 0;
    let mut bits = 0;
    for letter in text.trim_end_matches('=').chars() {
        let value = u32::try_from(STANDARD.find(letter)?).ok()?;
        gathered = (gathered << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((gathered >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

/// THE VECTORS OF RFC 4648 ARE WRITTEN AND READ: each written as the RFC says, read back by the crate and by the bits.
#[test]
fn the_vectors_of_rfc_4648_are_written_and_read_as_the_rfc_says() {
    for vector in VECTORS {
        assert_eq!(base64_of(vector.bytes), vector.text, "{:?} written", vector.bytes);
        assert_eq!(bytes_of_base64(vector.text).as_deref(), Some(vector.bytes), "{:?} read", vector.text);
        assert_eq!(read_by_bits(vector.text).as_deref(), Some(vector.bytes), "{:?} read by the bits", vector.text);
    }
}

/// A character of neither alphabet, and where in a text of base64 it stands.
struct Stranger {
    /// The text.
    text: &'static str,
}

/// Texts each holding a character of neither alphabet.
const STRANGERS: &[Stranger] = &[
    Stranger { text: "Zm9v*" },
    Stranger { text: "Zm.v" },
    Stranger { text: "Zm9vYmFy!" },
    Stranger { text: "Z\u{e9}9v" },
    Stranger { text: "Zm9v%3D" },
];

/// A CHARACTER OF NEITHER ALPHABET IS REFUSED, wherever it stands.
#[test]
fn a_character_of_neither_alphabet_is_refused_wherever_it_stands() {
    for stranger in STRANGERS {
        assert_eq!(bytes_of_base64(stranger.text), None, "{:?}", stranger.text);
    }
}

proptest! {
    /// ANY BYTES WRITTEN ARE READ BACK THE SAME: whole groups of four of the standard alphabet, padded only at the end,
    /// read back by the crate and by the bits; spelled in the URL-safe alphabet, broken over lines or unpadded, they
    /// read the same.
    #[test]
    fn any_bytes_written_as_base64_are_read_back_the_same_in_every_spelling_read(
        bytes in prop::collection::vec(any::<u8>(), 0..300),
        every in 1usize..80,
    ) {
        let text = base64_of(&bytes);
        prop_assert_eq!(text.len(), bytes.len().div_ceil(3) * 4, "whole groups of four");
        let unpadded = text.trim_end_matches('=');
        prop_assert!(text.len() - unpadded.len() <= 2, "at most two of padding");
        prop_assert_eq!(text.len() - unpadded.len(), (3 - bytes.len() % 3) % 3, "padding to a whole group");
        prop_assert!(unpadded.chars().all(|letter| STANDARD.contains(letter)), "the standard alphabet: {}", text);
        prop_assert_eq!(bytes_of_base64(&text), Some(bytes.clone()), "read back by the crate");
        prop_assert_eq!(read_by_bits(&text), Some(bytes.clone()), "read back by the bits");
        let url_safe = text.replace('+', "-").replace('/', "_");
        prop_assert_eq!(bytes_of_base64(&url_safe), Some(bytes.clone()), "the URL-safe alphabet read");
        let lines: String = text
            .chars()
            .enumerate()
            .flat_map(|letter| (letter.0 > 0 && letter.0 % every == 0).then_some('\n').into_iter().chain([letter.1]))
            .collect();
        prop_assert_eq!(bytes_of_base64(&lines), Some(bytes.clone()), "broken over lines");
        prop_assert_eq!(bytes_of_base64(unpadded), Some(bytes), "unpadded");
    }
}
