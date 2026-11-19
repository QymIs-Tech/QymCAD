//! The icon themes found on the disk while the program runs, and a theme whose id another took first.

use qymcad_harness::Driver;
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_phrase::key;

use crate::settings_pages::{Leftover, mine_icon, page_button, settings_buttons, two_icons, write_icon};

/// The buttons of the settings window showing `words`, waited for up to four seconds while the watcher of the theme
/// folder, which looks once a second, notices what a check put on the disk.
fn shown_after_a_look(driver: &mut Driver, words: &str) -> bool {
    for _ in 0..40 {
        if !settings_buttons(driver, words).is_empty() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        driver.settle().expect("the program comes to rest");
    }
    false
}

/// A folder theme a check puts on the disk: its folder and its manifest.
struct Theme {
    dir: &'static str,
    manifest: &'static str,
}

/// `theme` put into the folder of the icon themes of the home `home`, one good icon in it.
fn put_theme(home: &std::path::Path, theme: &Theme) {
    let folder = Home::under(home.to_path_buf()).folder(Folder::Resource(ResourceKind::IconTheme)).join(theme.dir);
    let [_, good] = two_icons();
    write_icon(&folder, good, &mine_icon("#123456", Leftover::None));
    std::fs::write(folder.join("manifest.ron"), theme.manifest).expect("the manifest");
}

/// A THEME PUT INTO THE FOLDER WHILE THE PROGRAM RUNS SHOWS ON ITS PAGE BY ITSELF, as the released program found the
/// themes on a thread of its own; A SECOND THEME OF THE SAME ID shows beside it marked, and inspected it says why it
/// is not used, where it is and how to give it an id of its own, as the released manager laid the conflict out. Red
/// before: a theme put in showed only after "Reload", and the second one inspected showed the first.
#[test]
fn a_theme_put_in_shows_by_itself_and_a_second_of_its_id_says_the_conflict() {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "icon-themes-found")
        .expect("a home of the check");
    let root = home.path().to_path_buf();
    let mut driver = Driver::start(qymcad_harness::Machine::of(home)).expect("the program starts");
    driver.settings_page(key!("settings-sec-appearance")).expect("the page of the appearance: the icons");
    put_theme(&root, &Theme { dir: "mine", manifest: r#"(id: "mine", name: "Mine", version: "1.0")"# });
    let found = shown_after_a_look(&mut driver, "Mine");
    put_theme(&root, &Theme { dir: "twin", manifest: r#"(id: "mine", name: "Twin", version: "1.0")"# });
    let twin = shown_after_a_look(&mut driver, "Twin");
    let mut said = false;
    if twin {
        let at = page_button(&mut driver, "Twin");
        driver.click(at.center()).expect("Twin is inspected");
        driver.settle().expect("the program comes to rest");
        let title = driver.say(key!("icontheme-mgr-conflict-title"));
        said = driver.widgets(&title).iter().any(|node| node.bounds.is_some());
    }
    driver.quit();
    assert!(found, "a theme put into the folder did not show on the page by itself");
    assert!(twin, "a second theme of the same id did not show");
    assert!(said, "the second theme inspected does not say why it is not used");
}
