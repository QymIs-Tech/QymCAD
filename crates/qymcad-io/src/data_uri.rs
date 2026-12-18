//! BASE64 AS A `data:` ADDRESS CARRIES IT: the bytes of a buffer read out of a glTF, a picture written into a page.
//! The one job owned here: bytes to base64 and back (RFC 4648: the standard alphabet written, the URL-safe one read
//! too, padding written and passed over when read).

/// The alphabet written.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// BASE64 OF `bytes`, padded to whole groups of four.
#[must_use]
pub fn base64_of(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0_u8; 4];
        if let Some(room) = group.get_mut(1..=chunk.len()) {
            room.copy_from_slice(chunk);
        }
        let all = u32::from_be_bytes(group);
        for k in 0..4_u32 {
            if usize::try_from(k).is_ok_and(|k| k <= chunk.len()) {
                let index = usize::try_from((all >> (18 - 6 * k)) & 0x3f).unwrap_or_default();
                out.push(char::from(ALPHABET.get(index).copied().unwrap_or(b'A')));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// THE BYTES OF THE BASE64 `text`; `None` for a character of neither alphabet. Whitespace and padding are passed over.
#[must_use]
pub fn bytes_of_base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        }))
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3 + 3);
    for chunk in clean.chunks(4) {
        let mut all = 0_u32;
        for (k, c) in (0_u32..).zip(chunk) {
            all |= value(*c)? << (18 - 6 * k);
        }
        out.extend_from_slice(all.to_be_bytes().get(1..chunk.len())?);
    }
    Some(out)
}
