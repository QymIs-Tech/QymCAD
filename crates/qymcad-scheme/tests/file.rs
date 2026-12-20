//! A scheme as a file: what is written reads back whole, what is left out comes from the dark scheme, what is wrong
//! is refused with its own words, and the fingerprint follows every field.

use std::collections::BTreeMap;

use qymcad_home::{Resource, ResourceBytes, ResourceId, RonWrong};
use qymcad_math::Rgb;
use qymcad_phrase::{MessageKey, Said, Tone};
use qymcad_scheme::{
    Brightness, BuiltinScheme, InterfacePaint, Lift, Palette, Role, SchemeName, SchemeProblem, Shading, ShadingPart,
    builtin, dark, light,
};

fn own_copy() -> Palette {
    light().copy(&[], "Mine").expect("a copy of the light scheme")
}

fn read_text(text: &str) -> Result<Palette, SchemeProblem> {
    Palette::parse(text.as_bytes())
}

#[test]
fn a_scheme_survives_the_trip_through_its_file() {
    let mut mine = own_copy();
    mine.set_colour(Role::SketchLine, Rgb { r: 7, g: 8, b: 9 }).unwrap();
    mine.set_interface(InterfacePaint::Painted).unwrap();
    let bytes = mine.to_file().expect("written");
    let back = Palette::read(bytes).expect("read back");
    assert_eq!(back, mine, "something was lost on the way");
    assert_eq!(back.fingerprint(), mine.fingerprint());
}

#[test]
fn every_built_in_scheme_survives_the_trip_as_a_scheme_of_ones_own() {
    for palette in builtin() {
        let back = Palette::read(palette.to_file().unwrap()).expect("a built-in scheme written out reads back");
        for role in Role::ALL {
            assert_eq!(back.colour(*role), palette.colour(*role), "{}: {role:?}", palette.id());
        }
        assert_eq!(back.id(), palette.id());
        assert!(!back.is_built_in(), "a file never becomes a built-in scheme");
    }
}

