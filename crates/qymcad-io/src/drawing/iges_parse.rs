//! The sections of an IGES file read into entities: the global section for the delimiters and the unit, the
//! directory entries two lines each, the parameter records gathered by the entry they belong to.

use std::collections::HashMap;

use qymcad_value::{CellSide, grid_cell};

use crate::unit::{FileUnit, FileUnitSeen};

/// The columns of a line holding its data; column 73 names the section.
const DATA_COLUMNS: usize = 72;

/// The columns of a parameter line holding its data; 65-72 point back to its directory entry.
const PARAMETER_COLUMNS: usize = 64;

/// The width of a field of a directory entry.
const FIELD: usize = 8;

/// One entity: its directory entry and its parameters.
pub(crate) struct Entity {
    /// The entity type.
    pub(crate) typ: u32,
    /// The form number.
    pub(crate) form: u32,
    /// The directory entry of its transform (type 124), or 0.
    pub(crate) matrix: usize,
    /// Whether it is hidden.
    pub(crate) blanked: Blank,
    /// Its subordinate switch.
    pub(crate) subordinate: Subordinate,
    /// Whether it is an annotation (a note, a dimension), not geometry.
    pub(crate) use_flag: Use,
    /// The parameters, the type first.
    pub(crate) params: Vec<String>,
}

/// The blank status of a directory entry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blank {
    Visible,
    Blanked,
}

/// The use flag of a directory entry, as far as the drawing needs it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Geometry,
    Annotation,
}

/// The subordinate entity switch of a directory entry, digits 3-4 of its status (IGES 5.3, 2.2.4.4.9.2).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subordinate {
    /// 00: referred to by nothing, drawn on its own.
    Independent,
    /// 01: exists only through the entity that refers to it.
    Physically,
    /// 02: exists on its own and is gathered by a grouping entity such as a 402.
    Logically,
    /// 03: both.
    Both,
}

impl Subordinate {
    fn of(digits: &str) -> Subordinate {
        match digits {
            "01" => Subordinate::Physically,
            "02" => Subordinate::Logically,
            "03" => Subordinate::Both,
            _ => Subordinate::Independent,
        }
    }
}

/// An IGES file read into entities.
pub(crate) struct IgesFile {
    pub(crate) entities: HashMap<usize, Entity>,
    /// Directory entries in file order, for a stable order of the curves.
    pub(crate) order: Vec<usize>,
    pub(crate) unit: FileUnitSeen,
}

/// The delimiters of a file.
#[derive(Clone, Copy)]
struct Delimiters {
    parameter: char,
    record: char,
}

/// A parameter record split into fields. A Hollerith string (`5HPADIN`) is one field whatever it holds, since the
/// delimiters may appear inside it.
fn fields(text: &str, d: Delimiters) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        while at(i) == Some(' ') {
            i += 1;
        }
        let start = i;
        while at(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        let field: String = if i > start && at(i) == Some('H') {
            let n: usize = chars.get(start..i).unwrap_or_default().iter().collect::<String>().parse().unwrap_or(0);
            let from = i + 1;
            let to = from.saturating_add(n).min(chars.len());
            i = to;
            chars.get(from..to).unwrap_or_default().iter().collect()
        } else {
            i = start;
            while at(i).is_some_and(|c| c != d.parameter && c != d.record) {
                i += 1;
            }
            chars.get(start..i).unwrap_or_default().iter().collect::<String>().trim().to_owned()
        };
        out.push(field);
        while at(i) == Some(' ') {
            i += 1;
        }
        if at(i).is_none_or(|c| c == d.record) {
            break;
        }
        // the parameter delimiter
        i += 1;
    }
    out
}

/// A real number as IGES writes it (`1.5D2` is 150).
pub(crate) fn num(s: &str) -> Option<f64> {
    s.trim().replace(['D', 'd'], "E").parse().ok()
}

/// An integer as IGES writes it, a real number with no fraction taken too.
pub(crate) fn int(s: &str) -> Option<i64> {
    let t = s.trim();
    t.parse::<i64>().ok().or_else(|| num(t).filter(|v| v.fract() == 0.0).and_then(|v| grid_cell(v, CellSide::UNIT)))
}

