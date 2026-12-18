//! HOW A FILE STANDS ON THE DISK: a table over every way a file can stand against the bytes it should hold - the same,
//! one byte off, longer, shorter, empty, missing, a folder in its place - told by its content and never by its clock;
//! and the mark a frame reads: missing for no file and for a folder, its length for a file, changed when the file is
//! written again to another length, and the bytes it keys a value by.

use std::fs;

use qymcad_home::{FileMark, OnDisk, WrittenLedger};

#[expect(dead_code, reason = "the common folder is shared with the shelf and the watcher; this file takes the scratch")]
mod common;

use common::scratch;

/// What a program would write: some lines of a program, the bytes of a file compared against.
const WRITTEN: &[u8] = b"%\nO1001\nG21 G90\nG0 X0 Y0\nM30\n%\n";

/// What stands at the path, and how it stands against [`WRITTEN`].
struct Stands {
    /// What is checked.
    what: &'static str,
    /// The file there; `None`: no file.
    file: Option<Vec<u8>>,
    /// How it stands.
    on_disk: OnDisk,
}

/// The bytes of [`WRITTEN`] with the byte at `at` changed.
fn one_off(at: usize) -> Vec<u8> {
    let mut bytes = WRITTEN.to_vec();
    bytes[at] ^= 1;
    bytes
}

/// Every way a file stands against the bytes it should hold.
fn table() -> Vec<Stands> {
    vec![
        Stands { what: "the same bytes", file: Some(WRITTEN.to_vec()), on_disk: OnDisk::Same },
        Stands { what: "the first byte off", file: Some(one_off(0)), on_disk: OnDisk::Foreign },
        Stands { what: "the last byte off", file: Some(one_off(WRITTEN.len() - 1)), on_disk: OnDisk::Foreign },
        Stands { what: "a byte more", file: Some([WRITTEN, &b"\n"[..]].concat()), on_disk: OnDisk::Foreign },
        Stands { what: "a byte fewer", file: Some(WRITTEN[1..].to_vec()), on_disk: OnDisk::Foreign },
        Stands { what: "empty", file: Some(Vec::new()), on_disk: OnDisk::Foreign },
        Stands { what: "no file", file: None, on_disk: OnDisk::Missing },
    ]
}

/// A FILE IS TOLD THE SAME, FOREIGN OR MISSING BY ITS BYTES where no ledger notes it: a table over every way it stands;
/// the mark of each is its length, or missing; the same bytes against an empty file are told the same, and a folder in
/// the place of the file is told foreign and marked missing.
#[test]
fn a_file_is_told_the_same_foreign_or_missing_by_its_bytes_and_marked_by_its_length() {
    let folder = scratch("on-disk-table");
    let none = WrittenLedger::default();
    for (at, row) in table().into_iter().enumerate() {
        let path = folder.join(format!("{at:02}.nc"));
        if let Some(bytes) = &row.file {
            fs::write(&path, bytes).expect("written");
        }
        assert_eq!(OnDisk::of(&path, WRITTEN, &none), row.on_disk, "{}", row.what);
        let mark = FileMark::of(&path);
        match &row.file {
            None => {
                assert_eq!(mark, FileMark::Missing, "{}: the mark", row.what);
                assert!(mark.key_bytes().is_empty(), "{}: the key of a file missing", row.what);
            }
            Some(bytes) => {
                let FileMark::There { len, .. } = mark else { panic!("{}: a file marked missing", row.what) };
                assert_eq!(Some(len), u64::try_from(bytes.len()).ok(), "{}: the length marked", row.what);
                assert_eq!(mark.key_bytes().len(), 8 + 16, "{}: the key of a file", row.what);
                // the file against its own bytes
                assert_eq!(OnDisk::of(&path, bytes, &none), OnDisk::Same, "{}: against its own bytes", row.what);
            }
        }
    }
    let empty = folder.join("empty.nc");
    fs::write(&empty, b"").expect("written");
    assert_eq!(OnDisk::of(&empty, b"", &none), OnDisk::Same, "an empty file against no bytes");
    let held = folder.join("a-folder.nc");
    fs::create_dir_all(&held).expect("a folder");
    assert_eq!(OnDisk::of(&held, WRITTEN, &none), OnDisk::Foreign, "a folder in the place of the file");
    assert_eq!(FileMark::of(&held), FileMark::Missing, "a folder is no file");
}

