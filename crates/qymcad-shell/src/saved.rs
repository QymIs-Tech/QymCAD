//! THE SAVED LAYOUT: the person's changes to the layout, and their record in the settings.
//!
//! The settings keep the layout as `qymcad_settings::LayoutSettings::places`, one free `ron::Value` per panel key - the
//! shell's own record. The record is written field by field with plain values (words for the enums, whole points for
//! the sizes) and read back the same way, so it does not depend on how a serialiser spells an enum, and a record that
//! does not read (a hand-edited file, a field of a later version) is dropped rather than guessed. The fields `tab` and
//! `float` came with the layout edited by hand; a record without them is a panel standing alone at its edge.

use std::collections::BTreeMap;

use qymcad_settings::PanelKey;
use ron::value::Number;
use ron::{Map, Value};

use crate::layout::PanelPlace;
use crate::place::{Edge, Over, Seen};

/// THE PERSON'S LAYOUT: where each panel they moved, hid or resized stands, by its key. Only the changes: a panel
/// standing where it was registered has no record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedLayout {
    places: BTreeMap<PanelKey, PanelPlace>,
}

impl SavedLayout {
    /// A saved layout of these places; a record of a key nobody registers is dropped when it is restored.
    #[must_use]
    pub fn from_places(places: BTreeMap<PanelKey, PanelPlace>) -> SavedLayout {
        SavedLayout { places }
    }

    /// The places, by key.
    #[must_use]
    pub fn places(&self) -> &BTreeMap<PanelKey, PanelPlace> {
        &self.places
    }

    /// The places, taken.
    pub(crate) fn into_places(self) -> BTreeMap<PanelKey, PanelPlace> {
        self.places
    }

    /// THE RECORD FOR THE SETTINGS (`LayoutSettings::places`). Sizes are kept in whole points: a border is dragged by
    /// the pixel, and a fraction of a point is not a place anybody chose.
    #[must_use]
    pub fn to_settings(&self) -> BTreeMap<PanelKey, Value> {
        self.places.iter().map(|(key, place)| (key.clone(), record_of(place))).collect()
    }

    /// THE SAVED LAYOUT FROM THE SETTINGS. A record that does not read is dropped: the panel stands where it was
    /// registered, which is what the person meets after any panel they never moved.
    #[must_use]
    pub fn from_settings(records: &BTreeMap<PanelKey, Value>) -> SavedLayout {
        let places = records.iter().filter_map(|(key, record)| Some((key.clone(), place_of(record)?))).collect();
        SavedLayout { places }
    }
}

const EDGE: &str = "edge";
const STRIP: &str = "strip";
const ORDER: &str = "order";
const ACROSS: &str = "across";
const ALONG: &str = "along";
const SEEN: &str = "seen";
const OVER: &str = "over";
const TAB: &str = "tab";
const FLOAT: &str = "float";
const DEPTH: &str = "depth";
const X: &str = "x";
const Y: &str = "y";
const WIDTH: &str = "width";
const HEIGHT: &str = "height";

fn record_of(place: &PanelPlace) -> Value {
    let mut map = Map::new();
    map.insert(EDGE, Value::String(edge_word(place.edge).to_owned()));
    map.insert(STRIP, Value::Number(Number::U32(place.strip)));
    map.insert(ORDER, Value::Number(Number::U32(place.order)));
    map.insert(ACROSS, size_record(place.across));
    map.insert(ALONG, size_record(place.along));
    map.insert(SEEN, Value::String(seen_word(place.seen).to_owned()));
    map.insert(OVER, Value::String(over_word(place.over).to_owned()));
    map.insert(TAB, Value::Option(place.tab.as_ref().map(|host| Box::new(Value::String(host.0.clone())))));
    map.insert(FLOAT, Value::Option(place.float.and_then(window_record).map(Box::new)));
    if let Some(depth) = place.depth {
        map.insert(DEPTH, Value::Number(Number::U32(depth)));
    }
    Value::Map(map)
}

/// A window in whole points; none for a window that is not finite or not within `i16`.
fn window_record(rect: egui::Rect) -> Option<Value> {
    let whole = |points: f32| {
        qymcad_value::grid_cell(f64::from(points) + 0.5, qymcad_value::CellSide::UNIT)
            .and_then(|points| i16::try_from(points).ok())
            .map(|points| Value::Number(Number::I16(points)))
    };
    let mut map = Map::new();
    map.insert(X, whole(rect.min.x)?);
    map.insert(Y, whole(rect.min.y)?);
    map.insert(WIDTH, whole(rect.width())?);
    map.insert(HEIGHT, whole(rect.height())?);
    Some(Value::Map(map))
}

/// The panel a record stands as a tab with; a field absent is a panel standing alone.
fn tab_of(record: Option<&Value>) -> Result<Option<PanelKey>, Unread> {
    match record {
        None | Some(Value::Option(None) | Value::Unit) => Ok(None),
        Some(Value::Option(Some(inner))) => word(inner).map(|host| Some(PanelKey(host.to_owned()))).ok_or(Unread),
        Some(_) => Err(Unread),
    }
}

