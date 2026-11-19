//! The checks of the fonts a tool writes with.

use qymcad_home::Home;
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_tool::FontDoor;

use super::Fonts;

/// The scan of the fonts of the machine is begun with the fonts, not by the first question: the scan given to the pool
/// at the start answers on its own, and the list opened after that is the shelf a scan of the same folders gives. The
/// released start began the scan on a thread; a scan in the frame took 536 ms for 232 faces.
#[test]
fn the_fonts_are_scanned_from_the_start_and_the_list_opened_later_takes_that_scan() {
    let pool = ThreadPool::start(ThreadCount::new(1)).expect("a pool");
    // a home that holds no folder: only the fonts of the machine are read, nothing is written
    let home = Home::under(std::path::PathBuf::from("/nonexistent/qymcad-fonts-scan"));
    let fonts = Fonts::of(&home, &pool.budget());
    let mut scan = fonts.scanning.borrow_mut().take().expect("the scan begun at the start");
    let answered = scan.wait(super::SCAN_WAIT);
    let qymcad_threads::Taken::Done(shelf) = answered else { panic!("the scan begun at the start gave no shelf") };
    let own = qymcad_fonts::FontShelf::scan(&fonts.folders);
    assert_eq!(shelf.faces(), own.faces(), "the scan of the start is not the scan of the folders");
    let _ = fonts.shelf.set(shelf);
    assert_eq!(fonts.shelf().faces(), own.faces(), "the list opened later is not the shelf scanned");
}
