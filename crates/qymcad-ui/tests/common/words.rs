//! The English words of a check of the interface, read from the few catalogue lines the check carries: the one way the
//! checks of the boxes, the fields, the frame and the settings build their `Words`.

use std::sync::Arc;

use qymcad_phrase::{LanguageChoice, LanguageCode};
use qymcad_words::{Catalogue, FtlFile, KeyStyle, LanguageSource, SystemLocale, Words};

/// The words of `ftl`, the lines of one English catalogue file, with English chosen and plain key names.
pub(crate) fn english_words(ftl: &str) -> Words {
    let catalogue = Catalogue::from_sources(vec![LanguageSource {
        folder: "en".to_owned(),
        files: vec![FtlFile { name: "main.ftl".to_owned(), bytes: ftl.as_bytes().to_vec() }],
    }]);
    Words::new(
        Arc::new(catalogue),
        &LanguageChoice::Chosen(LanguageCode::english()),
        &SystemLocale::stand_in("en"),
        KeyStyle::Plain,
    )
}
