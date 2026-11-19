//! A PICTURE SURVIVES ITS PNG, AND A PICTURE IS OF ONE SIZE: what the checks compare and what a person signs is the
//! picture read back from its file, pixel for pixel; pixels not one per place of the size are no picture.
//!
//! The comparison within a tolerance and the signing of pictures are not a door of this crate.

use qymcad_math::Rgb;
use qymcad_raster::{Picture, PictureRefused, PixelSize, Rgba8};

/// A picture of 7 x 5, opaque grey 30, one pixel of it lifted in green: the released picture of the check.
fn grey_with_a_mark() -> Picture {
    let size = PixelSize { width: 7, height: 5 };
    let mut pixels = vec![Rgba8::opaque(Rgb { r: 30, g: 30, b: 30 }); 35];
    if let Some(pixel) = pixels.get_mut(12) {
        pixel.g = 200;
    }
    Picture::new(size, pixels).expect("setup: a picture of 7 x 5")
}

#[test]
fn a_picture_survives_its_png() {
    let picture = grey_with_a_mark();
    let file = picture.png().expect("a picture of 7 x 5 is written as a PNG");
    assert_eq!(Picture::from_png(&file), Ok(picture), "a picture read back from its PNG is another picture");
}

/// A row of a size and a count of pixels given for it.
struct SizeCase {
    size: PixelSize,
    given: usize,
}

const MISMATCHED: &[SizeCase] = &[
    SizeCase { size: PixelSize { width: 10, height: 10 }, given: 110 },
    SizeCase { size: PixelSize { width: 10, height: 11 }, given: 100 },
    SizeCase { size: PixelSize { width: 7, height: 5 }, given: 0 },
];

#[test]
fn pixels_not_one_per_place_are_no_picture() {
    let mut wrong = Vec::new();
    for case in MISMATCHED {
        let made = Picture::new(case.size, vec![Rgba8::CLEAR; case.given]);
        let want = PictureRefused::Mismatch { size: case.size, given: case.given };
        if made != Err(want) {
            wrong.push(format!("{:?} with {} pixels: {made:?}, expected {want:?}", case.size, case.given));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