/// THE MARK OF A FILE CHANGES WHEN IT IS WRITTEN AGAIN TO ANOTHER LENGTH, AND STANDS WHILE NOTHING IS WRITTEN: read
/// twice it is the same; written longer, shorter or taken away, it is another, and so is the key of a value made from
/// it.
#[test]
fn the_mark_of_a_file_stands_while_nothing_is_written_and_changes_when_it_is_written_to_another_length() {
    let path = scratch("on-disk-mark").join("01_Contour.nc");
    let none = WrittenLedger::default();
    fs::write(&path, WRITTEN).expect("written");
    let first = FileMark::of(&path);
    assert_eq!(FileMark::of(&path), first, "read twice");
    let mut seen = vec![first];
    for bytes in [[WRITTEN, &b"G0 Z5\n"[..]].concat(), WRITTEN[..4].to_vec()] {
        fs::write(&path, &bytes).expect("written again");
        let mark = FileMark::of(&path);
        assert!(!seen.contains(&mark), "a mark seen before: {mark:?}");
        assert!(!seen.iter().any(|one| one.key_bytes() == mark.key_bytes()), "a key seen before");
        seen.push(mark);
    }
    fs::remove_file(&path).expect("taken away");
    assert_eq!(FileMark::of(&path), FileMark::Missing, "a file taken away");
    assert_eq!(OnDisk::of(&path, WRITTEN, &none), OnDisk::Missing, "a file taken away against its bytes");
}

/// A FILE IS STALE ONLY WHILE IT HOLDS THE BYTES THE LEDGER NOTED LAST: over every way a file stands, its own bytes
/// noted in the ledger of its folder make a differing file stale, and the same file noted with any other bytes - a byte
/// off, the bytes of another name - leaves it foreign; the ledger written and read back is the one noted, written
/// twice it is the same file, and a line that does not read is passed over.
#[test]
fn a_file_is_stale_only_while_it_holds_the_bytes_the_ledger_noted_last() {
    let folder = scratch("on-disk-ledger");
    for (at, row) in table().into_iter().enumerate() {
        let name = format!("{at:02}.nc");
        let path = folder.join(&name);
        let Some(bytes) = &row.file else { continue };
        fs::write(&path, bytes).expect("written");
        let mut ledger = WrittenLedger::default();
        ledger.noted(&name, bytes);
        let own = if row.on_disk == OnDisk::Same { OnDisk::Same } else { OnDisk::Stale };
        assert_eq!(OnDisk::of(&path, WRITTEN, &ledger), own, "{}: its own bytes noted", row.what);
        let mut other = WrittenLedger::default();
        other.noted(&name, &[bytes.as_slice(), b"%"].concat());
        other.noted("another.nc", bytes);
        let foreign = if row.on_disk == OnDisk::Same { OnDisk::Same } else { OnDisk::Foreign };
        assert_eq!(OnDisk::of(&path, WRITTEN, &other), foreign, "{}: other bytes noted", row.what);
        // noted again over the first: the last bytes noted are the ones that count
        other.noted(&name, bytes);
        assert_eq!(OnDisk::of(&path, WRITTEN, &other), own, "{}: noted again", row.what);
    }
    let mut ledger = WrittenLedger::default();
    ledger.noted("02_Pocket.nc", WRITTEN);
    ledger.noted("01_Contour.nc", b"G0 X0\n");
    ledger.write(&folder).expect("the ledger written");
    let first = fs::read(WrittenLedger::path_in(&folder)).expect("the ledger");
    assert_eq!(WrittenLedger::read(&folder), ledger, "the ledger read back");
    WrittenLedger::read(&folder).write(&folder).expect("written again");
    assert_eq!(fs::read(WrittenLedger::path_in(&folder)).expect("the ledger"), first, "written twice, another file");
    let spoilt = [&first[..], b"not a line\n0123 short\n"].concat();
    fs::write(WrittenLedger::path_in(&folder), spoilt).expect("lines spoilt");
    assert_eq!(WrittenLedger::read(&folder), ledger, "a line that does not read is not passed over");
    fs::remove_file(WrittenLedger::path_in(&folder)).expect("taken away");
    assert_eq!(WrittenLedger::read(&folder), WrittenLedger::default(), "no ledger holds nothing");
}
