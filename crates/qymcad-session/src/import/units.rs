//! The units of a model brought in: the factor that is a unit, the size of a model against the sizes taken without
//! asking, and the unit last chosen for each format whose files name none.

use std::collections::BTreeMap;

use qymcad_io::{FORMATS, FileUnit, FormatId};

/// The smallest side of a model taken without asking, in mm: under it, a file drawn in metres or inches is likely.
const SMALLEST_MM: f64 = 1.0;

/// The largest side of a model taken without asking, in mm: past it, a file drawn in microns or with its unit wrong is
/// likely. Both ends were met in sample files, and no part a person imports is either size.
const LARGEST_MM: f64 = 10_000.0;

/// A factor typed within this share of a unit's length is that unit (25.4 typed is the inch): a typed number keeps far
/// more digits than this, and no two units of the table are nearer than a share of 0.016 (the mil and the micron).
const SAME_FACTOR: f64 = 1e-9;

/// A factor set for a model and the one it is compared with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// The factor set.
    pub set: f64,
    /// The factor it is compared with.
    pub with: f64,
}

impl Factors {
    /// Whether the two are one factor: within a share `SAME_FACTOR` of the one compared with. The one judge of a
    /// factor, so a button of the window lit for a unit is the unit the landing remembers.
    #[must_use]
    pub fn same(self) -> bool {
        (self.set - self.with).abs() <= SAME_FACTOR * self.with.abs()
    }
}

/// THE UNIT BY ITS FACTOR: the unit offered ([`FileUnit::ASKED`]) whose length in millimetres is `factor`, if any.
#[must_use]
pub fn unit_by_factor(factor: f64) -> Option<FileUnit> {
    FileUnit::ASKED.into_iter().find(|unit| Factors { set: factor, with: unit.length().mm }.same())
}

/// How the size of a model brought in stands against the sizes taken without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSize {
    /// Its largest side is under `SMALLEST_MM`: a file drawn in metres or inches is likely.
    Small,
    /// Between the two: taken without asking.
    Usual,
    /// Its largest side is past `LARGEST_MM`: a file drawn in microns or with its unit wrong is likely.
    Large,
}

impl ModelSize {
    /// The size of a model whose largest side is `largest`, mm.
    #[must_use]
    pub fn of(largest: f64) -> ModelSize {
        if largest < SMALLEST_MM {
            ModelSize::Small
        } else if largest > LARGEST_MM {
            ModelSize::Large
        } else {
            ModelSize::Usual
        }
    }
}

/// THE UNIT LAST CHOSEN FOR EACH FORMAT WHOSE FILES NAME NONE (STL, OBJ, PLY): the next file of the format comes in
/// the same, as a person who draws in inches does not answer "inches" for every file. Kept by the session across
/// documents; the program keeps it between runs in the state of the machine as codes of formats and units
/// ([`ImportUnits::from_codes`], [`ImportUnits::codes`]), which never translate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportUnits {
    pub(super) by_format: BTreeMap<FormatId, FileUnit>,
}

impl ImportUnits {
    /// The units of `codes`: the name of a format of the table to the code of a unit
    /// ([`qymcad_io::FileUnit::code`]); a pair naming no format or no unit is left out.
    #[must_use]
    pub fn from_codes(codes: &BTreeMap<String, String>) -> ImportUnits {
        let mut by_format = BTreeMap::new();
        for format in FORMATS {
            let unit = codes.get(format.name).and_then(|code| FileUnit::of_code(code));
            if let Some(unit) = unit {
                by_format.insert(format.id, unit);
            }
        }
        ImportUnits { by_format }
    }

    /// The units as codes, for the state of the machine.
    #[must_use]
    pub fn codes(&self) -> BTreeMap<String, String> {
        self.by_format.iter().map(|(format, unit)| (format.format().name.to_owned(), unit.code().to_owned())).collect()
    }

    /// The unit last chosen for `format`.
    #[must_use]
    pub fn of(&self, format: FormatId) -> Option<FileUnit> {
        self.by_format.get(&format).copied()
    }
}
