//! A theme edited on disk is seen every time: every edit of an icon, of the manifest, an icon removed and put back, a
//! theme renamed, a read that fails for a moment, and the watcher thread itself, which hands the change over and wakes
//! the window.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::common::scratch;
use qymcad_home::{Change, Folder, Home, ResourceEvent, ResourceKind, Survey, Watcher};

/// The icon of a sketch line before any edit.
const LINE: &[u8] = br#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10"/></svg>"#;

/// What a theme's manifest names.
struct Named<'a> {
    /// The id of the theme.
    id: &'a str,
    /// Its name for a person.
    name: &'a str,
}

/// The manifest of a theme.
fn manifest(named: &Named<'_>) -> String {
    let Named { id, name } = named;
    format!("(id: \"{id}\", name: \"{name}\", version: \"1.0.0\", author: \"Tester\", license: \"MIT\")")
}

/// What a person does to the theme folder between two looks.
enum Edit {
    /// An icon written with this content.
    Icon { name: &'static str, svg: String },
    /// The manifest written again.
    Manifest { id: &'static str, name: &'static str },
    /// An icon removed.
    RemoveIcon { name: &'static str },
    /// The theme's folder renamed.
    RenameTheme { to: &'static str },
    /// Nothing at all.
    Nothing,
}

/// An edit and the events the next look gives.
struct Step {
    edit: Edit,
    want: Want,
}

/// The events a look gives.
enum Want {
    /// The theme of this folder is edited.
    Edited { theme: &'static str },
    /// The theme of the first folder is gone and the one of the second has appeared.
    Renamed { from: &'static str, to: &'static str },
    /// No event.
    Quiet,
}

/// An edit of icon `name` that differs from every other: the number makes each content new.
fn edit_icon(name: &'static str, number: u32) -> Edit {
    let svg = format!(r#"<svg viewBox="0 0 24 24"><path d="M0 0 L{number} {number}"/></svg>"#);
    Edit::Icon { name, svg }
}

/// The steps: an icon edited, six edits in a row on two icons (a reload never stops after three), the manifest
/// edited and its id changed, an icon removed and put back, nothing, the theme renamed.
fn steps() -> Vec<Step> {
    let edited = || Want::Edited { theme: "watch-theme" };
    let first = Edit::Icon { name: "line.svg", svg: "<svg><rect/></svg>".into() };
    let mut steps = vec![Step { edit: first, want: edited() }];
    for number in 1..=6 {
        let name = if number % 2 == 1 { "line.svg" } else { "circle.svg" };
        steps.push(Step { edit: edit_icon(name, number * 10), want: edited() });
    }
    steps.extend([
        Step { edit: Edit::Manifest { id: "watch-theme", name: "Watch Theme Updated" }, want: edited() },
        Step { edit: Edit::Manifest { id: "watched-new", name: "Watch Theme" }, want: edited() },
        Step { edit: Edit::RemoveIcon { name: "line.svg" }, want: edited() },
        Step { edit: Edit::Icon { name: "line.svg", svg: String::from_utf8(LINE.to_vec()).unwrap() }, want: edited() },
        Step { edit: Edit::Nothing, want: Want::Quiet },
        Step {
            edit: Edit::RenameTheme { to: "watched-new" },
            want: Want::Renamed { from: "watch-theme", to: "watched-new" },
        },
    ]);
    steps
}

/// A theme folder `name` with a manifest and two icons, in the icon themes of `home`.
fn theme(home: &Home, name: &str) -> PathBuf {
    let pack = home.folder(Folder::Resource(ResourceKind::IconTheme)).join(name);
    fs::create_dir_all(pack.join("icons").join("sketch")).unwrap();
    fs::write(pack.join("manifest.ron"), manifest(&Named { id: name, name: "Watch Theme" })).unwrap();
    fs::write(pack.join("icons").join("sketch").join("line.svg"), LINE).unwrap();
    fs::write(pack.join("icons").join("sketch").join("circle.svg"), b"<svg><circle/></svg>").unwrap();
    pack
}

/// Carry out one edit on the theme folder `pack`; the folder it stands in after it.
fn carry_out(edit: &Edit, pack: &Path) -> PathBuf {
    let icons = pack.join("icons").join("sketch");
    match edit {
        Edit::Icon { name, svg } => fs::write(icons.join(name), svg).unwrap(),
        Edit::Manifest { id, name } => fs::write(pack.join("manifest.ron"), manifest(&Named { id, name })).unwrap(),
        Edit::RemoveIcon { name } => fs::remove_file(icons.join(name)).unwrap(),
        Edit::RenameTheme { to } => {
            let renamed = pack.with_file_name(to);
            fs::rename(pack, &renamed).unwrap();
            return renamed;
        }
        Edit::Nothing => {}
    }
    pack.to_path_buf()
}

/// An event of the icon theme at `path`.
fn event(path: PathBuf, change: Change) -> ResourceEvent {
    ResourceEvent { kind: ResourceKind::IconTheme, path, change }
}

/// EVERY EDIT OF A THEME IS SEEN, EVERY TIME, by its content: an icon edited (also the same icon six times in a row),
/// the manifest edited (also its id), an icon removed and put back each make one edit of the theme; a look with
/// nothing done gives nothing; a theme renamed is the old one gone and the new one found. A theme written as one file
/// of `.qicons` is seen the same.
#[test]
fn every_edit_of_a_theme_on_disk_is_seen_by_the_next_look() {
    let home = Home::under(scratch("ported-watch-steps"));
    let themes = home.folder(Folder::Resource(ResourceKind::IconTheme));
    let mut pack = theme(&home, "watch-theme");
    let kinds = [ResourceKind::IconTheme];
    let mut before = Survey::of(&home, &kinds);
    let mut failures = Vec::new();
    for (number, step) in steps().iter().enumerate() {
        pack = carry_out(&step.edit, &pack);
        let after = Survey::of(&home, &kinds);
        let want = match step.want {
            Want::Edited { theme } => vec![event(themes.join(theme), Change::Edited)],
            Want::Renamed { from, to } => {
                let mut both = vec![event(themes.join(from), Change::Removed), event(themes.join(to), Change::Added)];
                both.sort();
                both
            }
            Want::Quiet => Vec::new(),
        };
        let got = before.changes_to(&after);
        if got != want {
            failures.push(format!("step {number}: {got:?}, expected {want:?}"));
        }
        before = after;
    }

    let file_theme = themes.join("single.qicons");
    fs::write(&file_theme, b"one").unwrap();
    let with_file = Survey::of(&home, &kinds);
    if before.changes_to(&with_file) != vec![event(file_theme.clone(), Change::Added)] {
        failures.push("a theme of one file written is not seen as added".to_owned());
    }
    fs::write(&file_theme, b"two").unwrap();
    if with_file.changes_to(&Survey::of(&home, &kinds)) != vec![event(file_theme, Change::Edited)] {
        failures.push("a theme of one file edited is not seen as edited".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A READ THAT FAILS FOR A MOMENT DOES NOT STICK: an icon of a theme that cannot be read leaves the theme out of the
/// look (it is said as gone), and once the icon reads again the theme is found again with its new content. A check
/// run with the rights to read any file cannot make a file unreadable, and says so.
#[cfg(unix)]
#[test]
fn a_theme_that_cannot_be_read_for_a_moment_is_found_again_when_it_can() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::under(scratch("ported-watch-transient"));
    let pack = theme(&home, "transient-theme");
    let line = pack.join("icons").join("sketch").join("line.svg");
    let kinds = [ResourceKind::IconTheme];
    let before = Survey::of(&home, &kinds);
    fs::set_permissions(&line, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&line).is_ok() {
        fs::set_permissions(&line, fs::Permissions::from_mode(0o644)).unwrap();
        eprintln!("PASSED OVER: this run reads a file without the right to read it");
        return;
    }
    let unreadable = Survey::of(&home, &kinds);
    fs::set_permissions(&line, fs::Permissions::from_mode(0o644)).unwrap();
    fs::write(&line, b"<svg><path d=\"M0 0h24v24z\"/></svg>").unwrap();
    let readable = Survey::of(&home, &kinds);
    assert_eq!(before.changes_to(&unreadable), vec![event(pack.clone(), Change::Removed)]);
    assert_eq!(unreadable.changes_to(&readable), vec![event(pack.clone(), Change::Added)], "the failure stuck");
    assert_eq!(before.changes_to(&readable), vec![event(pack, Change::Edited)]);
}

/// THE WATCHER THREAD HANDS AN EDIT OVER AND WAKES THE WINDOW: an icon edited after the start is drained as an edit of
/// its theme within the bound of a watcher that never looks (30 s; it looks once a second), the wake is called, and
/// the watcher stops.
#[test]
fn the_watcher_thread_hands_an_edit_over_and_wakes_the_window() {
    let home = Home::under(scratch("ported-watch-thread"));
    let pack = theme(&home, "bg-watcher-theme");
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    let watcher = Watcher::start_waking(
        &home,
        &[ResourceKind::IconTheme],
        Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    fs::write(pack.join("icons").join("sketch").join("line.svg"), b"<svg><rect/></svg>").unwrap();

    let deadline = Instant::now() + Duration::from_secs(30);
    let mut events = Vec::new();
    while events.is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        events.extend(watcher.drain());
    }
    assert_eq!(events, vec![event(pack, Change::Edited)], "the edit was not handed over");
    let wake_deadline = Instant::now() + Duration::from_secs(5);
    while woken.load(Ordering::SeqCst) == 0 && Instant::now() < wake_deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(woken.load(Ordering::SeqCst) > 0, "the window was not woken after the change");
    watcher.stop();
}
