//! The ways to support the author, as the resource lists them: every way has words, an address and a QR picture that
//! is a PNG of one size.

use qymcad_diag::support_ways;

#[test]
fn every_support_way_has_words_an_address_and_a_png_code_of_one_size() {
    let ways = support_ways();
    assert!(!ways.is_empty(), "the resource lists no way");
    for way in &ways {
        assert!(!way.label.trim().is_empty(), "a way without words: {way:?}");
        assert!(way.url.starts_with("https://"), "{}: the address is not a secure link: {}", way.label, way.url);
        let picture = way.picture().unwrap_or_else(|| panic!("{}: the folder lacks {}", way.label, way.qr));
        assert_eq!(&picture[..8], b"\x89PNG\r\n\x1a\n", "{}: the code is not a PNG", way.label);
        let width = u32::from_be_bytes([picture[16], picture[17], picture[18], picture[19]]);
        let height = u32::from_be_bytes([picture[20], picture[21], picture[22], picture[23]]);
        assert_eq!((width, height), (328, 328), "{}: the code is not of the one version (328 px)", way.label);
    }
    let mut addresses: Vec<&str> = ways.iter().map(|way| way.url.as_str()).collect();
    addresses.sort_unstable();
    addresses.dedup();
    assert_eq!(addresses.len(), ways.len(), "two ways lead to one address");
}
