//! The walk, the chosen file, the fallback face, the cache and the refusals, over font folders made by the test from
//! the bundled label face: copies in two folders are one row, a namesake of another size is told apart by its file,
//! notes and broken files are passed over.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_fonts::{
    CacheLimit, Coverage, FontCache, FontFace, FontRefusal, FontShelf, FontSource, LABEL_FONT, LARGEST_FONT_FILE,
};
use qymcad_phrase::{MessageKey, Said, Tone};

#[path = "shelf/machine_fonts.rs"]
mod machine_fonts;

/// A folder of the test under the target folder, removed when the test ends.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    /// A fresh folder named after the test.
    fn new(test: &str) -> Scratch {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("qymcad-fonts-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("the scratch folder");
        Scratch { root }
    }

    /// Write `bytes` at `name` under the root, folders included.
    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
        fs::write(&path, bytes).expect("the file");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// The label face with `extra` bytes after it: the same names, another file size.
fn longer(extra: usize) -> Vec<u8> {
    let mut bytes = LABEL_FONT.to_vec();
    bytes.extend(std::iter::repeat_n(0_u8, extra));
    bytes
}

/// The rows of a shelf as `family style [note]`.
fn rows(shelf: &FontShelf) -> Vec<String> {
    shelf
        .faces()
        .iter()
        .map(|face| format!("{} {} [{}]", face.family, face.style, face.note.clone().unwrap_or_default()))
        .collect()
}

#[test]
fn copies_are_one_row_namesakes_carry_their_file_and_other_files_are_passed_over() {
    let scratch = Scratch::new("walk");
    scratch.put("a/LiberationSans-Bold.ttf", LABEL_FONT);
    scratch.put("b/copy.TTF", LABEL_FONT);
    scratch.put("c/deeper/edition.otf", &longer(16));
    scratch.put("c/README.txt", b"not a font");
    scratch.put("c/broken.ttf", b"not a font either");
    let a = scratch.root.join("a");
    let shelf = FontShelf::scan(&[a.clone(), scratch.root.join("b"), scratch.root.join("c"), a]);
    assert_eq!(rows(&shelf), ["Liberation Sans Bold [LiberationSans-Bold.ttf]", "Liberation Sans Bold [edition.otf]"]);
    let empty = FontShelf::scan(&[scratch.root.join("none")]);
    assert!(empty.faces().is_empty(), "a missing folder holds no face");
}

#[test]
fn a_chosen_file_gives_its_faces_or_says_why_not() {
    let scratch = Scratch::new("chosen");
    let font = scratch.put("label.ttf", LABEL_FONT);
    let note = scratch.put("note.ttf", b"not a font");
    let gone = scratch.root.join("gone.ttf");
    let faces = FontShelf::read_file(&font).expect("a font");
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].source, FontSource::File { path: font });
    assert_eq!(FontShelf::read_file(&note), Err(FontRefusal::NotAFont { path: note }));
    assert_eq!(FontShelf::read_file(&gone), Err(FontRefusal::Unreadable { path: gone }));
}

#[test]
fn the_fallback_is_a_plain_face_of_the_known_families_else_any_else_the_bundled_one() {
    let face = |family: &str, style: &str| FontFace {
        family: family.to_owned(),
        style: style.to_owned(),
        source: FontSource::File { path: PathBuf::from(format!("/f/{family}-{style}.ttf")) },
        index: 0,
        note: None,
    };
    let shelf =
        FontShelf::from_faces(vec![face("Zed", "Regular"), face("Open Sans", "Bold"), face("Open Sans", "Regular")]);
    assert_eq!(shelf.fallback(), face("Open Sans", "Regular"));
    let shelf = FontShelf::from_faces(vec![face("Zed", "Bold"), face("Yew", "Book")]);
    assert_eq!(shelf.fallback(), face("Yew", "Book"));
    let shelf = FontShelf::from_faces(vec![face("Zed", "Bold")]);
    assert_eq!(shelf.fallback(), face("Zed", "Bold"));
    let bundled = FontShelf::default().fallback();
    assert_eq!(bundled.source, FontSource::Bundled);
    assert_eq!(bundled.family, "Liberation Sans");
}

#[test]
fn the_cache_reads_a_file_once_and_drops_the_least_recently_used_past_its_bound() {
    let scratch = Scratch::new("cache");
    let first = scratch.put("first.ttf", LABEL_FONT);
    let second = scratch.put("second.ttf", &longer(8));
    let face = |path: &Path| FontFace {
        family: "Liberation Sans".into(),
        style: "Bold".into(),
        source: FontSource::File { path: path.to_owned() },
        index: 0,
        note: None,
    };
    let one = u64::try_from(LABEL_FONT.len()).expect("a size");
    let mut cache = FontCache::new(CacheLimit { bytes: one + 4 });
    cache.bytes(&face(&first)).expect("the first");
    assert!(cache.holds(&first));
    assert_eq!(cache.held_bytes(), one);
    cache.bytes(&face(&second)).expect("the second");
    assert!(cache.holds(&second) && !cache.holds(&first), "the older file is dropped past the bound");
    assert_eq!(cache.held_bytes(), one + 8);
    assert_eq!(cache.coverage(&face(&second), "Ab 12"), Ok(Coverage::Writes));
    assert_eq!(cache.coverage(&face(&second), "\u{4E2D}"), Ok(Coverage::LacksLetters));
    let gone = scratch.root.join("gone.ttf");
    assert_eq!(cache.bytes(&face(&gone)), Err(FontRefusal::Unreadable { path: gone }));
}

/// A refusal, its key, its tone.
struct Told {
    refusal: FontRefusal,
    key: &'static str,
    tone: Tone,
}

#[test]
fn every_refusal_has_its_key_and_tone() {
    let path = PathBuf::from("/f/x.ttf");
    let rows = [
        Told { refusal: FontRefusal::Unreadable { path: path.clone() }, key: "font-unreadable", tone: Tone::Error },
        Told {
            refusal: FontRefusal::TooBig { path: path.clone(), megabytes: LARGEST_FONT_FILE },
            key: "font-too-big",
            tone: Tone::Refusal,
        },
        Told { refusal: FontRefusal::NotAFont { path }, key: "font-not-a-font", tone: Tone::Refusal },
    ];
    for row in &rows {
        let phrase = row.refusal.phrase();
        assert_eq!(phrase.key, MessageKey::Builtin(qymcad_phrase::Key::new(row.key)));
        assert!(phrase.args.iter().any(|arg| arg.name == "path"), "{:?} names its file", row.refusal);
        assert_eq!(row.refusal.tone(), row.tone);
    }
}
