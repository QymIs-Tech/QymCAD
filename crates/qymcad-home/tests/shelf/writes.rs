//! A write of a person's file never destroys what was there: a write that fails leaves the old file whole and no
//! temporary file beside it, and a write that keeps the previous version leaves it beside the new one.

use std::fs;

use crate::common::scratch;
use crate::names_in;
use qymcad_home::{Kept, write_atomically, write_keeping_previous};

/// A WRITE THAT FAILS LEAVES THE PREVIOUS FILE WHOLE: a folder stands where the file is asked, the write is refused
/// naming that path, the folder is still a folder, the file written before beside it reads the same, and no temporary
/// file is left.
#[test]
fn a_write_that_fails_leaves_the_previous_file_and_no_temporary_file() {
    let dir = scratch("ported-write-fails");
    let kept = dir.join("proj.qcad");
    write_atomically(&kept, b"the work of a day").unwrap();
    let in_the_way = dir.join("dir.qcad");
    fs::create_dir_all(&in_the_way).unwrap();

    let refusal = write_atomically(&in_the_way, b"anything").expect_err("a write over a folder is refused");
    assert_eq!(refusal.path.as_deref(), Some(in_the_way.as_path()), "the refusal names the path written");
    assert!(in_the_way.is_dir(), "the folder in the way was replaced");
    assert_eq!(fs::read(&kept).unwrap(), b"the work of a day", "the file beside it changed");

    let refusal = write_keeping_previous(&in_the_way, b"anything", &dir.join("dir.qcad.bak"))
        .expect_err("a write keeping the previous over a folder is refused");
    assert_eq!(refusal.path.as_deref(), Some(in_the_way.as_path()));
    assert!(in_the_way.is_dir(), "the folder in the way was moved to the backup");
    assert!(!dir.join("dir.qcad.bak").exists(), "a folder was taken for a previous version");
    assert_eq!(names_in(&dir), vec!["dir.qcad".to_owned(), "proj.qcad".to_owned()], "a temporary file stayed");
}

/// A write that keeps the previous version, and what it leaves.
struct Keeping {
    /// What the target held before; none when there was no file.
    before: Option<&'static [u8]>,
    /// What is written.
    written: &'static [u8],
    /// Whether the previous version is kept.
    kept: Kept,
}

const KEEPING: &[Keeping] = &[
    Keeping { before: None, written: b"first", kept: Kept::Nothing },
    Keeping { before: Some(b"first"), written: b"second", kept: Kept::AsBackup },
    Keeping { before: Some(b"second"), written: b"", kept: Kept::AsBackup },
    Keeping { before: Some(b""), written: b"third", kept: Kept::AsBackup },
];

/// THE PREVIOUS VERSION STAYS BESIDE THE FILE: every write over an existing file leaves the old bytes in the backup
/// whole, a write with nothing before it makes no backup, and the target holds exactly what was written.
#[test]
fn every_write_over_a_file_keeps_the_previous_version_beside_it() {
    let dir = scratch("ported-write-keeps");
    let path = dir.join("p.qcad");
    let backup = dir.join("p.qcad.bak");
    let mut failures = Vec::new();
    for (step, row) in KEEPING.iter().enumerate() {
        let kept = write_keeping_previous(&path, row.written, &backup).unwrap();
        if kept != row.kept {
            failures.push(format!("step {step}: kept {kept:?}, expected {:?}", row.kept));
        }
        if fs::read(&path).ok().as_deref() != Some(row.written) {
            failures.push(format!("step {step}: the target does not hold what was written"));
        }
        let backed_up = fs::read(&backup).ok();
        match row.before {
            Some(before) if backed_up.as_deref() != Some(before) => {
                failures.push(format!("step {step}: the backup does not hold the previous version"));
            }
            None if backed_up.is_some() => failures.push(format!("step {step}: a backup with nothing before")),
            Some(_) | None => {}
        }
        if names_in(&dir)
            .iter()
            .any(|name| std::path::Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tmp")))
        {
            failures.push(format!("step {step}: a temporary file stayed"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