/// The window a record floats in; a field absent is a panel at its edge.
fn float_of(record: Option<&Value>) -> Result<Option<egui::Rect>, Unread> {
    let window = match record {
        None | Some(Value::Option(None) | Value::Unit) => return Ok(None),
        Some(Value::Option(Some(inner))) => inner.as_ref(),
        Some(_) => return Err(Unread),
    };
    let Value::Map(map) = window else { return Err(Unread) };
    let field = |name: &str| {
        let Some(Value::Number(number)) = map.get(&Value::String(name.to_owned())) else { return Err(Unread) };
        // a window is a few thousand points across: a record past i16 is not one this program wrote
        let points = integer(*number).and_then(|points| i16::try_from(points).ok()).ok_or(Unread)?;
        Ok(f32::from(points))
    };
    let min = egui::pos2(field(X)?, field(Y)?);
    Ok(Some(egui::Rect::from_min_size(min, egui::vec2(field(WIDTH)?, field(HEIGHT)?))))
}

fn place_of(record: &Value) -> Option<PanelPlace> {
    let Value::Map(map) = record else { return None };
    let field = |name: &str| map.get(&Value::String(name.to_owned()));
    Some(PanelPlace {
        edge: edge_of(word(field(EDGE)?)?)?,
        strip: whole(field(STRIP)?)?,
        order: whole(field(ORDER)?)?,
        across: size_of(field(ACROSS)?).ok()?,
        along: size_of(field(ALONG)?).ok()?,
        seen: seen_of(word(field(SEEN)?)?)?,
        over: over_of(word(field(OVER)?)?)?,
        tab: tab_of(field(TAB)).ok()?,
        float: float_of(field(FLOAT)).ok()?,
        // a record of a layout laid before the depth was kept stands its strips by their edges
        depth: field(DEPTH).and_then(whole),
    })
}

/// A size in whole points, or `None` written as such. A size that is not a whole number of points within `u16` (no
/// window is 65535 points across) is not written.
fn size_record(size: Option<f32>) -> Value {
    let whole = size.and_then(|points| qymcad_value::grid_cell(f64::from(points) + 0.5, qymcad_value::CellSide::UNIT));
    let points = whole.and_then(|points| u16::try_from(points).ok());
    Value::Option(points.map(|points| Box::new(Value::Number(Number::U16(points)))))
}

/// A field of a record that does not read.
struct Unread;

/// A size read back: `Ok(None)` for a size not kept.
fn size_of(record: &Value) -> Result<Option<f32>, Unread> {
    match record {
        Value::Option(None) | Value::Unit => Ok(None),
        Value::Option(Some(inner)) => points(inner).map(|points| Some(f32::from(points))).ok_or(Unread),
        Value::Number(_) => points(record).map(|points| Some(f32::from(points))).ok_or(Unread),
        Value::Bool(_) | Value::Char(_) | Value::Map(_) | Value::String(_) | Value::Bytes(_) | Value::Seq(_) => {
            Err(Unread)
        }
    }
}

fn points(record: &Value) -> Option<u16> {
    let Value::Number(number) = record else { return None };
    u16::try_from(integer(*number)?).ok()
}

fn whole(record: &Value) -> Option<u32> {
    let Value::Number(number) = record else { return None };
    u32::try_from(integer(*number)?).ok()
}

/// An integer of any width or kind the reader of a file may have chosen (`240` and `240.0` alike); none for a
/// fraction or a number that is not finite.
fn integer(number: Number) -> Option<i64> {
    let value = number.into_f64();
    if value.fract() != 0.0 {
        return None;
    }
    qymcad_value::grid_cell(value, qymcad_value::CellSide::UNIT)
}

fn word(record: &Value) -> Option<&str> {
    let Value::String(text) = record else { return None };
    Some(text)
}

fn edge_word(edge: Edge) -> &'static str {
    match edge {
        Edge::Left => "left",
        Edge::Right => "right",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
}

fn edge_of(text: &str) -> Option<Edge> {
    Edge::ALL.into_iter().find(|edge| edge_word(*edge) == text)
}

fn seen_word(seen: Seen) -> &'static str {
    match seen {
        Seen::Shown => "shown",
        Seen::Hidden => "hidden",
        Seen::Folded => "folded",
    }
}

fn seen_of(text: &str) -> Option<Seen> {
    [Seen::Shown, Seen::Hidden, Seen::Folded].into_iter().find(|seen| seen_word(*seen) == text)
}

fn over_word(over: Over) -> &'static str {
    match over {
        Over::Beside => "beside",
        Over::Over => "over",
    }
}

fn over_of(text: &str) -> Option<Over> {
    [Over::Beside, Over::Over].into_iter().find(|over| over_word(*over) == text)
}
