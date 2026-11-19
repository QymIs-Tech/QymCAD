//! A line of text baked into coverage: the picture of a caption of the view cube.

use qymcad_fonts::{LABEL_FONT, bake_line};

/// EVERY HEIGHT AND EVERY CAPTION BAKES INTO A PICTURE AS WIDE AS ITS GLYPHS: over the heights the cube bakes at
/// (24 to 96 px) and the six captions, the picture holds one coverage per pixel, some of it whole, its height grows
/// with the height asked, and a longer word of the same face is wider.
#[test]
fn every_caption_bakes_at_every_height_the_cube_asks() {
    let mut failures = Vec::new();
    for px in [24.0_f32, 43.0, 60.0, 96.0] {
        let mut last_height = 0;
        for words in ["Top", "Bottom", "Front", "Back", "Left", "Right", "Верх"] {
            let Some(baked) = bake_line(LABEL_FONT, px, words) else {
                failures.push(format!("{words} at {px}: not baked"));
                continue;
            };
            if baked.coverage().len() != baked.width() * baked.height() {
                failures.push(format!("{words} at {px}: coverage is not one per pixel"));
            }
            if !baked.coverage().contains(&u8::MAX) {
                failures.push(format!("{words} at {px}: no pixel wholly covered"));
            }
            last_height = baked.height();
        }
        if f64::from(u32::try_from(last_height).unwrap_or(0)) < f64::from(px) {
            failures.push(format!("at {px}: the picture is {last_height} px high"));
        }
        let short = bake_line(LABEL_FONT, px, "Top").map_or(0, |b| b.width());
        let long = bake_line(LABEL_FONT, px, "Bottom").map_or(0, |b| b.width());
        if long <= short {
            failures.push(format!("at {px}: Bottom {long} px is not wider than Top {short} px"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A HEIGHT THAT IS NO SIZE AND BYTES THAT ARE NO FACE BAKE NOTHING.
#[test]
fn a_height_of_no_size_or_bytes_of_no_face_bake_nothing() {
    for px in [0.0_f32, -3.0, f32::NAN, f32::INFINITY] {
        assert!(bake_line(LABEL_FONT, px, "Top").is_none(), "{px}");
    }
    assert!(bake_line(b"not a face", 24.0, "Top").is_none());
}
