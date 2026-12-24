//! A value fed to the key hasher through its own serialization: every field the file stores, by construction, with no
//! text made. A hand-written list of fields kept missing some (a document's title, a part's colour, a circle's radius,
//! a sketch's notes), and a forgotten field is a lost edit: the document looks saved and closing it loses the change.
//!
//! A number goes in as its bits, a string as its bytes, the bytes of a file as their digest, a variant as its index, a
//! sequence with its length. Each item is preceded by a tag of its kind, so `None` and an empty list, or a unit variant
//! and a number, never feed the same bytes. A map goes in regardless of the order it iterates in - each entry is hashed
//! on its own and the results are added - because two equal maps may iterate in different orders, and the key must not
//! call that an edit.
//!
//! The hash is FNV-1a over 128 bits, written out here rather than taken from the standard library: the standard hasher
//! may change between compiler releases, and the key is stamped into the cache section of a saved file.

use core::fmt;

use qymcad_math::spread;
use serde::ser::{self, Serialize};

/// A running 128-bit FNV-1a hash.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyHasher {
    state: qymcad_math::Fnv128,
}

impl KeyHasher {
    /// A hash of nothing yet.
    pub(crate) fn start() -> KeyHasher {
        KeyHasher { state: qymcad_math::Fnv128::new() }
    }

    /// Feeds bytes.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        self.state.bytes(bytes);
    }

    /// Feeds a number as its sixteen bytes.
    pub(crate) fn number(&mut self, number: u128) {
        self.bytes(&number.to_le_bytes());
    }

    /// Feeds a count.
    pub(crate) fn count(&mut self, count: usize) {
        self.number(u128::from(u64::try_from(count).unwrap_or(u64::MAX)));
    }

    /// Feeds the bytes of a file of `len` bytes by their digest ([`qymcad_math::digest_of_file`]).
    pub(crate) fn digested(&mut self, len: usize, digest: u128) {
        self.bytes(&[Tag::Bytes.byte()]);
        self.count(len);
        self.number(digest);
    }

    /// The hash so far.
    pub(crate) fn finish(self) -> u128 {
        self.state.value()
    }
}

/// Feeds `value` to `hasher` as its serialization describes it. A value whose serialization fails (none of the
/// document's does) feeds what it wrote before the failure and a mark of the failure.
pub(crate) fn feed<T: Serialize + ?Sized>(value: &T, hasher: &mut KeyHasher) {
    if value.serialize(Feed { hasher: &mut *hasher }).is_err() {
        hasher.bytes(&[Tag::Failed.byte()]);
    }
}

/// The kind of an item fed, written before it.
#[derive(Clone, Copy, Debug)]
enum Tag {
    Bool,
    Signed,
    Unsigned,
    Float,
    Char,
    Str,
    Bytes,
    Nothing,
    Something,
    Unit,
    Variant,
    Sequence,
    Map,
    Struct,
    Failed,
}

impl Tag {
    fn byte(self) -> u8 {
        match self {
            Tag::Bool => 1,
            Tag::Signed => 2,
            Tag::Unsigned => 3,
            Tag::Float => 4,
            Tag::Char => 5,
            Tag::Str => 6,
            Tag::Bytes => 7,
            Tag::Nothing => 8,
            Tag::Something => 9,
            Tag::Unit => 10,
            Tag::Variant => 11,
            Tag::Sequence => 12,
            Tag::Map => 13,
            Tag::Struct => 14,
            Tag::Failed => 15,
        }
    }
}

/// The error of a serialization that failed inside a value's own `Serialize`.
#[derive(Debug)]
pub(crate) struct FeedFailed;

impl fmt::Display for FeedFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value could not be fed to the key hasher")
    }
}

impl std::error::Error for FeedFailed {}

impl ser::Error for FeedFailed {
    fn custom<M: fmt::Display>(_message: M) -> FeedFailed {
        FeedFailed
    }
}

/// The serializer that feeds.
struct Feed<'a> {
    hasher: &'a mut KeyHasher,
}

impl Feed<'_> {
    fn tagged(&mut self, tag: Tag) {
        self.hasher.bytes(&[tag.byte()]);
    }

    fn variant(&mut self, index: u32) {
        self.tagged(Tag::Variant);
        self.hasher.bytes(&index.to_le_bytes());
    }
}

/// A sequence, a tuple or a struct being fed: its parts in turn, then their count.
struct Parts<'a> {
    hasher: &'a mut KeyHasher,
    count: usize,
}

