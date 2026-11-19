//! The units a file's numbers can be in, as files name them and as a person picks them, and whether a file said
//! which unit it is in.

use qymcad_math::Length;

/// A unit of length a file can be written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileUnit {
    /// A thousandth of a millimetre.
    Micron,
    /// The millimetre, the unit of the program.
    Millimetre,
    /// Ten millimetres.
    Centimetre,
    /// A thousand millimetres.
    Metre,
    /// A thousand metres (IGES).
    Kilometre,
    /// 25.4 mm.
    Inch,
    /// 304.8 mm.
    Foot,
    /// 1,609,344 mm (IGES).
    Mile,
    /// A thousandth of an inch (IGES).
    Mil,
    /// A millionth of an inch (IGES).
    Microinch,
}

/// Whether a file said which unit its numbers are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileUnitSeen {
    /// The file names its unit; the numbers read are already in millimetres.
    Stated(FileUnit),
    /// The file names none (STL, OBJ, PLY, DXF): the numbers are taken as millimetres, and the person may be asked.
    NotStated,
}

impl FileUnit {
    /// The units a person is offered when a file names none, the metric ones smallest first, then the imperial ones.
    pub const ASKED: [FileUnit; 6] =
        [FileUnit::Micron, FileUnit::Millimetre, FileUnit::Centimetre, FileUnit::Metre, FileUnit::Inch, FileUnit::Foot];

    /// The length of the unit.
    #[must_use]
    pub const fn length(self) -> Length {
        Length::mm(match self {
            FileUnit::Micron => 0.001,
            FileUnit::Millimetre => 1.0,
            FileUnit::Centimetre => 10.0,
            FileUnit::Metre => 1000.0,
            FileUnit::Kilometre => 1_000_000.0,
            FileUnit::Inch => 25.4,
            FileUnit::Foot => 304.8,
            FileUnit::Mile => 1_609_344.0,
            FileUnit::Mil => 0.0254,
            FileUnit::Microinch => 0.000_025_4,
        })
    }

    /// The unit a 3MF or an AMF names in its `unit` attribute. AMF writes `feet` where 3MF writes `foot`, and only
    /// 3MF knows the centimetre; both words are taken from either file.
    #[must_use]
    pub fn of_word(word: &str) -> Option<FileUnit> {
        Some(match word {
            "micron" => FileUnit::Micron,
            "millimeter" => FileUnit::Millimetre,
            "centimeter" => FileUnit::Centimetre,
            "meter" => FileUnit::Metre,
            "inch" => FileUnit::Inch,
            "foot" | "feet" => FileUnit::Foot,
            _ => return None,
        })
    }

    /// A stable name for the settings file, never translated.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            FileUnit::Micron => "micron",
            FileUnit::Millimetre => "mm",
            FileUnit::Centimetre => "cm",
            FileUnit::Metre => "m",
            FileUnit::Kilometre => "km",
            FileUnit::Inch => "inch",
            FileUnit::Foot => "foot",
            FileUnit::Mile => "mile",
            FileUnit::Mil => "mil",
            FileUnit::Microinch => "microinch",
        }
    }

    /// The unit whose [`FileUnit::code`] this is.
    #[must_use]
    pub fn of_code(code: &str) -> Option<FileUnit> {
        [
            FileUnit::Micron,
            FileUnit::Millimetre,
            FileUnit::Centimetre,
            FileUnit::Metre,
            FileUnit::Kilometre,
            FileUnit::Inch,
            FileUnit::Foot,
            FileUnit::Mile,
            FileUnit::Mil,
            FileUnit::Microinch,
        ]
        .into_iter()
        .find(|u| u.code() == code)
    }
}
