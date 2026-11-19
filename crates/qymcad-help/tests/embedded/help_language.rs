//! A language chosen for the help changes the whole of it, the titles with the text, and the address on the site
//! names the same article in the same language. Checked on the shipped help, where the small help of `tests/index.rs`
//! cannot tell a title taken past the language.

use qymcad_help::{ArticleId, HelpIndex};
use qymcad_phrase::LanguageCode;

use crate::sections;

/// The article both checks look at: written in every language of the help.
const EXTRUDE: &str = "part/01-extrude";

/// The article the address is asked for.
const HOLE: &str = "part/08-hole";

/// The help chosen in Russian shows the Russian title, in English the English one, and the English text is English.
///
/// Its neighbour `::the_help_language_follows_the_interface_until_it_is_chosen` is the program's choice of the wishes
/// it passes; the rule over the wishes is held by `tests/index.rs`:
/// `a_language_is_a_folder_with_an_overview_and_the_wishes_pick_one_or_english`.
#[test]
fn a_language_chosen_for_the_help_changes_the_title_and_the_text() {
    let help = HelpIndex::embedded();
    let sections = sections();
    let id = ArticleId::new(EXTRUDE).expect("an id");
    let russian = help.language(&[LanguageCode::parse("ru").expect("a tag")]);
    let english = help.language(&[LanguageCode::english()]);
    assert_eq!(russian.as_str(), "ru");
    let in_russian = help.article(&russian, &id, &sections).expect("the Russian article");
    let in_english = help.article(&english, &id, &sections).expect("the English article");
    assert_ne!(in_russian.entry.title, in_english.entry.title, "the title is taken past the language");
    assert!(in_english.markdown.to_lowercase().contains("extrude"), "the English text is not English");
}

/// The address on the site of an article is https and ends in the language shown and the article's id.
#[test]
fn the_site_address_is_https_and_names_the_language_and_the_article() {
    let help = HelpIndex::embedded();
    let id = ArticleId::new(HOLE).expect("an id");
    for language in help.languages() {
        let url = help.site_url(&language, &id);
        let tail = format!("/{}/{HOLE}", language.as_str());
        assert!(url.as_str().starts_with("https://"), "{}", url.as_str());
        assert!(url.as_str().ends_with(&tail), "{}: {} does not end with {tail}", language.as_str(), url.as_str());
    }
}
