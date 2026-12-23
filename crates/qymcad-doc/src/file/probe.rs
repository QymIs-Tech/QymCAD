//! The walk over a document file that finds the first number that is not finite and the first place nested past the
//! limit, with its path.
//!
//! It walks the file through the file's own serialisation, so every field of every record is reached without a list
//! of fields kept by hand beside the records: a number added to a record is checked from the day it is added. The walk
//! writes nothing and stops at the first finding.

use std::fmt;

use serde::Serialize;
use serde::ser::{
    self, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple, SerializeTupleStruct,
    SerializeTupleVariant, Serializer,
};

use super::{DocumentFile, FieldPath, LoadError, PathStep};

/// The serde name of [`crate::Store`]. A store is a map by id in the file's eyes; its one field (`items`) is not a
/// step a person reading a path needs.
const STORE: &str = "Store";

/// Checks every number of `file` is finite and nothing in it nests deeper than `limit` structures.
pub(super) fn check(file: &DocumentFile, limit: usize) -> Result<(), LoadError> {
    walked(file, limit).map_err(|stop| stop.error)
}

/// Whether every number `value` stores is finite: the same walk with no limit of depth, the path it found not read.
/// What the audit asks of every record. A value whose serialisation fails is not finite: a file could not hold it.
pub(crate) fn all_finite<T: Serialize>(value: &T) -> bool {
    walked(value, usize::MAX).is_ok()
}

/// The walk over `value`, stopped at the first number that is not finite or the first place past `limit`.
fn walked<T: Serialize>(value: &T, limit: usize) -> Result<(), Stop> {
    let mut walk = Walk { path: Vec::new(), frames: Vec::new(), limit, mode: Mode::Walk, key: None };
    value.serialize(&mut walk)
}

/// Where the walk stands.
struct Walk {
    /// The path from the root of the file to the value being walked.
    path: Vec<PathStep>,
    /// The structures open around it; their count is the depth.
    frames: Vec<Frame>,
    /// The deepest the walk follows.
    limit: usize,
    /// Whether a value or the key of a map entry is being walked.
    mode: Mode,
    /// The step the key being walked gives the entry, once known.
    key: Option<PathStep>,
}

/// What is being walked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// A value: its numbers are checked.
    Walk,
    /// The key of a map entry: its first id or name names the entry.
    Key,
}

/// One open structure.
struct Frame {
    /// The place of its next element or entry.
    next: usize,
    /// Whether its field names are steps of the path.
    fields: Fields,
    /// Whether opening it put a variant step on the path.
    opened: Opened,
    /// The step of the map entry whose key was walked and whose value is next.
    entry: Option<PathStep>,
}

/// Whether the names of a structure's fields are steps of the path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fields {
    /// They are.
    Shown,
    /// They are not (a [`crate::Store`]).
    Hidden,
}

/// What opening a structure put on the path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opened {
    /// Nothing.
    Plain,
    /// The step of a variant, taken off when the structure closes.
    Variant,
}

/// The walk's stop: a finding, carried out through the serialiser's error.
#[derive(Debug)]
struct Stop {
    error: LoadError,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.error)
    }
}

impl std::error::Error for Stop {}

impl ser::Error for Stop {
    fn custom<T: fmt::Display>(message: T) -> Stop {
        Stop { error: LoadError::Syntax { message: message.to_string() } }
    }
}

impl Walk {
    /// The place being walked.
    fn at(&self) -> FieldPath {
        FieldPath::Field(self.path.clone())
    }

    /// Opens a structure, with the step of its variant when it is one; refused past the limit.
    fn open(&mut self, fields: Fields, variant: Option<&'static str>) -> Result<(), Stop> {
        let opened = match variant {
            Some(name) => {
                self.path.push(PathStep::Variant(name));
                Opened::Variant
            }
            None => Opened::Plain,
        };
        self.frames.push(Frame { next: 0, fields, opened, entry: None });
        if self.frames.len() > self.limit {
            return Err(Stop { error: LoadError::TooDeep { at: self.at(), limit: self.limit } });
        }
        Ok(())
    }

    /// Closes the innermost structure.
    fn close(&mut self) {
        let opened = self.frames.pop().map(|frame| frame.opened);
        if opened == Some(Opened::Variant) {
            self.path.pop();
        }
    }

    /// The place of the next element or entry of the innermost structure.
    fn next_place(&mut self) -> usize {
        self.frames.last_mut().map_or(0, |frame| {
            let place = frame.next;
            frame.next = frame.next.saturating_add(1);
            place
        })
    }

