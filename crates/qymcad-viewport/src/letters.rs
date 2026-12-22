//! THE LETTERS OF A PICTURE DRAWN OFF THE WINDOW: the captions of the marks over a view said in the person's words and
//! baked by the bundled face of the labels ([`qymcad_fonts::LABEL_FONT`]), where no toolkit letters them as it does in
//! the window ([`crate::viewport_frame`]). The one job owned here: a caption made the coverage the raster lays.

use std::sync::Arc;

use qymcad_phrase::ShownWords;
use qymcad_raster::{LetterAsk, Lettered, Lettering, Letters, PixelSize};

use crate::paint::{NUMBER_SIZE, WORDS_SIZE};

/// The letters of a picture drawn off the window's thread, in the words it is made with.
#[derive(Clone)]
pub struct BakedLetters {
    words: Arc<dyn ShownWords + Send + Sync>,
}

impl BakedLetters {
    /// Letters saying their captions in `words`.
    #[must_use]
    pub fn new(words: Arc<dyn ShownWords + Send + Sync>) -> BakedLetters {
        BakedLetters { words }
    }
}

impl Lettering for BakedLetters {
    /// The caption at the height the window letters it with; `None` for one that says nothing.
    fn letter(&self, ask: &LetterAsk<'_>) -> Option<Letters> {
        let said = self.words.say(ask.phrase);
        if said.trim().is_empty() {
            return None;
        }
        let points = match ask.lettered {
            Lettered::Caption { points } => points,
            Lettered::Words => f64::from(WORDS_SIZE),
            Lettered::Number => f64::from(NUMBER_SIZE),
        };
        let height = qymcad_math::single(points * ask.px_per_point);
        let baked = qymcad_fonts::bake_line(qymcad_fonts::LABEL_FONT, height, &said)?;
        let size = PixelSize { width: u32::try_from(baked.width()).ok()?, height: u32::try_from(baked.height()).ok()? };
        Letters::new(size, baked.coverage().to_vec()).ok()
    }
}