impl Parts<'_> {
    fn part<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        self.count = self.count.saturating_add(1);
        value.serialize(Feed { hasher: &mut *self.hasher })
    }

    fn close(self) {
        self.hasher.count(self.count);
    }
}

/// A map being fed: each entry hashed on its own, and their sum and count at the end, so the order does not count.
struct Entries<'a> {
    hasher: &'a mut KeyHasher,
    sum: MapSum,
    entry: Option<KeyHasher>,
}

/// WHAT A MAP COMES TO: the hashes of its entries summed, and how many. The hashes are spread over all their bits first:
/// the raw ones of two points of a sketch with ids one apart, mirrored about the y axis and moved together along it,
/// cancelled, and the edit was taken for no change. A sum, so an entry is put in or taken out without the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MapSum {
    sum: u128,
    count: usize,
}

impl MapSum {
    fn put(&mut self, entry: KeyHasher) {
        self.sum = self.sum.wrapping_add(spread(entry.finish()));
        self.count = self.count.saturating_add(1);
    }

    /// The entry of `key` and `value` put in.
    pub(crate) fn with<K: Serialize, V: Serialize>(&mut self, key: &K, value: &V) {
        self.put(entry_of(key, value));
    }

    /// The entry of `key` and `value`, put in before, taken out.
    pub(crate) fn without<K: Serialize, V: Serialize>(&mut self, key: &K, value: &V) {
        self.sum = self.sum.wrapping_sub(spread(entry_of(key, value).finish()));
        self.count = self.count.saturating_sub(1);
    }

    /// Fed as the store of the map feeds itself: a structure of one field, the map.
    pub(crate) fn feed_store(self, hasher: &mut KeyHasher) {
        hasher.bytes(&[Tag::Struct.byte(), Tag::Map.byte()]);
        self.end(hasher);
        hasher.count(1);
    }

    fn end(self, hasher: &mut KeyHasher) {
        hasher.count(self.count);
        hasher.number(self.sum);
    }
}

/// The hash of an entry of a map: its key, then its value.
fn entry_of<K: Serialize, V: Serialize>(key: &K, value: &V) -> KeyHasher {
    let mut entry = KeyHasher::start();
    feed(key, &mut entry);
    feed(value, &mut entry);
    entry
}

/// The mark a structure of named fields opens with, and the count of its fields it closes with, for a record whose
/// stores are fed by their sums.
pub(crate) fn open_struct(hasher: &mut KeyHasher) {
    hasher.bytes(&[Tag::Struct.byte()]);
}

/// Opens a sequence as a serialization opens one; its count closes it.
pub(crate) fn open_sequence(hasher: &mut KeyHasher) {
    hasher.bytes(&[Tag::Sequence.byte()]);
}

impl<'a> ser::Serializer for Feed<'a> {
    type Ok = ();
    type Error = FeedFailed;
    type SerializeSeq = Parts<'a>;
    type SerializeTuple = Parts<'a>;
    type SerializeTupleStruct = Parts<'a>;
    type SerializeTupleVariant = Parts<'a>;
    type SerializeMap = Entries<'a>;
    type SerializeStruct = Parts<'a>;
    type SerializeStructVariant = Parts<'a>;

    fn serialize_bool(mut self, v: bool) -> Result<(), FeedFailed> {
        self.tagged(Tag::Bool);
        self.hasher.bytes(&[u8::from(v)]);
        Ok(())
    }

    fn serialize_i8(self, v: i8) -> Result<(), FeedFailed> {
        self.serialize_i128(i128::from(v))
    }

    fn serialize_i16(self, v: i16) -> Result<(), FeedFailed> {
        self.serialize_i128(i128::from(v))
    }

    fn serialize_i32(self, v: i32) -> Result<(), FeedFailed> {
        self.serialize_i128(i128::from(v))
    }

    fn serialize_i64(self, v: i64) -> Result<(), FeedFailed> {
        self.serialize_i128(i128::from(v))
    }

