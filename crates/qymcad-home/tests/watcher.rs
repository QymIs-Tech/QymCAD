//! The watcher contract: two surveys of the resource folders give exactly the files added, edited and removed between
//! them, by content; the watcher thread starts and stops without a change reported where there was none.

mod common;

use std::fs;

use common::{Note, note_bytes, scratch};
use qymcad_home::{Change, Folder, Home, Resource, ResourceEvent, ResourceKind, Survey, Watcher};

#[path = "watcher/watch_reload.rs"]
mod watch_reload;

#[test]
fn two_surveys_give_every_added_edited_and_removed_resource_and_nothing_else() {
    let root = scratch("watch-survey");
    let home = Home::under(root);
    let schemes = home.folder(Folder::Resource(ResourceKind::Scheme));
    let themes = home.folder(Folder::Resource(ResourceKind::IconTheme));
    fs::create_dir_all(&schemes).unwrap();
    fs::create_dir_all(themes.join("pack")).unwrap();
    fs::write(schemes.join("kept.ron"), note_bytes("kept")).unwrap();
    fs::write(schemes.join("edited.ron"), note_bytes("edited")).unwrap();
    fs::write(schemes.join("same-length.ron"), b"id: aaaa").unwrap();
    fs::write(schemes.join("removed.ron"), note_bytes("removed")).unwrap();
    fs::write(themes.join("pack").join("README.md"), b"before").unwrap();
    let kinds = [Note::KIND, ResourceKind::IconTheme];
    let before = Survey::of(&home, &kinds);

    fs::write(schemes.join("edited.ron"), note_bytes("edited-more")).unwrap();
    // The same length and, on a coarse clock, the same second: only the content tells the change.
    fs::write(schemes.join("same-length.ron"), b"id: bbbb").unwrap();
    fs::remove_file(schemes.join("removed.ron")).unwrap();
    fs::write(schemes.join("added.ron"), note_bytes("added")).unwrap();
    fs::write(schemes.join("ignored.txt"), b"not a scheme").unwrap();
    fs::write(themes.join("pack").join("README.md"), b"after").unwrap();
    let after = Survey::of(&home, &kinds);

    let mut want = vec![
        ResourceEvent { kind: ResourceKind::Scheme, path: schemes.join("added.ron"), change: Change::Added },
        ResourceEvent { kind: ResourceKind::Scheme, path: schemes.join("edited.ron"), change: Change::Edited },
        ResourceEvent { kind: ResourceKind::Scheme, path: schemes.join("same-length.ron"), change: Change::Edited },
        ResourceEvent { kind: ResourceKind::Scheme, path: schemes.join("removed.ron"), change: Change::Removed },
        ResourceEvent { kind: ResourceKind::IconTheme, path: themes.join("pack"), change: Change::Edited },
    ];
    want.sort();
    assert_eq!(before.changes_to(&after), want);
    assert!(after.changes_to(&after).is_empty(), "a survey compared with itself has changes");
}

#[test]
fn a_watcher_over_quiet_folders_reports_nothing_and_stops() {
    let root = scratch("watch-thread");
    let home = Home::under(root);
    let watcher = Watcher::start(&home, &[ResourceKind::Scheme]);
    let events = watcher.drain();
    assert!(events.is_empty(), "quiet folders report nothing: {events:?}");
    watcher.stop();
}
