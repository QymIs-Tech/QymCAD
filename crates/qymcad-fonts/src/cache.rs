//! The bytes of the faces in use: each file read once, the least recently used dropped past a bound. The one job
//! owned here is holding font bytes; which face to use is [`crate::FontShelf`]'s.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

use qymcad_curve2::text::writes;

use crate::refusal::read_font_file;
use crate::shelf::LABEL_FONT;
use crate::{FontFace, FontRefusal, FontSource};

/// One mebibyte.
const MIB: u64 = 1024 * 1024;

/// How many bytes of fonts the cache holds before it drops the least recently used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheLimit {
    /// The bound, in bytes. The file just read is kept even when it alone is larger.
    pub bytes: u64,
}

impl CacheLimit {
    /// The bound of the program: 96 mebibytes, about five times the largest font file of a common desktop (19.5 MB),
    /// so a document written in a handful of faces never reads a file twice while a long session cannot grow without
    /// bound.
    pub const DEFAULT: CacheLimit = CacheLimit { bytes: 96 * MIB };
}

/// Whether a face can write a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// Every character that is not whitespace has a glyph.
    Writes,
    /// Some character has no glyph: an icon font holds thousands of glyphs and not one letter, and chosen by mistake
    /// it writes nothing at all.
    LacksLetters,
}

/// The bytes of the faces in use.
#[derive(Debug)]
pub struct FontCache {
    limit: CacheLimit,
    files: BTreeMap<FontSource, Arc<[u8]>>,
    recent: VecDeque<FontSource>,
    held: u64,
}

impl FontCache {
    /// An empty cache with `limit`.
    #[must_use]
    pub fn new(limit: CacheLimit) -> FontCache {
        FontCache { limit, files: BTreeMap::new(), recent: VecDeque::new(), held: 0 }
    }

    /// The bytes of the file a face lies in, read on first use.
    ///
    /// # Errors
    ///
    /// [`FontRefusal`] when the file cannot be read or is too big.
    pub fn bytes(&mut self, face: &FontFace) -> Result<Arc<[u8]>, FontRefusal> {
        if let Some(bytes) = self.files.get(&face.source).cloned() {
            self.touch(&face.source);
            return Ok(bytes);
        }
        let bytes: Arc<[u8]> = match &face.source {
            FontSource::File { path } => Arc::from(read_font_file(path)?),
            FontSource::Bundled => Arc::from(LABEL_FONT),
        };
        self.held = self.held.saturating_add(size(&bytes));
        self.files.insert(face.source.clone(), Arc::clone(&bytes));
        self.recent.push_back(face.source.clone());
        self.evict();
        Ok(bytes)
    }

    /// Whether `face` can write every character of `text` that is not whitespace.
    ///
    /// # Errors
    ///
    /// [`FontRefusal`] when the face's file cannot be read.
    pub fn coverage(&mut self, face: &FontFace, text: &str) -> Result<Coverage, FontRefusal> {
        let bytes = self.bytes(face)?;
        Ok(if writes(&bytes, face.index, text).is_ok() { Coverage::Writes } else { Coverage::LacksLetters })
    }

    /// True when the bytes of the file at `path` are in hand.
    #[must_use]
    pub fn holds(&self, path: &Path) -> bool {
        self.files.contains_key(&FontSource::File { path: path.to_owned() })
    }

    /// How many bytes are in hand.
    #[must_use]
    pub fn held_bytes(&self) -> u64 {
        self.held
    }

    /// Mark `source` as the most recently used.
    fn touch(&mut self, source: &FontSource) {
        if let Some(at) = self.recent.iter().position(|kept| kept == source) {
            self.recent.remove(at);
        }
        self.recent.push_back(source.clone());
    }

    /// Drop the least recently used files until the bound holds, never the one used last.
    fn evict(&mut self) {
        while self.held > self.limit.bytes && self.recent.len() > 1 {
            let Some(oldest) = self.recent.pop_front() else { return };
            if let Some(bytes) = self.files.remove(&oldest) {
                self.held = self.held.saturating_sub(size(&bytes));
            }
        }
    }
}

impl Default for FontCache {
    fn default() -> FontCache {
        FontCache::new(CacheLimit::DEFAULT)
    }
}

/// The size of some bytes, as the bound counts them.
fn size(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}
