//! The recent files, over generated sequences of what a person does with them: files opened (some twice, some an empty
//! path), the limit of the list changed, the program closed and started again, a file of the list deleted from the
//! disk and clicked. After every step the list is the freshest first, holds no file twice and no empty one, is no
//! longer than its limit, survives a new start whole, and a file gone from the disk is said and leaves the list
//! while the others stay.

use std::fs;
use std::path::{Path, PathBuf};

use proptest::prelude::*;
use qymcad_home::Home;
use qymcad_phrase::{MessageKey, Said, key};
use qymcad_settings::{FieldId, RecentOpen, SettingValue, SettingsChange, SettingsStore};

/// A fresh home for one generated case.
fn scratch(case: u64) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-settings").join(format!("recent-{case}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

/// One step of a person.
#[derive(Clone, Debug)]
enum Step {
    /// A file of the eight a person works with opened (or saved under it).
    Open(u8),
    /// An empty path offered as a file.
    OpenNothing,
    /// The limit of the list set.
    Limit(u8),
    /// The program closed and started again on the same home.
    Restart,
    /// A file deleted from the disk, then clicked in the list.
    Vanish(u8),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => (0u8..8).prop_map(Step::Open),
        1 => Just(Step::OpenNothing),
        1 => (1u8..12).prop_map(Step::Limit),
        1 => Just(Step::Restart),
        1 => (0u8..8).prop_map(Step::Vanish),
    ]
}

/// The file numbered `n` of the case's home.
fn file(home: &Path, n: u8) -> PathBuf {
    home.join("files").join(format!("part-{n}.qcad"))
}

/// The list a person expects: the model the store is checked against.
fn expect_opened(model: &mut Vec<PathBuf>, path: &Path, limit: usize) {
    model.retain(|kept| kept != path);
    model.insert(0, path.to_path_buf());
    model.truncate(limit.max(1));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    #[test]
    fn the_recent_list_is_freshest_first_unique_capped_kept_across_starts_and_says_a_vanished_file(
        steps in prop::collection::vec(step(), 1..40),
        case in any::<u64>(),
    ) {
        let root = scratch(case);
        let home = Home::under(root.clone());
        for n in 0..8 {
            fs::write(file(&root, n), b"a project").unwrap();
        }
        let mut store = SettingsStore::open(home.clone()).store;
        let mut model: Vec<PathBuf> = Vec::new();
        let mut limit = 10usize;
        for step in &steps {
            match step {
                Step::Open(n) => {
                    let path = file(&root, *n);
                    let _saved = store.remember_opened(&path);
                    expect_opened(&mut model, &path, limit);
                }
                Step::OpenNothing => {
                    let _saved = store.remember_opened(Path::new(""));
                }
                Step::Limit(to) => {
                    limit = usize::from(*to);
                    let change = SettingsChange { field: FieldId::RecentLimit, value: SettingValue::Number(f64::from(*to)) };
                    prop_assert!(store.apply(change).is_ok());
                    model.truncate(limit);
                }
                Step::Restart => store = SettingsStore::open(home.clone()).store,
                Step::Vanish(n) => {
                    let path = file(&root, *n);
                    let _gone = fs::remove_file(&path);
                    match store.open_recent(&path) {
                        RecentOpen::There(there) => prop_assert!(false, "a file gone from the disk opened: {}", there.display()),
                        RecentOpen::Gone(gone) => {
                            prop_assert_eq!(&gone.path, &path);
                            prop_assert_eq!(gone.phrase().key, MessageKey::Builtin(key!("recent-missing")));
                        }
                    }
                    model.retain(|kept| *kept != path);
                }
            }
            let files = store.machine().recent.files();
            prop_assert_eq!(files, model.as_slice(), "after {:?}", step);
            prop_assert!(files.len() <= limit.max(1));
            let mut unique = files.to_vec();
            unique.sort();
            unique.dedup();
            prop_assert_eq!(unique.len(), files.len());
            prop_assert!(files.iter().all(|path| !path.as_os_str().is_empty()));
        }
        let again = SettingsStore::open(home).store;
        prop_assert_eq!(again.machine().recent.files(), model.as_slice());
        let mut again = again;
        for kept in model.iter().filter(|kept| kept.is_file()) {
            prop_assert_eq!(again.open_recent(kept), RecentOpen::There(kept.clone()));
        }
        prop_assert_eq!(again.machine().recent.files(), model.as_slice(), "a file that is there stays in the list");
    }
}
