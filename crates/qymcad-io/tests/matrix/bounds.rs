//! A glTF accessor is read only where its data is. The header fields that place it - the accessor's count and offset,
//! its view's offset, length and stride, the length of the buffer - are generated over their whole range (zero,
//! small, past the data, past `u32`, past `u64` sums, negative, fractional, text, missing), and the read is judged
//! against the bounds worked out here from the specification: an accessor whose last item ends past its view or its
//! buffer, a stride narrower than one item, a field that is no whole number is refused naming the accessor, and the
//! refusal comes before anything is reserved by the count (a count past the data never reaches an allocation; a
//! reservation of it would abort the check). An accessor inside its data reads.

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use qymcad_io::{ElementKind, FileRefusal, FileSpot, FormatId, NoSideFiles, ReadLimits, read_mesh};
use serde_json::{Value, json};

use crate::generate::{cases, run_generated};

/// The bytes of one item of the position accessor: three single-precision numbers.
const ITEM: u64 = 12;

/// A header field as a file may write it.
#[derive(Clone, Debug)]
enum Field {
    /// Not written.
    Missing,
    /// A whole number.
    Whole(u64),
    /// A negative number.
    Negative(i64),
    /// A number with a fraction.
    Fraction(f64),
    /// Text where a number belongs.
    Text,
}

impl Field {
    fn json(&self) -> Option<Value> {
        match self {
            Field::Missing => None,
            Field::Whole(n) => Some(json!(n)),
            Field::Negative(n) => Some(json!(n)),
            Field::Fraction(x) => Some(json!(x)),
            Field::Text => Some(json!("12")),
        }
    }

    /// What the field gives as the specification reads it.
    fn read(&self) -> FieldRead {
        match self {
            Field::Missing => FieldRead::Missing,
            Field::Whole(n) => FieldRead::Number(*n),
            Field::Negative(_) | Field::Fraction(_) | Field::Text => FieldRead::NotWhole,
        }
    }
}

/// A header field as the specification reads it.
#[derive(Clone, Copy)]
enum FieldRead {
    Missing,
    Number(u64),
    /// Written, but no whole number: no place in the data.
    NotWhole,
}

/// The number of a field that has a default where it is missing; `None` for a field that is no whole number.
fn or_default(read: FieldRead, default: u64) -> Option<u64> {
    match read {
        FieldRead::Missing => Some(default),
        FieldRead::Number(n) => Some(n),
        FieldRead::NotWhole => None,
    }
}

/// A field whose numbers lie mostly around `near` and sometimes anywhere, and sometimes not a number at all.
fn field(near: u64) -> impl Strategy<Value = Field> {
    prop_oneof![
        3 => Just(Field::Missing),
        12 => (0..=near).prop_map(Field::Whole),
        3 => prop_oneof![
            Just(u64::from(u32::MAX)),
            Just(4_000_000_000u64),
            Just(u64::MAX),
            Just(u64::MAX / ITEM),
            any::<u64>(),
        ]
        .prop_map(Field::Whole),
        1 => (i64::MIN..0).prop_map(Field::Negative),
        1 => (0.1f64..1000.0).prop_map(|x| Field::Fraction(x.floor() + 0.5)),
        1 => Just(Field::Text),
    ]
}

/// The header of one position accessor and its view, and the length of the buffer they read.
#[derive(Clone, Debug)]
struct Header {
    count: Field,
    accessor_offset: Field,
    view_offset: Field,
    view_length: Field,
    stride: Field,
    buffer: usize,
}

fn header() -> impl Strategy<Value = Header> {
    (field(12), field(48), field(48), field(96), field(40), 0usize..160).prop_map(
        |(count, accessor_offset, view_offset, view_length, stride, buffer)| Header {
            count,
            accessor_offset,
            view_offset,
            view_length,
            stride,
            buffer,
        },
    )
}

impl Header {
    /// Whether the specification puts every item of the accessor inside its view and its buffer.
    fn in_bounds(&self) -> bool {
        let FieldRead::Number(count) = self.count.read() else { return false };
        let (Some(accessor), Some(view)) =
            (or_default(self.accessor_offset.read(), 0), or_default(self.view_offset.read(), 0))
        else {
            return false;
        };
        let length = match self.view_length.read() {
            FieldRead::Missing => None,
            FieldRead::Number(n) => Some(n),
            FieldRead::NotWhole => return false,
        };
        let buffer = u128::from(u64::try_from(self.buffer).expect("a small buffer"));
        let stride = match self.stride.read() {
            FieldRead::Missing | FieldRead::Number(0) => ITEM,
            FieldRead::Number(s) if s >= ITEM => s,
            FieldRead::Number(_) | FieldRead::NotWhole => return false,
        };
        let start = u128::from(view) + u128::from(accessor);
        let view_end = length.map_or(buffer, |l| u128::from(view) + u128::from(l));
        // an offset or an end past every place a file has is broken whatever the count
        let farthest = u128::from(u64::try_from(usize::MAX).expect("a 64-bit machine"));
        if start > farthest || view_end > farthest {
            return false;
        }
        if count == 0 {
            return true;
        }
        let end = start + u128::from(count - 1) * u128::from(stride) + u128::from(ITEM);
        end <= view_end && end <= buffer
    }