/// A pointer to a directory entry: a positive integer.
pub(crate) fn pointer(s: &str) -> Option<usize> {
    int(s).and_then(|v| usize::try_from(v).ok()).filter(|v| *v > 0)
}

/// The unit the file names (global parameters 14 and 15); a flag the program does not know is no unit stated.
fn unit(flag: i64, name: &str) -> FileUnitSeen {
    let unit = match flag {
        1 => Some(FileUnit::Inch),
        2 => Some(FileUnit::Millimetre),
        4 => Some(FileUnit::Foot),
        5 => Some(FileUnit::Mile),
        6 => Some(FileUnit::Metre),
        7 => Some(FileUnit::Kilometre),
        8 => Some(FileUnit::Mil),
        9 => Some(FileUnit::Micron),
        10 => Some(FileUnit::Centimetre),
        11 => Some(FileUnit::Microinch),
        3 => match name.trim().to_ascii_uppercase().as_str() {
            "IN" | "INCH" => Some(FileUnit::Inch),
            "MM" => Some(FileUnit::Millimetre),
            "FT" => Some(FileUnit::Foot),
            "M" => Some(FileUnit::Metre),
            "CM" => Some(FileUnit::Centimetre),
            "UM" => Some(FileUnit::Micron),
            _ => None,
        },
        _ => None,
    };
    unit.map_or(FileUnitSeen::NotStated, FileUnitSeen::Stated)
}

impl IgesFile {
    /// The entities of the text; `None` for a text that is not an IGES file.
    pub(crate) fn parse(text: &str) -> Option<IgesFile> {
        let mut global = String::new();
        let mut directory: Vec<&str> = Vec::new();
        let mut parameters: HashMap<usize, String> = HashMap::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            let (Some(data), Some(section)) = (line.get(..DATA_COLUMNS), line.get(DATA_COLUMNS..=DATA_COLUMNS)) else {
                continue;
            };
            match section {
                "G" => global.push_str(data),
                "D" => directory.push(line),
                "P" => {
                    let de = line.get(PARAMETER_COLUMNS..DATA_COLUMNS).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                    parameters.entry(de).or_default().push_str(line.get(..PARAMETER_COLUMNS).unwrap_or_default());
                }
                _ => {}
            }
        }
        if directory.is_empty() || !directory.len().is_multiple_of(2) {
            return None;
        }
        // the delimiters: a global section may name its own in its first two fields
        let mut d = Delimiters { parameter: ',', record: ';' };
        if let Some(rest) = global.trim_start().strip_prefix("1H") {
            d.parameter = rest.chars().next().unwrap_or(',');
        }
        let head = fields(&global, Delimiters { record: char::from(0), ..d });
        if let Some(second) = head.get(1) {
            d.record = second.chars().next().unwrap_or(';');
        }
        let head = fields(&global, d);
        let flag = head.get(13).and_then(|s| int(s)).unwrap_or(2);
        let unit = unit(flag, head.get(14).map_or("", String::as_str));
        let field = |l: &str, k: usize| l.get(k * FIELD..k * FIELD + FIELD).unwrap_or("").to_owned();
        let mut entities = HashMap::new();
        let mut order = Vec::new();
        for [a, b] in directory.as_chunks::<2>().0 {
            let de: usize = a.get(DATA_COLUMNS + 1..).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let status = format!("{:0>8}", field(a, 8).trim());
            let params = parameters.get(&de).map(|t| fields(t, d)).unwrap_or_default();
            let number = |s: &str| int(s).and_then(|v| u32::try_from(v).ok()).unwrap_or(0);
            entities.insert(
                de,
                Entity {
                    typ: number(&field(a, 0)),
                    form: number(&field(b, 4)),
                    matrix: pointer(&field(a, 6)).unwrap_or(0),
                    blanked: if status.get(0..2) == Some("01") { Blank::Blanked } else { Blank::Visible },
                    subordinate: Subordinate::of(status.get(2..4).unwrap_or("00")),
                    use_flag: if status.get(4..6) == Some("01") { Use::Annotation } else { Use::Geometry },
                    params,
                },
            );
            order.push(de);
        }
        Some(IgesFile { entities, order, unit })
    }
}
