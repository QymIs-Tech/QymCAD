//! The pure rules of the harness over their whole range: no program is started.

use std::path::Path;

use qymcad::harness::SeenNode;
use qymcad_harness::{CheckHome, Tier, Wanted, blank, words_of};
use qymcad_raster::{Picture, PixelSize, Rgba8};

/// A label against words: whether it shows them.
struct LabelCase {
    label: &'static str,
    words: &'static str,
    shows: bool,
}

#[test]
fn a_label_shows_its_words_alone_or_after_an_icon_and_nothing_else() {
    let icon = egui_phosphor::regular::MAGNIFYING_GLASS;
    let with_icon = format!("{icon} Extrude");
    let cases = [
        LabelCase { label: "Extrude", words: "Extrude", shows: true },
        LabelCase { label: "Extrude", words: "Extrude face", shows: false },
        LabelCase { label: "Extrude face", words: "Extrude", shows: false },
        LabelCase { label: "", words: "", shows: false },
        LabelCase { label: "Extrude", words: "", shows: false },
        LabelCase { label: "  Extrude", words: "Extrude", shows: true },
        LabelCase { label: "x Extrude", words: "Extrude", shows: false },
        LabelCase { label: "Extrude \u{23F5}", words: "Extrude", shows: true },
        LabelCase { label: "Extruded", words: "Extrude", shows: false },
    ];
    for case in &cases {
        assert_eq!(
            Wanted { words: case.words }.on(case.label),
            case.shows,
            "{:?} against {:?}",
            case.label,
            case.words
        );
    }
    assert!(Wanted { words: "Extrude" }.on(&with_icon), "an icon before the words is read past");
    assert!(!Wanted { words: "Extrud" }.on(&with_icon), "a part of the words is not the words");
}

/// A widget of the accessibility tree and the words it shows.
struct NodeCase {
    role: &'static str,
    label: Option<&'static str>,
    value: Option<&'static str>,
    words: Option<&'static str>,
}

#[test]
fn a_caption_shows_its_value_and_every_other_widget_its_label() {
    // The toolkit writes the words of a label into its value, those of a link into its label;
    // a button, a row and a field carry theirs in the label.
    let cases = [
        NodeCase { role: "Label", label: None, value: Some("Length"), words: Some("Length") },
        NodeCase { role: "Label", label: Some("Length"), value: None, words: Some("Length") },
        NodeCase { role: "Button", label: Some("Extrude"), value: None, words: Some("Extrude") },
        NodeCase { role: "Button", label: None, value: Some("Extrude"), words: None },
        NodeCase { role: "TextInput", label: None, value: Some("40"), words: None },
        NodeCase { role: "TextRun", label: None, value: Some("Length"), words: None },
    ];
    for case in &cases {
        let node = SeenNode {
            role: case.role.to_owned(),
            label: case.label.map(str::to_owned),
            value: case.value.map(str::to_owned),
            bounds: None,
            ticked: None,
        };
        assert_eq!(
            words_of(&node),
            case.words,
            "a {} with label {:?} and value {:?}",
            case.role,
            case.label,
            case.value
        );
    }
}

#[test]
fn a_tier_covers_every_tier_at_or_below_it_and_none_above() {
    let all = [Tier::Fast, Tier::Full, Tier::Release, Tier::Time];
    for (run_place, run) in all.iter().enumerate() {
        for (check_place, check) in all.iter().enumerate() {
            assert_eq!(run.covers(*check), check_place <= run_place, "{run:?} running a {check:?} check");
        }
    }
}

#[test]
fn a_picture_is_blank_only_when_every_pixel_is_one_colour() {
    let size = PixelSize { width: 4, height: 3 };
    let grey = Rgba8::opaque(qymcad_math::Rgb { r: 128, g: 128, b: 128 });
    let red = Rgba8::opaque(qymcad_math::Rgb { r: 255, g: 0, b: 0 });
    let flat = Picture::filled(size, grey).expect("a picture");
    assert!(blank(&flat), "one colour all over is blank");
    for spot in 0..12 {
        let mut pixels = vec![grey; 12];
        pixels[spot] = red;
        let marked = Picture::new(size, pixels).expect("a picture");
        assert!(!blank(&marked), "one pixel of another colour at {spot} is no blank picture");
    }
}

#[test]
fn every_home_of_a_check_is_fresh_apart_and_gone_when_let_go() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let homes: Vec<CheckHome> = (0..5).map(|_| CheckHome::under(root, "rules-home").expect("a home")).collect();
    let paths: Vec<_> = homes.iter().map(|home| home.path().to_path_buf()).collect();
    for (place, path) in paths.iter().enumerate() {
        assert!(path.is_dir(), "home {place} is made");
        assert!(std::fs::read_dir(path).expect("a folder").next().is_none(), "home {place} is empty");
        assert!(path.starts_with(root.join("qymcad-checks")), "home {place} stands under the folder of checks");
        assert_eq!(paths.iter().filter(|other| *other == path).count(), 1, "home {place} is shared with no other");
    }
    drop(homes);
    for path in &paths {
        assert!(!path.exists(), "{} is removed when let go", path.display());
    }
}
