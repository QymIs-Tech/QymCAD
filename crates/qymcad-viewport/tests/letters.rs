//! THE CAPTIONS OF A PICTURE DRAWN OFF THE WINDOW: in the words of every language of the catalogue, a caption is baked
//! as tall as its points ask at every density of pixels, wider for longer words, and one that says nothing has no
//! letters.

use std::sync::Arc;

use qymcad_phrase::{LanguageChoice, Phrase, key};
use qymcad_raster::{LetterAsk, Lettered, Lettering, Letters, OverlayRole, free_words};
use qymcad_viewport::BakedLetters;
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// The densities a picture is drawn at: one pixel to a point, the twice of a picture brought down, and three.
const DENSITIES: [f64; 3] = [1.0, 2.0, 3.0];

/// The heights captions are lettered at, points: the letters of a zero, and the smallest and the largest of the
/// settings of the labels.
const HEIGHTS: [f64; 3] = [8.0, 13.0, 32.0];

/// The letters of the built-in catalogue in the language `locale` resolves to.
fn letters_in(locale: &str) -> BakedLetters {
    let words = Words::new(
        Arc::new(Catalogue::embedded()),
        &LanguageChoice::FollowSystem,
        &SystemLocale::stand_in(locale),
        KeyStyle::Plain,
    );
    BakedLetters::new(Arc::new(words))
}

/// How a caption is asked: its height in points and the pixels to a point.
#[derive(Clone, Copy, Debug)]
struct Sized {
    points: f64,
    px_per_point: f64,
}

/// `phrase` lettered as `sized` asks.
fn lettered(letters: &BakedLetters, phrase: &Phrase, sized: Sized) -> Option<Letters> {
    letters.letter(&LetterAsk {
        phrase,
        lettered: Lettered::Caption { points: sized.points },
        role: OverlayRole::Stock,
        px_per_point: sized.px_per_point,
    })
}

#[test]
fn a_caption_is_baked_as_tall_as_its_points_ask_wider_for_longer_words_and_none_for_no_words() {
    let mut faults = Vec::new();
    for locale in ["en", "ru", "uk", "kk"] {
        let letters = letters_in(locale);
        for points in HEIGHTS {
            for px_per_point in DENSITIES {
                let sized = Sized { points, px_per_point };
                let Some(offset) = lettered(&letters, &free_words("G54"), sized) else {
                    faults.push(format!("{locale}: G54 has no letters at {sized:?}"));
                    continue;
                };
                let tall = f64::from(offset.size().height);
                let asked = points * px_per_point;
                // the box of a line holds its ascent and descent and a small margin round them
                if tall < asked || tall > 1.5 * asked + 2.0 {
                    faults.push(format!("{locale}: {tall} px tall at {sized:?}"));
                }
                // a stroke of small letters is thinner than a pixel: read by its darkest pixel, not a whole one
                let darkest = offset.coverage().iter().copied().max().unwrap_or(0);
                if darkest < u8::MAX / 2 {
                    faults.push(format!("{locale}: G54 covers a pixel by {darkest} of 255 at most at {sized:?}"));
                }
                let longer = lettered(&letters, &free_words("G54.1 P12"), sized).map(|one| one.size().width);
                if longer.is_none_or(|width| width <= offset.size().width) {
                    faults.push(format!("{locale}: a longer offset is no wider at {sized:?}"));
                }
            }
        }
        let sized = Sized { points: 13.0, px_per_point: 2.0 };
        if lettered(&letters, &free_words(" "), sized).is_some() {
            faults.push(format!("{locale}: no words have letters"));
        }
        if lettered(&letters, &Phrase::new(key!("cam-sheet-picture-top")), sized).is_none() {
            faults.push(format!("{locale}: a phrase of the catalogue has no letters"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
