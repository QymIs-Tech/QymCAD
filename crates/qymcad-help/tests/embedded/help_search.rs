//! The search of the shipped help looks inside the articles too, and a hit in the title ranks first. The queries are
//! taken from the articles themselves, so the check holds in every language and after any edit of the text.

use qymcad_help::{ArticleId, HelpIndex, HelpLanguage, SearchForms};

use crate::sections;

/// The article the queries are taken from.
const SOURCE: &str = "general/01-window";

/// The fewest letters of a word from the text: a long word is rare enough to name a few articles, not all.
const LONG_WORD: usize = 9;

/// The ids the search finds for `query`, by the rule of a search box: the query, lower-case, in the shown or the
/// English form.
fn found(help: &HelpIndex, language: &HelpLanguage, query: &str) -> Vec<String> {
    let query = query.to_lowercase();
    let hit = |forms: &SearchForms<'_>| {
        let holds = |text: &str| text.to_lowercase().contains(&query);
        holds(forms.shown) || forms.english.is_some_and(holds)
    };
    help.search(language, &sections(), &hit).iter().map(|entry| entry.id.as_str().to_owned()).collect()
}

/// In every language: the title of an article finds that article first; a long word of its text the title does not
/// carry finds it through the text; a word written nowhere finds nothing.
///
/// Its case "an empty query gives nothing" is the caller's rule of the search box, not the index's: the index asks the
/// caller's `hit`.
#[test]
fn the_search_finds_an_article_by_its_title_first_and_by_a_word_of_its_text() {
    let help = HelpIndex::embedded();
    let sections = sections();
    let source = ArticleId::new(SOURCE).expect("an id");
    let mut wrong: Vec<String> = Vec::new();
    for language in help.languages() {
        let place = language.as_str().to_owned();
        let Some(article) = help.article(&language, &source, &sections) else {
            wrong.push(format!("{place}: no {SOURCE}"));
            continue;
        };
        let title = article.entry.title.to_lowercase();
        let by_title = found(&help, &language, &article.entry.title);
        if by_title.first().map(String::as_str) != Some(SOURCE) {
            wrong.push(format!("{place}: the title {:?} finds {by_title:?}", article.entry.title));
        }
        let word = article
            .markdown
            .lines()
            .filter(|line| !line.starts_with('#'))
            .flat_map(str::split_whitespace)
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
            .find(|word| word.chars().count() >= LONG_WORD && !title.contains(&word.to_lowercase()));
        match word {
            Some(word) if !found(&help, &language, word).iter().any(|id| id == SOURCE) => {
                wrong.push(format!("{place}: the word {word:?} of the text does not find {SOURCE}"));
            }
            Some(_) => {}
            None => wrong.push(format!("{place}: {SOURCE} has no long word in its text")),
        }
        let nowhere = found(&help, &language, "no-such-word-anywhere");
        if !nowhere.is_empty() {
            wrong.push(format!("{place}: a word written nowhere finds {nowhere:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} searches:\n{}", wrong.len(), wrong.join("\n"));
}
