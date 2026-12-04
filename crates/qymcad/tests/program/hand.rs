//! A person's hand on the harness: a home of the checks, a click on a widget found by its words, text typed, keys.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use qymcad::harness::{Harness, HarnessStart, MachineGraphics, ScreenSize, SeenNode, ThisCopy};

/// The window of the checks, points.
pub(crate) const SCREEN: ScreenSize = ScreenSize { width: 1280.0, height: 800.0 };

/// Homes made by this run, numbered so checks running side by side never share one.
static HOMES: AtomicU32 = AtomicU32::new(0);

/// A HOME FOLDER OF THE CHECKS, fresh and empty, under the build's own folder of checks (never the system's temporary
/// folder); removed when the check lets it go.
pub(crate) struct CheckHome {
    path: PathBuf,
}

impl CheckHome {
    /// Where it is.
    pub(crate) fn path(&self) -> PathBuf {
        self.path.clone()
    }
}

impl Drop for CheckHome {
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.path);
    }
}

/// A fresh, empty home folder of the checks.
pub(crate) fn empty_home() -> CheckHome {
    let number = HOMES.fetch_add(1, Ordering::SeqCst);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("program-{}-{number}", std::process::id()));
    let _gone = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a home folder");
    CheckHome { path }
}

/// What the program is started with on `home`.
pub(crate) fn start_on(home: &CheckHome) -> HarnessStart {
    HarnessStart {
        home: home.path(),
        locale: "en".to_owned(),
        screen: SCREEN,
        graphics: MachineGraphics::NotAsked,
        copy: ThisCopy::unreleased(),
        splash: qymcad::harness::StartSplash::PassedOver,
        density: qymcad::harness::WindowDensity::Plain,
    }
}

/// One frame with `events`.
pub(crate) fn frame(harness: &mut Harness, events: Vec<egui::Event>) {
    let _seen = harness.frame(egui::RawInput { events, ..egui::RawInput::default() });
}

/// `count` frames with nothing pressed: the program comes on as a person waits.
pub(crate) fn frames(harness: &mut Harness, count: u32) {
    for _ in 0..count {
        frame(harness, Vec::new());
    }
}

/// The middle of a widget.
pub(crate) fn middle(node: &SeenNode) -> egui::Pos2 {
    node.bounds.expect("a widget on screen has bounds").center()
}

/// A click of the first button at `at`: the pointer comes, the button goes down, the button comes up.
pub(crate) fn click_at(harness: &mut Harness, at: egui::Pos2) {
    frame(harness, vec![egui::Event::PointerMoved(at)]);
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(harness, vec![press(true)]);
    frame(harness, vec![press(false)]);
}

/// Text typed into the widget that has the keyboard.
pub(crate) fn type_text(harness: &mut Harness, text: &str) {
    frame(harness, vec![egui::Event::Text(text.to_owned())]);
    frame(harness, Vec::new());
}

/// A key pressed and let go `times` times.
pub(crate) fn press_key(harness: &mut Harness, key: egui::Key, times: usize) {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let mut events = Vec::new();
    for _ in 0..times {
        events.push(event(true));
        events.push(event(false));
    }
    frame(harness, events);
}
