//! Why a picture was not made, and how that is told to the person: a key per variant and its tone, every match
//! exhaustive.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::PixelSize;

/// Why a picture was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureRefused {
    /// A side of the size asked has no pixels.
    Empty {
        /// The size asked.
        size: PixelSize,
    },
    /// The size asked holds more pixels than a picture may.
    TooLarge {
        /// The size asked.
        size: PixelSize,
        /// The most pixels a picture holds.
        most: u64,
    },
    /// The pixels given are not one per place of the size.
    Mismatch {
        /// The size.
        size: PixelSize,
        /// How many pixels were given.
        given: usize,
    },
    /// The bytes are not a PNG file this program reads.
    Unreadable {
        /// How many bytes there were.
        bytes: usize,
    },
    /// The PNG encoder refused the picture.
    NotWritten {
        /// The size of the picture.
        size: PixelSize,
    },
    /// Nothing is shown: a thumbnail of no body frames nothing.
    NothingShown,
    /// A part of the work of the frame unwound; the frame was not finished.
    Unfinished,
    /// The renderer has drawn no frame the size asked can be read from: nothing drawn yet, or a frame of another
    /// size than the one asked or a whole multiple of it.
    NotDrawn {
        /// The size asked.
        size: PixelSize,
    },
    /// The graphics card did not draw the frame. The renderer of the card keeps what its driver said; the frame is
    /// told here so a lost card reaches the person through the same answer as every other refusal.
    Card {
        /// What went wrong on the card.
        trouble: CardTrouble,
    },
}

/// What went wrong on the graphics card while a frame was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardTrouble {
    /// The driver took the device away, or it was destroyed: nothing more is drawn on it.
    DeviceLost,
    /// The device raised an error while the frame was drawn: out of memory, a call refused, the driver failed.
    Faulted,
}

/// The two sides of a size as arguments.
fn sized(phrase: Phrase, size: PixelSize) -> Phrase {
    phrase.with("width", Arg::count(u64::from(size.width))).with("height", Arg::count(u64::from(size.height)))
}

impl Said for PictureRefused {
    fn phrase(&self) -> Phrase {
        match self {
            PictureRefused::Empty { size } => sized(Phrase::new(key!("picture-empty")), *size),
            PictureRefused::TooLarge { size, most } => {
                sized(Phrase::new(key!("picture-too-large")), *size).with("most", Arg::count(*most))
            }
            PictureRefused::Mismatch { size, given } => sized(Phrase::new(key!("picture-pixels-mismatch")), *size)
                .with("given", Arg::count(u64::try_from(*given).unwrap_or(u64::MAX))),
            PictureRefused::Unreadable { bytes } => Phrase::new(key!("picture-unreadable"))
                .with("bytes", Arg::count(u64::try_from(*bytes).unwrap_or(u64::MAX))),
            PictureRefused::NotWritten { size } => sized(Phrase::new(key!("picture-not-written")), *size),
            PictureRefused::NothingShown => Phrase::new(key!("picture-nothing-shown")),
            PictureRefused::Unfinished => Phrase::new(key!("picture-unfinished")),
            PictureRefused::NotDrawn { size } => sized(Phrase::new(key!("picture-not-drawn")), *size),
            PictureRefused::Card { trouble: CardTrouble::DeviceLost } => Phrase::new(key!("picture-card-lost")),
            PictureRefused::Card { trouble: CardTrouble::Faulted } => Phrase::new(key!("picture-card-faulted")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PictureRefused::Empty { .. } | PictureRefused::TooLarge { .. } | PictureRefused::NothingShown => {
                Tone::Refusal
            }
            PictureRefused::Mismatch { .. }
            | PictureRefused::Unreadable { .. }
            | PictureRefused::NotWritten { .. }
            | PictureRefused::Unfinished
            | PictureRefused::NotDrawn { .. }
            | PictureRefused::Card { .. } => Tone::Error,
        }
    }
}
