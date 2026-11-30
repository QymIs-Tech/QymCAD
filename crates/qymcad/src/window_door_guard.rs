//! Guard on THE ONE DOOR OF WINDOWS: egui's `Window::new` is called in `qymcad_shell::window` and nowhere else.
//!
//! The door gives a window an identity no language changes, holds it below the menus and writes it down as a window, so
//! the window in front is told from a box of fields at the geometry and takes its Esc. A window opened past the door
//! has none of the three. clippy refuses the call (`disallowed-methods` in the workspace `clippy.toml`) everywhere but
//! the shell crate, whose own `clippy.toml` leaves the entry out; this sweep holds the shell crate as well, and holds in
//! `cargo test` alone.
//!
//! The rule is checked by its shape on lines of code, comments left out: a path to egui's window ending in
//! `Window::new(`, and a `use` of egui that brings `Window` in by its bare name.

#[cfg(test)]
mod tests {
    /// The one place the call stands.
    const DOOR: &str = "qymcad-shell/src/windows.rs";

    /// Whether the line of code `line` opens a window of egui, or brings egui's window in under its bare name.
    fn opens_a_window(line: &str) -> bool {
        let code = line.split("//").next().unwrap_or_default();
        let path = code.match_indices("Window::new(").any(|(at, _)| {
            let start = code[..at].rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(0, |k| k + 1);
            code[start..at].starts_with("egui::")
        });
        let bare = code.trim_start().starts_with("use egui") && code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Window");
        path || bare
    }

    /// The signal itself: a window opened by egui's path or imported by name is caught; the program's own `Window` of
    /// the hand, a comment and `WindowLevel` pass.
    #[test]
    fn the_signal_catches_a_window_opened_past_the_door() {
        let caught = ["    egui::Window::new(title).show(ctx, |ui| {});", "use egui::Window;", "use egui::{Context, Window};", "let w = egui::containers::window::Window::new(\"x\");"];
        let passed = [
            "        let win = super::Window::new(egui::vec2(1280.0, 800.0));",
            "        win: super::window::Window::new(Self::SCREEN),",
            "/// `egui::Window::new(` is refused by clippy",
            "use egui::WindowLevel;",
            "    qymcad_shell::window(title, id, ctx)",
        ];
        let missed: Vec<&str> = caught.iter().copied().filter(|l| !opens_a_window(l)).collect();
        let wrong: Vec<&str> = passed.iter().copied().filter(|l| opens_a_window(l)).collect();
        assert!(missed.is_empty() && wrong.is_empty(), "the signal is off: missed {missed:?}, caught by mistake {wrong:?}");
    }

    /// The sweep over every crate: the call stands once, at the door.
    #[test]
    fn a_window_is_opened_only_through_the_door() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates directory").to_path_buf();
        let mut found: Vec<String> = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("sources are readable").flatten() {
                let p = e.path();
                if p.is_dir() {
                    if p.file_name().and_then(|n| n.to_str()) != Some("target") {
                        stack.push(p);
                    }
                    continue;
                }
                // THIS FILE ITSELF holds the samples the signal is tried on, written as strings
                if p.extension().and_then(|x| x.to_str()) != Some("rs") || p.file_name().and_then(|n| n.to_str()) == Some("window_door_guard.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("file is readable");
                let rel = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
                found.extend(text.lines().enumerate().filter(|(_, l)| opens_a_window(l)).map(|(n, _)| format!("{rel}:{}", n + 1)));
            }
        }
        let past: Vec<&String> = found.iter().filter(|at| !at.starts_with(DOOR)).collect();
        let at_the_door = found.len() - past.len();
        assert!(at_the_door == 1, "GUARD: the door `qymcad_shell::window` must open its window once in {DOOR}, and the sweep found it {at_the_door} times under {}", root.display());
        assert!(
            past.is_empty(),
            "a window is opened past `qymcad_shell::window(title, id, ctx)`, so it has no identity of its own and takes no Esc:\n{}",
            past.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
        );
    }
}
