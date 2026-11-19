//! Where a query stands comes from the first form of the name that holds it, the shown one before the English one:
//! the cases of the released probe that `tests/search.rs` does not hold, a name whose English form is another word
//! than its shown form, and the language names of the embedded catalogue found one way only.

use std::sync::Arc;

use qymcad_phrase::{LanguageChoice, LanguageCode, Phrase, key};
use qymcad_words::{Catalogue, Forms, Found, KeyStyle, Match, Query, SystemLocale, Words};

/// The words of the embedded catalogue in `tag`.
fn words_in(catalogue: &Arc<Catalogue>, tag: &str) -> Words {
    let choice = LanguageChoice::Chosen(LanguageCode::parse(tag).expect("a tag"));
    Words::new(Arc::clone(catalogue), &choice, &SystemLocale::stand_in("en"), KeyStyle::Plain)
}

/// A query and where it stands in the forms "Mirror" shown, "Spiegel" in English.
struct Row {
    typed: &'static str,
    want: Option<Match>,
}

#[test]
fn the_position_comes_from_the_first_form_that_holds_the_query() {
    let catalogue = Arc::new(Catalogue::embedded());
    let words = words_in(&catalogue, "ru");
    let forms = Forms { shown: "Mirror", english: Some("Spiegel") };
    let rows = [
        Row { typed: "zzz", want: None },
        Row { typed: "ror", want: Some(Match { start: 3, found: Found::InShownLanguage }) },
        Row { typed: "gel", want: Some(Match { start: 4, found: Found::InEnglish }) },
    ];
    for row in &rows {
        let query = Query::new(row.typed).expect("a query");
        assert_eq!(words.matches_text(&query, &forms), row.want, "{:?}", row.typed);
    }
}

/// The interface, the language whose own name is typed, the form it is found in.
struct Typed {
    interface: &'static str,
    language: &'static str,
    want: Option<Found>,
}

#[test]
fn the_name_of_a_language_is_found_by_english_one_way() {
    let catalogue = Arc::new(Catalogue::embedded());
    let rows = [
        Typed { interface: "ru", language: "en", want: Some(Found::InEnglish) },
        Typed { interface: "ru", language: "ru", want: Some(Found::InShownLanguage) },
        Typed { interface: "en", language: "en", want: Some(Found::InShownLanguage) },
        Typed { interface: "en", language: "ru", want: None },
    ];
    let name = Phrase::new(key!("language-name"));
    let mut wrong: Vec<String> = Vec::new();
    for row in &rows {
        let typed = words_in(&catalogue, row.language).say(&name);
        let query = Query::new(&typed).expect("a query");
        let found = words_in(&catalogue, row.interface).matches(&query, &name).map(|hit| hit.found);
        if found != row.want {
            wrong.push(format!("interface {}, {typed:?} typed: found {found:?}, want {:?}", row.interface, row.want));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
