//! The length of a source file: past 800 lines a file holds more than one thing, and it is split by what it holds.

use crate::{Breach, Reads, Rule, SourceTree};

/// The most lines a source file holds.
const MOST_LINES: usize = 800;

/// A source file at most 800 lines.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileLength;

impl Rule for FileLength {
    fn name(&self) -> &'static str {
        "file length"
    }

    fn reads(&self) -> Reads {
        Reads::Text
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        tree.files()
            .iter()
            .filter_map(|file| {
                let lines = file.text().lines().count();
                (lines > MOST_LINES).then(|| {
                    Breach::new(
                        file.path(),
                        0,
                        format!("{lines} lines, more than {MOST_LINES}: split the file by what it holds"),
                    )
                })
            })
            .collect()
    }
}
