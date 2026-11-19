//! A file of schema 2 opens without the parts an earlier build did not write.

use qymcad_compat::upgrade;
use qymcad_doc::from_file;
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::table::EVERY_KIND;

/// An old text of the table with a part taken out, and what is taken out.
struct Without {
    what: &'static str,
    text: String,
}

/// A FILE WITHOUT A STAMP OR WITHOUT ITS PROPERTIES OPENS: the old file of every kind with no `saved_by` in its
/// properties, and with no properties at all, is brought up and read as a sound document, as the released program
/// opened a file written before the stamp and the properties were kept.
#[test]
fn an_old_file_without_its_stamp_or_its_properties_opens() {
    let meta_from = EVERY_KIND.find("    meta: (").expect("the properties of the fixture");
    let meta_to =
        EVERY_KIND[meta_from..].find("    ),\n").map(|at| meta_from + at + "    ),\n".len()).expect("their end");
    let rows = [
        Without {
            what: "the stamp",
            text: EVERY_KIND.replacen("        saved_by: \"QymCAD 0.1.0 (check)\",\n", "", 1),
        },
        Without { what: "the properties", text: format!("{}{}", &EVERY_KIND[..meta_from], &EVERY_KIND[meta_to..]) },
    ];
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let mut failed = Vec::new();
    for Without { what, text } in rows {
        if text == EVERY_KIND {
            failed.push(format!("without {what}: nothing was taken out of the fixture"));
            continue;
        }
        match upgrade(text.as_bytes(), 2) {
            Ok(upgraded) => {
                if let Err(error) = from_file(upgraded.file, &OpsSettle::new(pool.budget())) {
                    failed.push(format!("without {what}: not sound: {error:?}"));
                }
            }
            Err(refusal) => failed.push(format!("without {what}: refused: {refusal:?}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