#[test]
fn a_partial_file_takes_the_rest_from_the_dark_scheme() {
    let back = read_text(r#"(name: "Stub", colours: { "sketch_line": (r: 1, g: 2, b: 3) })"#).expect("it reads");
    assert_eq!(back.name(), &SchemeName::Given("Stub".to_owned()));
    assert_eq!(back.id(), "Stub", "an id-less file is known by its name");
    assert_eq!(back.colour(Role::SketchLine), Rgb { r: 1, g: 2, b: 3 });
    assert_eq!(back.colour(Role::ViewportBg), dark().colour(Role::ViewportBg));
    assert_eq!(back.shading(), dark().shading());
    assert_eq!(back.brightness(), Brightness::Dark);
}

/// A brightness a file names and the built-in scheme of that brightness.
struct OfBrightness {
    written: &'static str,
    brightness: Brightness,
    base: fn() -> Palette,
}

/// A SCHEME OF ONE'S OWN TAKES WHAT ITS FILE LEAVES OUT FROM THE BUILT-IN SCHEME OF ITS BRIGHTNESS: a light file
/// written before the program had a role (the points of a sketch by state, the edges of the model) gets the light
/// colour of the role, a dark one the dark colour, and the shading of its brightness. Red before: a light file got the
/// dark colours and the dark shading.
#[test]
fn a_partial_file_takes_the_rest_from_the_built_in_scheme_of_its_brightness() {
    let table = [
        OfBrightness { written: "Dark", brightness: Brightness::Dark, base: dark },
        OfBrightness { written: "Light", brightness: Brightness::Light, base: light },
    ];
    for row in &table {
        let text =
            format!(r#"(name: "Stub", brightness: {}, colours: {{ "sketch_line": (r: 1, g: 2, b: 3) }})"#, row.written);
        let back = read_text(&text).expect("it reads");
        let base = (row.base)();
        assert_eq!(back.brightness(), row.brightness);
        let differ: Vec<&Role> = Role::ALL
            .iter()
            .filter(|role| **role != Role::SketchLine && back.colour(**role) != base.colour(**role))
            .collect();
        assert!(differ.is_empty(), "{}: roles not from its built-in scheme: {differ:?}", row.written);
        assert_eq!(back.shading(), base.shading(), "{}: the shading of its brightness", row.written);
    }
}

/// A file and the problem it must be refused with.
struct Refused {
    text: &'static str,
    want: SchemeProblem,
}

#[test]
fn every_wrong_file_is_refused_with_its_own_problem() {
    let rows = [
        Refused { text: "(colours: {})", want: SchemeProblem::NoIdNorName },
        Refused {
            text: r#"(id: "x", colours: { "sketch_lien": (r: 1, g: 2, b: 3) })"#,
            want: SchemeProblem::UnknownColour { name: "sketch_lien".to_owned() },
        },
        Refused {
            text: r#"(id: "x", shading: (floor_body: 1.5, floor_mesh: 0.5, floor_viewcube: 0.5,
                     body_lift: (lighten: 0.0, saturate: 0.0)))"#,
            want: SchemeProblem::ShadingOutOfRange { part: ShadingPart::FloorBody },
        },
        Refused {
            text: r#"(id: "x", shading: (floor_body: 0.5, floor_mesh: 0.5, floor_viewcube: 0.5,
                     body_lift: (lighten: 0.0, saturate: -1.0)))"#,
            want: SchemeProblem::ShadingOutOfRange { part: ShadingPart::Saturate },
        },
    ];
    for row in rows {
        assert_eq!(read_text(row.text), Err(row.want), "{}", row.text);
    }
    assert!(matches!(read_text("(id: "), Err(SchemeProblem::NotRon { .. })));
    assert!(matches!(read_text(r#"(id: "x", colour: {})"#), Err(SchemeProblem::NotRon { .. })), "a misspelt field");
    assert_eq!(Palette::parse(&[0xff, 0xfe]), Err(SchemeProblem::NotText));
    assert!(matches!(Palette::parse(&vec![b' '; 70_000]), Err(SchemeProblem::TooBig { .. })));
    assert!(Palette::read(ResourceBytes::Folder(BTreeMap::default())).is_err(), "a folder was taken for a scheme");
}

#[test]
fn a_built_in_scheme_is_copied_never_changed() {
    let mut d = dark();
    assert_eq!(d.set_colour(Role::SketchLine, Rgb { r: 0, g: 0, b: 0 }), Err(SchemeProblem::BuiltInIsFixed));
    assert_eq!(d.rename("Mine", &[]), Err(SchemeProblem::BuiltInIsFixed));
    assert_eq!(d.set_brightness(Brightness::Light), Err(SchemeProblem::BuiltInIsFixed));
    assert_eq!(d, dark(), "a refused change changed it");
    let taken = [ResourceId::new("Mine").unwrap()];
    let copy = d.copy(&taken, "  Mine  ").unwrap();
    assert_eq!(copy.id(), "Mine-2", "the copy took a taken id");
    // the file of a copy is named after its title, as released
    assert_eq!(d.copy(&[], "Main Light FIX").unwrap().id(), "Main Light FIX");
    assert_eq!(copy.name(), &SchemeName::Given("Mine".to_owned()));
    assert_eq!(d.copy(&[], " "), Err(SchemeProblem::NameEmpty));
    assert_eq!(BuiltinScheme::of_id("dracula"), Some(BuiltinScheme::Dracula));
}

#[test]
fn the_fingerprint_changes_with_every_field() {
    let base = own_copy();
    let print = base.fingerprint();
    for role in Role::ALL {
        let mut changed = base.clone();
        let old = changed.colour(*role);
        changed.set_colour(*role, Rgb { r: old.r ^ 1, g: old.g, b: old.b }).unwrap();
        assert_ne!(changed.fingerprint(), print, "{role:?} is not in the fingerprint");
    }
    let mut painted = base.clone();
    painted.set_interface(InterfacePaint::Painted).unwrap();
    assert_ne!(painted.fingerprint(), print, "painting the interface kept the fingerprint");
    let mut dark_canvas = base.clone();
    dark_canvas.set_brightness(Brightness::Dark).unwrap();
    assert_ne!(dark_canvas.fingerprint(), print);
    let mut renamed = base.clone();
    renamed.rename("Other", &[]).unwrap();
    assert_eq!(renamed.id(), "Other", "the id did not follow the name, so the file would not move with the title");
    assert_ne!(renamed.fingerprint(), print);
    let shading = base.shading();
    let variants = [
        Shading { floor_body: 0.5, ..shading },
        Shading { floor_mesh: 0.5, ..shading },
        Shading { floor_viewcube: 0.5, ..shading },
        Shading { body_lift: Lift { lighten: 0.1, ..shading.body_lift }, ..shading },
        Shading { body_lift: Lift { saturate: 0.1, ..shading.body_lift }, ..shading },
    ];
    for variant in variants {
        let mut shaded = base.clone();
        shaded.set_shading(variant).unwrap();
        assert_ne!(shaded.fingerprint(), print, "{variant:?} is not in the fingerprint");
    }
}

#[test]
fn every_scheme_problem_is_said_with_its_key() {
    let all = [
        SchemeProblem::NotAFile,
        SchemeProblem::TooBig { limit: 1 },
        SchemeProblem::NotText,
        SchemeProblem::NotRon { line: 1, column: 2, wrong: RonWrong::Spelling },
        SchemeProblem::NoIdNorName,
        SchemeProblem::UnknownColour { name: "x".to_owned() },
        SchemeProblem::ShadingOutOfRange { part: ShadingPart::FloorMesh },
        SchemeProblem::NameEmpty,
        SchemeProblem::BuiltInIsFixed,
        SchemeProblem::NoFreeId,
        SchemeProblem::NotWritten,
    ];
    for problem in all {
        assert_eq!(problem.phrase().key, MessageKey::Builtin(problem.key()), "{problem:?}");
        assert!(problem.key().as_str().starts_with("scheme-"), "{problem:?}");
        assert!(matches!(problem.tone(), Tone::Refusal | Tone::Error), "{problem:?}");
    }
}

/// The two shading numbers the released probe wrote (0.61, 0.25), and the other three moved off their defaults too.
const MOVED: Shading = Shading {
    floor_body: 0.61,
    floor_mesh: 0.33,
    floor_viewcube: 0.47,
    body_lift: Lift { lighten: 0.12, saturate: 0.25 },
};

#[test]
fn a_scheme_with_its_own_shading_survives_the_trip_through_its_file() {
    let mut mine = own_copy();
    mine.set_colour(Role::SketchLine, Rgb { r: 1, g: 2, b: 3 }).expect("an own scheme takes a colour");
    mine.set_shading(MOVED).expect("every number lies in 0..=1");
    let back = Palette::read(mine.to_file().expect("written")).expect("read back");
    assert_eq!(back.shading(), MOVED, "a shading fraction was lost or rounded on the way");
    assert_eq!(back.colour(Role::SketchLine), Rgb { r: 1, g: 2, b: 3 });
    assert_eq!(back.brightness(), Brightness::Light, "the light one stayed light");
    let lost: Vec<&Role> = Role::ALL.iter().filter(|role| back.colour(**role) != mine.colour(**role)).collect();
    assert!(lost.is_empty(), "colours lost on the way: {lost:?}");
    assert_eq!(back, mine);
}

/// THE BUILT-IN SCHEMES ARE KNOWN BY THEIR IDS AND A COPY OF ONE TAKES A FREE ID: "dark" and "light" are built in, "my
/// scheme" is not; a copy of the dark one named "dark", with "dark" and "dark-1" taken, takes an id neither of them,
/// starting with "dark".
#[test]
fn the_built_in_schemes_are_known_by_their_ids_and_a_copy_takes_a_free_id() {
    assert_eq!(BuiltinScheme::of_id("dark"), Some(BuiltinScheme::Dark));
    assert_eq!(BuiltinScheme::of_id("light"), Some(BuiltinScheme::Light));
    assert_eq!(BuiltinScheme::of_id("my-scheme"), None);
    let taken = [ResourceId::new("dark").unwrap(), ResourceId::new("dark-1").unwrap()];
    let copy = dark().copy(&taken, "dark").unwrap();
    assert!(
        !taken.iter().any(|t| t.as_str() == copy.id()) && copy.id().starts_with("dark"),
        "the copy took the id {:?}",
        copy.id()
    );
}