    /// The file: one triangle drawn from the accessor's first three positions, no indices.
    fn file(&self) -> Vec<u8> {
        // every four bytes anywhere in the buffer make a finite number between 1/128 and 2 (metres), so a read inside
        // the data never stops at a NaN of a misaligned window nor at a point past the farthest coordinate
        const BYTES: [u8; 5] = [0x3C, 0x3D, 0x3E, 0x3F, 0x3D];
        let bin: Vec<u8> = (0..self.buffer).map(|k| BYTES[k % BYTES.len()]).collect();
        let mut accessor = json!({"bufferView": 0, "componentType": 5126, "type": "VEC3"});
        let mut view = json!({"buffer": 0});
        let put = |object: &mut Value, key: &str, field: &Field| {
            if let Some(v) = field.json() {
                object[key] = v;
            }
        };
        put(&mut accessor, "count", &self.count);
        put(&mut accessor, "byteOffset", &self.accessor_offset);
        put(&mut view, "byteOffset", &self.view_offset);
        put(&mut view, "byteLength", &self.view_length);
        put(&mut view, "byteStride", &self.stride);
        let doc = json!({
            "asset": {"version": "2.0"},
            "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [accessor],
            "bufferViews": [view],
            "buffers": [{"byteLength": bin.len(), "uri": format!("data:application/octet-stream;base64,{}", base64(&bin))}]
        });
        serde_json::to_vec(&doc).expect("json")
    }
}

/// Base64 for a data URI.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut n = 0u32;
        for (k, b) in chunk.iter().enumerate() {
            n |= u32::from(*b) << (16 - 8 * k);
        }
        for k in 0..=chunk.len() {
            let six = usize::try_from((n >> (18 - 6 * k)) & 63).expect("six bits");
            out.push(char::from(ALPHABET[six]));
        }
        for _ in chunk.len()..3 {
            out.push('=');
        }
    }
    out
}

#[test]
fn every_glb_accessor_is_read_only_inside_its_view_and_buffer() {
    let refused =
        FileRefusal::Broken { format: FormatId::Glb, at: FileSpot::Element { kind: ElementKind::Accessor, number: 1 } };
    run_generated("a generated accessor header", &header(), cases(512), |head| {
        let got = read_mesh(&head.file(), FormatId::Glb, &ReadLimits::STANDARD, &NoSideFiles);
        let accessor_refused = got.as_ref().err() == Some(&refused);
        match (head.in_bounds(), accessor_refused) {
            (true, false) | (false, true) => Ok(()),
            (true, true) => Err(TestCaseError::fail("an accessor inside its data is refused")),
            (false, false) => Err(TestCaseError::fail(format!("an accessor past its data is not refused: {got:?}"))),
        }
    });
}

/// Whether a named case reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    Yes,
    No,
}

/// A named case of the reported faults.
struct Named {
    why: &'static str,
    head: Header,
    reads: Reads,
}

/// The cases the generated header must judge alike: the reported faults, each named.
#[test]
fn the_named_accessor_cases_are_judged_as_the_bounds_say() {
    let whole = Field::Whole;
    let refused = |why, head| Named { why, head, reads: Reads::No };
    let rows = [
        refused("a count far past the data", Header { count: whole(4_000_000_000), ..honest() }),
        refused(
            "a stride of 0 with a huge count",
            Header { count: whole(4_000_000_000), stride: whole(0), ..honest() },
        ),
        refused("a huge stride", Header { stride: whole(4_000_000_000), ..honest() }),
        refused("a stride narrower than one item", Header { stride: whole(4), ..honest() }),
        refused("data past its view", Header { view_length: whole(24), ..honest() }),
        refused("an offset that overflows", Header { accessor_offset: whole(u64::MAX), ..honest() }),
        refused("a negative offset", Header { view_offset: Field::Negative(-12), ..honest() }),
        refused("a stride written as text", Header { stride: Field::Text, ..honest() }),
        Named { why: "an honest accessor", head: honest(), reads: Reads::Yes },
        Named {
            why: "an honest accessor with its stride",
            head: Header { stride: whole(12), ..honest() },
            reads: Reads::Yes,
        },
    ];
    let mut failures = Vec::new();
    for Named { why, head, reads } in rows {
        let bounds = if head.in_bounds() { Reads::Yes } else { Reads::No };
        if bounds != reads {
            failures.push(format!("{why}: the bounds of the check say {bounds:?}"));
        }
        let got = read_mesh(&head.file(), FormatId::Glb, &ReadLimits::STANDARD, &NoSideFiles);
        if (if got.is_ok() { Reads::Yes } else { Reads::No }) != reads {
            failures.push(format!("{why}: {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Three positions, packed, in a buffer of exactly their bytes.
fn honest() -> Header {
    Header {
        count: Field::Whole(3),
        accessor_offset: Field::Missing,
        view_offset: Field::Missing,
        view_length: Field::Whole(36),
        stride: Field::Missing,
        buffer: 36,
    }
}