    /// Walks `value` one `step` further down the path.
    fn inside<T: ?Sized + Serialize>(&mut self, step: Option<PathStep>, value: &T) -> Result<(), Stop> {
        match step {
            Some(step) => {
                self.path.push(step);
                value.serialize(&mut *self)?;
                self.path.pop();
                Ok(())
            }
            None => value.serialize(&mut *self),
        }
    }

    /// Walks a field of the innermost structure.
    fn field<T: ?Sized + Serialize>(&mut self, name: &'static str, value: &T) -> Result<(), Stop> {
        let fields = self.frames.last().map_or(Fields::Shown, |frame| frame.fields);
        let step = match fields {
            Fields::Shown => Some(PathStep::Field(name)),
            Fields::Hidden => None,
        };
        self.inside(step, value)
    }

    /// Walks an element of the innermost list.
    fn element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        let place = self.next_place();
        self.inside(Some(PathStep::Item(place)), value)
    }

    /// A number: refused when it is not finite and is part of a value.
    fn number(&self, value: f64) -> Result<(), Stop> {
        if self.mode == Mode::Walk && !value.is_finite() {
            return Err(Stop { error: LoadError::NotFinite { at: self.at() } });
        }
        Ok(())
    }

    /// An id or a name met while a key is walked names the entry.
    fn key_part(&mut self, step: PathStep) {
        if self.mode == Mode::Key && self.key.is_none() {
            self.key = Some(step);
        }
    }
}

impl Serializer for &mut Walk {
    type Ok = ();
    type Error = Stop;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    fn serialize_bool(self, _value: bool) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_i8(self, _value: i8) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_i16(self, _value: i16) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_i32(self, _value: i32) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_i64(self, _value: i64) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_i128(self, _value: i128) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_u8(self, _value: u8) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_u16(self, _value: u16) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_u32(self, _value: u32) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_u64(self, value: u64) -> Result<(), Stop> {
        self.key_part(PathStep::Id(value));
        Ok(())
    }

    fn serialize_u128(self, _value: u128) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_f32(self, value: f32) -> Result<(), Stop> {
        self.number(f64::from(value))
    }

    fn serialize_f64(self, value: f64) -> Result<(), Stop> {
        self.number(value)
    }

    fn serialize_char(self, _value: char) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_str(self, value: &str) -> Result<(), Stop> {
        self.key_part(PathStep::Name(value.to_owned()));
        Ok(())
    }

    /// The walk takes the bytes of an embedded file as one run, as the key of the document does: walked one by one, a
    /// mesh of 55 MB held the window for 220 ms at every edit.
    fn is_human_readable(&self) -> bool {
        false
    }

    fn serialize_bytes(self, _value: &[u8]) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_none(self) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), Stop> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_unit_variant(self, _name: &'static str, _index: u32, _variant: &'static str) -> Result<(), Stop> {
        Ok(())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _name: &'static str, value: &T) -> Result<(), Stop> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Stop> {
        self.open(Fields::Shown, Some(variant))?;
        value.serialize(&mut *self)?;
        self.close();
        Ok(())
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self, Stop> {
        self.open(Fields::Shown, None)?;
        Ok(self)
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self, Stop> {
        self.open(Fields::Shown, None)?;
        Ok(self)
    }

    fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Self, Stop> {
        self.open(Fields::Shown, None)?;
        Ok(self)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self, Stop> {
        self.open(Fields::Shown, Some(variant))?;
        Ok(self)
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self, Stop> {
        self.open(Fields::Shown, None)?;
        Ok(self)
    }

    fn serialize_struct(self, name: &'static str, _len: usize) -> Result<Self, Stop> {
        let fields = if name == STORE { Fields::Hidden } else { Fields::Shown };
        self.open(fields, None)?;
        Ok(self)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _len: usize,
    ) -> Result<Self, Stop> {
        self.open(Fields::Shown, Some(variant))?;
        Ok(self)
    }
}

impl SerializeSeq for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeTuple for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeTupleStruct for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeTupleVariant for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeMap for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Stop> {
        let place = self.next_place();
        self.mode = Mode::Key;
        self.key = None;
        let walked = key.serialize(&mut **self);
        self.mode = Mode::Walk;
        walked?;
        let step = self.key.take().unwrap_or(PathStep::Entry(place));
        if let Some(frame) = self.frames.last_mut() {
            frame.entry = Some(step);
        }
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Stop> {
        let step = self.frames.last_mut().and_then(|frame| frame.entry.take());
        self.inside(step, value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeStruct for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, name: &'static str, value: &T) -> Result<(), Stop> {
        self.field(name, value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}

impl SerializeStructVariant for &mut Walk {
    type Ok = ();
    type Error = Stop;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, name: &'static str, value: &T) -> Result<(), Stop> {
        self.field(name, value)
    }

    fn end(self) -> Result<(), Stop> {
        self.close();
        Ok(())
    }
}
