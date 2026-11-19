//! What every check of the Part stands on: the Part registered alone, against the help on disk. The words are not
//! checked: the catalogue stage adds the keys the Part introduces.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_part::PartBench;
use qymcad_phrase::MessageKey;
use qymcad_tool::{AddOnSwitches, ArticleRef, ArticleShelf, Registry, Shelves, WordShelf, Workbench};

/// The program's help in English, as the files of the tree hold it.
struct HelpOnDisk {
    root: PathBuf,
}

impl ArticleShelf for HelpOnDisk {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(id) => self.root.join(format!("{}.md", id.as_str())).is_file(),
            ArticleRef::Plugin(_) => false,
        }
    }
}

/// A catalogue that holds every key.
struct EveryWord;

impl WordShelf for EveryWord {
    fn has(&self, _key: &MessageKey) -> bool {
        true
    }
}

/// The Part, registered alone.
pub(crate) fn registry() -> Registry {
    let bench: Arc<dyn Workbench> = Arc::new(PartBench::new().expect("the Part's own data is sound"));
    let help = HelpOnDisk { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/help/en") };
    let shelves = Shelves { articles: &help, words: &EveryWord };
    match Registry::build(&[bench], &AddOnSwitches::default(), &shelves) {
        Ok(registry) => registry,
        Err(errors) => panic!("the Part does not register: {errors:#?}"),
    }
}
