//! The one search rule, by a table: the interface language, the query, the name -> where it was found. English typed
//! into another interface finds; another language typed into the English interface does not; a typed name has no
//! English form.

use std::sync::Arc;

use qymcad_phrase::{DisplayName, LanguageChoice, LanguageCode, Phrase, key};
use qymcad_words::{Catalogue, Forms, Found, FtlFile, KeyStyle, LanguageSource, Match, Query, SystemLocale, Words};

#[path = "search/search_rows.rs"]
mod search_rows;

/// A language folder of one file, written in the test.
#[derive(Clone, Copy)]
struct Ftl {
    tag: &'static str,
    text: &'static str,
}

/// The folder as a source.
fn folder(ftl: Ftl) -> LanguageSource {
    LanguageSource {
        folder: ftl.tag.to_owned(),
        files: vec![FtlFile { name: "main.ftl".to_owned(), bytes: ftl.text.as_bytes().to_vec() }],
    }
}

/// Words in `tag` over a catalogue where `mirror` is "Mirror" and "Зеркало".
fn words(tag: &str) -> Words {
    let catalogue = Catalogue::from_sources(vec![
        folder(Ftl { tag: "en", text: "language-name = English\nmirror = Mirror\n" }),
        folder(Ftl { tag: "ru", text: "language-name = Русский\nmirror = Зеркало\n" }),
    ]);
    let choice = LanguageChoice::Chosen(LanguageCode::parse(tag).expect("a tag"));
    Words::new(Arc::new(catalogue), &choice, &SystemLocale::stand_in("en"), KeyStyle::Plain)
}

/// What is searched.
enum Name {
    /// The catalogue phrase `mirror`.
    Mirror,
    /// A name the person typed.
    Typed(&'static str),
}

/// One row: the interface, the typed query, the name, the match.
struct Row {
    language: &'static str,
    typed: &'static str,
    name: Name,
    want: Option<Match>,
}

/// A match in the shown form at `start`.
const fn shown(start: usize) -> Match {
    Match { start, found: Found::InShownLanguage }
}

/// A match in the English form at `start`.
const fn english(start: usize) -> Match {
    Match { start, found: Found::InEnglish }
}

#[test]
fn every_query_of_the_table_is_found_where_the_rule_says() {
    let rows = [
        Row { language: "ru", typed: "Зерк", name: Name::Mirror, want: Some(shown(0)) },
        Row { language: "ru", typed: "  MIRR ", name: Name::Mirror, want: Some(english(0)) },
        Row { language: "ru", typed: "ror", name: Name::Mirror, want: Some(english(3)) },
        Row { language: "en", typed: "ror", name: Name::Mirror, want: Some(shown(3)) },
        Row { language: "en", typed: "зерк", name: Name::Mirror, want: None },
        Row { language: "ru", typed: "gear", name: Name::Mirror, want: None },
        Row { language: "ru", typed: "mirror", name: Name::Typed("Mirror bracket"), want: Some(shown(0)) },
        Row { language: "ru", typed: "mirror", name: Name::Typed("Зеркало"), want: None },
    ];
    for row in &rows {
        let words = words(row.language);
        let query = Query::new(row.typed).expect("a query");
        let found = match row.name {
            Name::Mirror => words.matches(&query, &Phrase::new(key!("mirror"))),
            Name::Typed(text) => words.matches_name(&query, &DisplayName::Given(text.into())),
        };
        assert_eq!(found, row.want, "{:?} in the {} interface", row.typed, row.language);
    }
}

#[test]
fn a_query_is_trimmed_and_lowered_and_an_empty_one_is_none() {
    assert_eq!(Query::new("  MiR ").map(|q| q.as_str().to_owned()).as_deref(), Some("mir"));
    assert_eq!(Query::new("   "), None);
    assert_eq!(Query::new(""), None);
}

#[test]
fn a_name_given_as_forms_follows_the_same_rule() {
    let words = words("ru");
    let query = Query::new("hole").expect("a query");
    let forms = Forms { shown: "Отверстие", english: Some("Hole") };
    assert_eq!(words.matches_text(&query, &forms), Some(english(0)));
    let alone = Forms { shown: "Отверстие", english: None };
    assert_eq!(words.matches_text(&query, &alone), None);
}
