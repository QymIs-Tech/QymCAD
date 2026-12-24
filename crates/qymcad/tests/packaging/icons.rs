//! THE PROGRAM CARRIES ITS ICON ON EVERY SYSTEM: in the `.exe` and on the window on Windows, on the window on macOS -
//! the bundle is checked with its other files ([`crate::macos`]) -, and every size of it a desktop asks for is in the
//! file. Reported behaviour: the builds of Windows and macOS showed the icon of the toolkit or none.

use crate::common::root;

/// THE `.exe` OF WINDOWS HOLDS THE PICTURES OF THE ICON: the largest of them, byte for byte, in the program built. A
/// build for another system has no place for an icon in its program, and says so.
#[test]
fn the_program_of_windows_holds_its_icon() {
    if !cfg!(windows) {
        println!("PASSED OVER: the icon in the program is one of a build for Windows");
        return;
    }
    let icon = std::fs::read(root().join("assets/icons/windows/qymcad.ico")).expect("the icon of Windows");
    let number = |at: usize| {
        let four: [u8; 4] = icon[at..at + 4].try_into().expect("four bytes");
        usize::try_from(u32::from_le_bytes(four)).expect("a length")
    };
    let entries = (0..usize::from(u16::from_le_bytes([icon[4], icon[5]]))).map(|k| 6 + 16 * k);
    let largest = entries.max_by_key(|at| number(at + 8)).expect("a picture");
    let picture = &icon[number(largest + 12)..number(largest + 12) + number(largest + 8)];
    let program = std::fs::read(env!("CARGO_BIN_EXE_qymcad")).expect("the program built");
    assert!(program.windows(picture.len()).any(|part| part == picture), "the program holds no picture of its icon");
}

#[test]
fn the_icon_of_the_window_is_a_square_picture_of_a_size_for_a_task_bar() {
    let icon = qymcad::harness::window_icon();
    assert_eq!(icon.width, icon.height, "a square");
    assert!(icon.width >= 128, "{} pixels wide", icon.width);
    assert_eq!(icon.rgba.len(), usize::try_from(4 * icon.width * icon.height).expect("a length"));
    assert!(icon.rgba.iter().skip(3).step_by(4).any(|alpha| *alpha == 255), "a picture of nothing");
}

#[test]
fn the_icon_of_windows_holds_every_size_a_desktop_asks_for() {
    let bytes = std::fs::read(root().join("assets/icons/windows/qymcad.ico")).expect("the icon of Windows");
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    // a width of 256 is written as 0 in the one byte it has
    let mut sizes: Vec<u16> =
        (0..count).map(|k| u16::from(bytes[6 + 16 * k])).map(|w| if w == 0 { 256 } else { w }).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [16, 24, 32, 48, 64, 128, 256]);
}

#[test]
fn the_icon_of_macos_is_whole_and_holds_the_large_sizes() {
    let bytes = std::fs::read(root().join("assets/icons/macos/qymcad.icns")).expect("the icon of macOS");
    let length = |at: usize| {
        usize::try_from(u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])).expect("a length")
    };
    assert_eq!((&bytes[..4], length(4)), (b"icns".as_slice(), bytes.len()), "the head of the file");
    let mut kinds = Vec::new();
    let mut at = 8;
    while at < bytes.len() {
        kinds.push(String::from_utf8_lossy(&bytes[at..at + 4]).into_owned());
        at += length(at + 4);
    }
    // 128, 256, 512 and 1024 pixels
    let missing: Vec<&str> =
        ["ic07", "ic08", "ic09", "ic10"].into_iter().filter(|kind| !kinds.iter().any(|k| k == kind)).collect();
    assert!(missing.is_empty(), "no {missing:?} among {kinds:?}");
}
