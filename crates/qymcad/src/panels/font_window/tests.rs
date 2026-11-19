//! The checks of the window of the fonts.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_fonts::{FontFace, FontSource};
use qymcad_phrase::{LanguageChoice, LanguageCode};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

use super::found;

/// A face by its family and style.
struct Named {
    family: &'static str,
    style: &'static str,
}

/// What is typed and the families it leaves on the list.
struct Searched {
    typed: &'static str,
    want: &'static [&'static str],
}

#[test]
fn the_search_finds_by_family_and_by_style_whatever_the_case() {
    let face = |named: Named| FontFace {
        family: named.family.to_owned(),
        style: named.style.to_owned(),
        source: FontSource::File { path: PathBuf::from(format!("/f/{}-{}.ttf", named.family, named.style)) },
        index: 0,
        note: None,
    };
    let shelf = qymcad_fonts::FontShelf::from_faces(vec![
        face(Named { family: "Liberation Sans", style: "Bold" }),
        face(Named { family: "DejaVu Serif", style: "Italic" }),
        face(Named { family: "Noto Sans", style: "Regular" }),
    ]);
    let choice = LanguageChoice::Chosen(LanguageCode::parse("en").expect("a tag"));
    let words = Words::new(Arc::new(Catalogue::embedded()), &choice, &SystemLocale::stand_in("en"), KeyStyle::Plain);
    let rows = [
        Searched { typed: "", want: &["DejaVu Serif", "Liberation Sans", "Noto Sans"] },
        Searched { typed: "  sans ", want: &["Liberation Sans", "Noto Sans"] },
        Searched { typed: "ITALIC", want: &["DejaVu Serif"] },
        Searched { typed: "no such family", want: &[] },
    ];
    let mut failed = Vec::new();
    for row in &rows {
        let found: Vec<&str> =
            found(shelf.faces(), row.typed, &words).iter().map(|face| face.family.as_str()).collect();
        if found != row.want {
            failed.push(format!("{:?}: {found:?}, want {:?}", row.typed, row.want));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
