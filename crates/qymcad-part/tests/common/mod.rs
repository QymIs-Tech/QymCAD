//! What every check of the Part stands on: the Part registered alone, against the help and the words the program
//! ships.

use std::sync::Arc;

use qymcad_part::PartBench;
use qymcad_tool::{BuiltinHelp, Registry, Shelves, WordsOf, Workbench};

/// The Part, registered alone.
pub(crate) fn registry() -> Registry {
    let bench: Arc<dyn Workbench> = Arc::new(PartBench::new().expect("the Part's own data is sound"));
    let help = qymcad_help::HelpIndex::embedded();
    let catalogue = qymcad_words::Catalogue::embedded();
    let articles = BuiltinHelp { help: &help };
    let holds = |key: &qymcad_phrase::Key| catalogue.holds_english(key);
    let words = WordsOf { holds: &holds };
    let shelves = Shelves { articles: &articles, words: &words };
    match Registry::build(&[bench], &qymcad_settings::AddOnStates::default(), &shelves) {
        Ok(registry) => registry,
        Err(errors) => panic!("the Part does not register: {errors:#?}"),
    }
}