    fn serialize_i128(mut self, v: i128) -> Result<(), FeedFailed> {
        self.tagged(Tag::Signed);
        self.hasher.bytes(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<(), FeedFailed> {
        self.serialize_u128(u128::from(v))
    }

    fn serialize_u16(self, v: u16) -> Result<(), FeedFailed> {
        self.serialize_u128(u128::from(v))
    }

    fn serialize_u32(self, v: u32) -> Result<(), FeedFailed> {
        self.serialize_u128(u128::from(v))
    }

    fn serialize_u64(self, v: u64) -> Result<(), FeedFailed> {
        self.serialize_u128(u128::from(v))
    }

    fn serialize_u128(mut self, v: u128) -> Result<(), FeedFailed> {
        self.tagged(Tag::Unsigned);
        self.hasher.number(v);
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<(), FeedFailed> {
        self.serialize_f64(f64::from(v))
    }

    fn serialize_f64(mut self, v: f64) -> Result<(), FeedFailed> {
        self.tagged(Tag::Float);
        self.hasher.bytes(&v.to_bits().to_le_bytes());
        Ok(())
    }

    fn serialize_char(mut self, v: char) -> Result<(), FeedFailed> {
        self.tagged(Tag::Char);
        self.hasher.bytes(&u32::from(v).to_le_bytes());
        Ok(())
    }

    fn serialize_str(mut self, v: &str) -> Result<(), FeedFailed> {
        self.tagged(Tag::Str);
        self.hasher.count(v.len());
        self.hasher.bytes(v.as_bytes());
        Ok(())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<(), FeedFailed> {
        self.hasher.digested(v.len(), qymcad_math::digest_of_file(v));
        Ok(())
    }

    fn serialize_none(mut self) -> Result<(), FeedFailed> {
        self.tagged(Tag::Nothing);
        Ok(())
    }

    fn serialize_some<T: Serialize + ?Sized>(mut self, value: &T) -> Result<(), FeedFailed> {
        self.tagged(Tag::Something);
        value.serialize(self)
    }

    fn serialize_unit(mut self) -> Result<(), FeedFailed> {
        self.tagged(Tag::Unit);
        Ok(())
    }

    fn serialize_unit_struct(mut self, _name: &'static str) -> Result<(), FeedFailed> {
        self.tagged(Tag::Unit);
        Ok(())
    }

    fn serialize_unit_variant(
        mut self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
    ) -> Result<(), FeedFailed> {
        self.variant(variant_index);
        Ok(())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _name: &'static str, value: &T) -> Result<(), FeedFailed> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        mut self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        value: &T,
    ) -> Result<(), FeedFailed> {
        self.variant(variant_index);
        value.serialize(self)
    }

    fn serialize_seq(mut self, _len: Option<usize>) -> Result<Parts<'a>, FeedFailed> {
        self.tagged(Tag::Sequence);
        Ok(Parts { hasher: self.hasher, count: 0 })
    }

    fn serialize_tuple(self, len: usize) -> Result<Parts<'a>, FeedFailed> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(self, _name: &'static str, len: usize) -> Result<Parts<'a>, FeedFailed> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        mut self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Parts<'a>, FeedFailed> {
        self.variant(variant_index);
        Ok(Parts { hasher: self.hasher, count: 0 })
    }

    fn serialize_map(mut self, _len: Option<usize>) -> Result<Entries<'a>, FeedFailed> {
        self.tagged(Tag::Map);
        Ok(Entries { hasher: self.hasher, sum: MapSum::default(), entry: None })
    }

    fn serialize_struct(mut self, _name: &'static str, _len: usize) -> Result<Parts<'a>, FeedFailed> {
        self.tagged(Tag::Struct);
        Ok(Parts { hasher: self.hasher, count: 0 })
    }

    fn serialize_struct_variant(
        mut self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Parts<'a>, FeedFailed> {
        self.variant(variant_index);
        Ok(Parts { hasher: self.hasher, count: 0 })
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}

impl ser::SerializeSeq for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTuple for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTupleStruct for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeTupleVariant for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeStruct for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, _key: &'static str, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn skip_field(&mut self, _key: &'static str) -> Result<(), FeedFailed> {
        self.hasher.bytes(&[Tag::Nothing.byte()]);
        Ok(())
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeStructVariant for Parts<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, _key: &'static str, value: &T) -> Result<(), FeedFailed> {
        self.part(value)
    }

    fn skip_field(&mut self, _key: &'static str) -> Result<(), FeedFailed> {
        self.hasher.bytes(&[Tag::Nothing.byte()]);
        Ok(())
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.close();
        Ok(())
    }
}

impl ser::SerializeMap for Entries<'_> {
    type Ok = ();
    type Error = FeedFailed;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), FeedFailed> {
        let mut entry = KeyHasher::start();
        let fed = key.serialize(Feed { hasher: &mut entry });
        self.entry = Some(entry);
        fed
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), FeedFailed> {
        let mut entry = self.entry.take().unwrap_or_else(KeyHasher::start);
        let fed = value.serialize(Feed { hasher: &mut entry });
        self.sum.put(entry);
        fed
    }

    fn end(self) -> Result<(), FeedFailed> {
        self.sum.end(self.hasher);
        Ok(())
    }
}
