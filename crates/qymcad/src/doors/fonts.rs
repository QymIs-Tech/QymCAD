//! THE FONTS A TOOL WRITES WITH: the [`FontDoor`] the program implements over the font shelf of the machine and the
//! bounded cache of font bytes. The shelf is scanned on a worker of the pool from the start, as released: the start
//! does not wait for it, and the frame that first opens the list of fonts takes the shelf scanned instead of scanning
//! it itself (536 ms for 232 faces on the machine the scan was measured on). A program closed before the scan ends
//! abandons it and does not wait.

use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use qymcad_fonts::{CacheLimit, FontCache, FontFace, FontPlaces, FontRefusal, FontShelf, font_folders};
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_threads::{Taken, ThreadBudget, Ticket};
use qymcad_tool::FontDoor;

/// The fonts of the machine as the tools read them.
pub(crate) struct Fonts {
    /// The folders the shelf is scanned from.
    folders: Vec<PathBuf>,
    /// The scan running since the start; taken by the first question.
    scanning: RefCell<Option<Ticket<FontShelf>>>,
    /// The shelf, once the first question took it.
    shelf: OnceCell<FontShelf>,
    /// The toolkit of the window, once the window put its fonts in: what a note's letters are drawn by.
    window: OnceCell<egui::Context>,
    /// The bytes of the faces read, within the cache's bound.
    cache: RefCell<FontCache>,
}

impl Fonts {
    /// The fonts of this machine and of the person's own font folder in `home`, their scan started on a worker of
    /// `budget`.
    pub(crate) fn of(home: &Home, budget: &ThreadBudget) -> Fonts {
        let own = home.folder(Folder::Resource(ResourceKind::Font));
        let folders = font_folders(&FontPlaces::of_this_machine(Some(own)));
        let scan = folders.clone();
        let scanning = RefCell::new(Some(budget.run(move || FontShelf::scan(&scan))));
        Fonts {
            folders,
            scanning,
            shelf: OnceCell::new(),
            window: OnceCell::new(),
            cache: RefCell::new(FontCache::new(CacheLimit::DEFAULT)),
        }
    }
}

/// The longest the first question waits for the scan begun at the start before it scans the folders itself: far past
/// the 536 ms of 232 faces, short of a frame that never comes back.
const SCAN_WAIT: Duration = Duration::from_secs(30);

impl Drop for Fonts {
    fn drop(&mut self) {
        if let Some(scan) = self.scanning.get_mut().take() {
            scan.abandon();
        }
    }
}

impl Fonts {
    /// The window's toolkit, once its fonts are in: the letters of a note are asked of it ([`FontDoor::window_draws`]).
    pub(crate) fn drawn_by(&self, ctx: &egui::Context) {
        let _first = self.window.set(ctx.clone());
    }

    /// Whether `face` can write every letter of `text`: a face that reads and holds a glyph for each.
    pub(crate) fn writes(&self, face: &FontFace, text: &str) -> bool {
        let covered = match self.cache.try_borrow_mut() {
            Ok(mut cache) => cache.coverage(face, text),
            Err(_) => FontCache::new(CacheLimit::DEFAULT).coverage(face, text),
        };
        covered.is_ok_and(|coverage| coverage == qymcad_fonts::Coverage::Writes)
    }
}

impl FontDoor for Fonts {
    fn window_draws(&self, letter: char) -> bool {
        let Some(ctx) = self.window.get() else { return true };
        let font = egui::TextStyle::Body.resolve(&ctx.global_style());
        letter.is_whitespace() || ctx.fonts_mut(|fonts| fonts.has_glyph(&font, letter))
    }

    fn shelf(&self) -> &FontShelf {
        self.shelf.get_or_init(|| {
            let taken = self.scanning.borrow_mut().take().map(|mut scan| scan.wait(SCAN_WAIT));
            match taken {
                Some(Taken::Done(scanned)) => scanned,
                Some(Taken::Pending | Taken::Panicked | Taken::Dropped | Taken::Gone) | None => {
                    FontShelf::scan(&self.folders)
                }
            }
        })
    }

    fn faces_of_file(&self, path: &Path) -> Result<Vec<FontFace>, FontRefusal> {
        FontShelf::read_file(path)
    }

    fn bytes(&self, face: &FontFace) -> Result<Arc<[u8]>, FontRefusal> {
        match self.cache.try_borrow_mut() {
            Ok(mut cache) => cache.bytes(face),
            // A question asked while another is answered (a tool reading a face inside a read of another) reads the
            // file through a cache of its own instead of waiting on itself.
            Err(_) => FontCache::new(CacheLimit::DEFAULT).bytes(face),
        }
    }
}

#[cfg(test)]
mod tests;
