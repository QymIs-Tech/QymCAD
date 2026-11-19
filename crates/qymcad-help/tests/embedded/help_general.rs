//! The general section of the shipped help covers by name the topics without which it describes the tools but not
//! the program, in every language, each a written article.

use qymcad_help::{ArticleId, HelpIndex, Presence};

use crate::sections;

/// The general articles the help promises, by id.
const GENERAL: [&str; 10] = [
    "general/01-window",
    "general/02-tree",
    "general/03-timeline",
    "general/04-datums",
    "general/05-parameters",
    "general/06-import-export",
    "general/07-settings",
    "general/08-documents",
    "general/09-viewport",
    "general/10-hotkeys",
];

/// The fewest bytes an article explaining a topic holds: the shortest of the ten, the English documents article, is
/// 2296 bytes, so 400 refuses a stub and nothing written.
const SHORTEST: usize = 400;

/// Every promised general article is written in every language itself, opens with its `# ` title and is longer than
/// a stub. Asked per language past the English fallback, so a missing translation does not pass on the English text.
///
/// The settings sections, the key areas, the keys and the Alt rule of the same file are checked by the program against
/// its own tables, in `qymcad/tests/program/help.rs`:
/// `the_general_help_names_every_settings_section_every_key_area_and_the_alt_rule_in_every_language`.
#[test]
fn every_promised_general_article_is_written_in_every_language() {
    let help = HelpIndex::embedded();
    let sections = sections();
    let mut wrong: Vec<String> = Vec::new();
    for language in help.languages() {
        for id in GENERAL {
            let place = format!("{}/{id}", language.as_str());
            let article = ArticleId::new(id).and_then(|id| help.article(&language, &id, &sections));
            let Some(article) = article else {
                wrong.push(format!("{place}: no such article"));
                continue;
            };
            if article.entry.presence != Presence::Own {
                wrong.push(format!("{place}: shown from English"));
            }
            if !article.markdown.starts_with("# ") {
                wrong.push(format!("{place}: does not open with its title"));
            }
            if article.markdown.len() <= SHORTEST {
                wrong.push(format!("{place}: {} bytes, too short to explain anything", article.markdown.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} articles:\n{}", wrong.len(), wrong.join("\n"));
}
