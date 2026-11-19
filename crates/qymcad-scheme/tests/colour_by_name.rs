//! A colour of a scheme is set by the name its file writes, and a name the program does not know is refused rather
//! than written past the target.
//!
//! The released probe set one name (`sketch_line`) on the dark scheme itself; a built-in scheme is fixed now, so the
//! names are set on an own copy, and every one of the 140 names is walked, not one.

use qymcad_math::Rgb;
use qymcad_scheme::{Palette, Role, SchemeProblem, dark};

/// A colour no built-in scheme holds for a role: two channels turned over, one shifted.
fn other(colour: Rgb) -> Rgb {
    Rgb { r: 255 - colour.r, g: colour.g ^ 0x5a, b: 255 - colour.b }
}

/// Every role name, taken back to its role and set on an own copy of the dark scheme, changes that colour and no other.
#[test]
fn every_colour_is_set_by_its_name_on_a_scheme_of_ones_own() {
    let base = dark().copy(&[], "Mine").expect("a copy of the dark scheme");
    let mut failures = Vec::new();
    for role in Role::ALL {
        let Some(named) = Role::from_name(role.name()) else {
            failures.push(format!("{}: the name does not lead back to a role", role.name()));
            continue;
        };
        let want = other(base.colour(named));
        let mut mine = base.clone();
        if let Err(problem) = mine.set_colour(named, want) {
            failures.push(format!("{}: refused with {problem:?}", role.name()));
            continue;
        }
        if mine.colour(*role) != want {
            failures.push(format!("{}: set {want:?}, reads {:?}", role.name(), mine.colour(*role)));
        }
        let moved: Vec<&Role> =
            Role::ALL.iter().filter(|other| *other != role && mine.colour(**other) != base.colour(**other)).collect();
        if !moved.is_empty() {
            failures.push(format!("{}: changed other colours too: {moved:?}", role.name()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every name written in a file with a colour of its own reads back as that colour of that role.
#[test]
fn every_colour_named_in_a_file_is_taken_by_its_name() {
    let base = dark();
    let colours: Vec<String> = Role::ALL
        .iter()
        .map(|role| {
            let want = other(base.colour(*role));
            format!(r#""{}": (r: {}, g: {}, b: {})"#, role.name(), want.r, want.g, want.b)
        })
        .collect();
    let text = format!(r#"(id: "named", colours: {{ {} }})"#, colours.join(", "));
    let back = Palette::parse(text.as_bytes()).expect("a file naming every colour reads");
    let wrong: Vec<&Role> = Role::ALL.iter().filter(|role| back.colour(**role) != other(base.colour(**role))).collect();
    assert!(wrong.is_empty(), "colours not taken by their name: {wrong:?}");
}

/// A name and why it is not a role name.
struct Typo {
    name: &'static str,
    why: &'static str,
}

/// A misspelt name is no role, and a file holding it is refused with that very name.
#[test]
fn a_typo_in_a_colour_name_is_refused() {
    let typos = [
        Typo { name: "sketch_lien", why: "letters swapped" },
        Typo { name: "SKETCH_LINE", why: "the case of the file name is part of it" },
        Typo { name: "sketch-line", why: "the catalogue spelling, not the file spelling" },
        Typo { name: "sketch_line ", why: "a trailing space" },
        Typo { name: "", why: "an empty name" },
    ];
    let mut failures = Vec::new();
    for typo in &typos {
        if let Some(role) = Role::from_name(typo.name) {
            failures.push(format!("{:?} ({}) was taken for {role:?}", typo.name, typo.why));
        }
        let text = format!(r#"(id: "x", colours: {{ "{}": (r: 9, g: 9, b: 9) }})"#, typo.name);
        let want = SchemeProblem::UnknownColour { name: typo.name.to_owned() };
        match Palette::parse(text.as_bytes()) {
            Err(problem) if problem == want => {}
            other => failures.push(format!("{:?} ({}): the file gave {other:?}, want {want:?}", typo.name, typo.why)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
