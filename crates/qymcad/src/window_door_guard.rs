//! Guard on THE ONE DOOR OF WINDOWS: egui's `Window::new` is called in `qymcad_shell::window` and nowhere else.
//!
//! The door gives a window an identity no language changes, holds it below the menus and writes it down as a window, so
//! the window in front is told from a box of fields at the geometry and takes its Esc. A window opened past the door
//! has none of the three. clippy refuses the call (`disallowed-methods` in the workspace `clippy.toml`) everywhere but
//! the shell crate, whose own `clippy.toml` leaves the entry out; this sweep holds the shell crate as well, and holds in
//! `cargo test` alone.
//!
//! The rule is checked by its shape on the code of a file, comments left out: a path to egui's window ending in
//! `Window::new(`; a `use` of egui that brings `Window` in by its bare name, written on one line or over several; and a
//! bare `Window::new(` in a file whose `use` of egui brings in everything (`egui::*`) or `Window` by name.
//!
//! A window takes its Esc through the door of the window in front alone (`qymcad_shell::esc_closes`): a file that opens
//! a window reads no `Key::Escape` in its working part. Read by the window itself, the key reached the tool behind as
//! well, or was taken by the door before the window saw it.

#[cfg(test)]
mod tests {
    /// The one place the call stands.
    const DOOR: &str = "qymcad-shell/src/windows.rs";

    /// A `use` of egui, gathered over the lines it is written on.
    struct UseOfEgui {
        /// The line it starts on, counted from 1.
        line: usize,
        text: String,
    }

    impl UseOfEgui {
        fn names_window(&self) -> bool {
            self.text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Window")
        }

        fn brings_everything(&self) -> bool {
            self.text.split_whitespace().collect::<String>().contains("egui::*")
        }
    }

    /// The code of a line, its comment left out.
    fn code_of(line: &str) -> &str {
        line.split("//").next().unwrap_or_default()
    }

    /// Every `use` of egui in the file `text`.
    fn uses_of_egui(text: &str) -> Vec<UseOfEgui> {
        let mut uses = Vec::new();
        let mut open: Option<UseOfEgui> = None;
        for (n, line) in text.lines().enumerate() {
            let code = code_of(line);
            if open.is_none() && code.trim_start().starts_with("use egui") {
                open = Some(UseOfEgui { line: n + 1, text: String::new() });
            }
            if let Some(u) = open.as_mut() {
                u.text.push_str(code);
                u.text.push(' ');
                if code.contains(';') {
                    uses.extend(open.take());
                }
            }
        }
        uses
    }

    /// Where `Window::new(` stands on the line of code `code`, each with the path written before it.
    fn calls_on(code: &str) -> impl Iterator<Item = &str> {
        code.match_indices("Window::new(").map(|(at, _)| {
            let start = code[..at].rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(0, |k| k + 1);
            &code[start..at]
        })
    }

    /// The lines of the file `text`, counted from 1, that open a window of egui or bring egui's window in under its bare
    /// name.
    fn windows_opened(text: &str) -> Vec<usize> {
        let uses = uses_of_egui(text);
        let bare_is_egui = uses.iter().any(|u| u.names_window() || u.brings_everything());
        let mut lines: Vec<usize> = uses.iter().filter(|u| u.names_window()).map(|u| u.line).collect();
        for (n, line) in text.lines().enumerate() {
            if calls_on(code_of(line)).any(|path| path.starts_with("egui::") || (path.is_empty() && bare_is_egui)) {
                lines.push(n + 1);
            }
        }
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    /// Whether the file `text` opens a window and reads Esc itself, in its working part: the code above its tests, comments
    /// left out.
    fn reads_esc_past_the_door(text: &str) -> bool {
        let working = qymcad_i18n::ratchet::working_part(text);
        let code: Vec<&str> = working.lines().map(code_of).collect();
        code.iter().any(|l| l.contains("qymcad_shell::window(")) && code.iter().any(|l| l.contains("Key::Escape"))
    }

    /// The windows that close on no Esc, and why: the notice of a crash stands over every window and is answered by its
    /// buttons alone, so an Esc meant for the window under it does not dismiss it unread.
    const NO_ESC: [&str; 1] = ["egui::Id::new(\"win_crash\")"];

    /// The arguments of the call that starts at the head of `rest`, split at their own commas.
    fn arguments(rest: &str) -> Vec<String> {
        let (mut depth, mut args, mut arg) = (0i32, Vec::new(), String::new());
        for c in rest.chars() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => break,
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    args.push(std::mem::take(&mut arg).trim().to_string());
                    continue;
                }
                _ => {}
            }
            arg.push(c);
        }
        args.push(arg.trim().to_string());
        args
    }

    /// The ids of the windows the file `text` opens, in its working part, that close on no Esc: neither a window of the
    /// program's record (`WinKind`, which the door of the window in front closes) nor one whose file hands it its Esc
    /// (`qymcad_shell::esc_closes(id, ctx)`). Reported behaviour: the question of the quality of a mesh and the save as a
    /// part stood in front, closed on no Esc, and the key reached the line in hand behind them.
    fn windows_closing_on_no_esc(text: &str) -> Vec<String> {
        let working = qymcad_i18n::ratchet::working_part(text);
        let code: String = working.lines().map(code_of).collect::<Vec<_>>().join("\n");
        let handed = |id: &str| code.contains(&format!("esc_closes({id},")) || code.contains(&format!("esc_closes({id} ,"));
        let of_the_record = |id: &str| id.contains("WinKind::") || id.contains("help_id()") || id.contains("settings_id()");
        code.match_indices("qymcad_shell::window(")
            .filter_map(|(at, call)| {
                let args = arguments(&code[at + call.len()..]);
                (args.len() == 3).then(|| args[1].clone())
            })
            .filter(|id| !of_the_record(id) && !handed(id) && !NO_ESC.contains(&id.as_str()))
            .collect()
    }

    /// The directory the sweep starts from.
    struct Root<'a>(&'a std::path::Path);

    impl Root<'_> {
        /// The path `path` written from the root, its parts joined by `/` on every system.
        fn name_of(&self, path: &std::path::Path) -> String {
            path.strip_prefix(self.0).unwrap_or(path).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
        }
    }

    /// The signal itself: a window opened by egui's path or imported by name is caught; the program's own `Window` of
    /// the hand, a comment and `WindowLevel` pass.
    #[test]
    fn the_signal_catches_a_window_opened_past_the_door() {
        let caught = [
            "    egui::Window::new(title).show(ctx, |ui| {});",
            "use egui::Window;",
            "use egui::{Context, Window};",
            "let w = egui::containers::window::Window::new(\"x\");",
            "use egui::*;\nfn f(ctx: &Context) {\n    Window::new(\"x\").show(ctx, |_| {});\n}",
            "use egui::{\n    Context,\n    Window,\n};\nfn f() {}",
            "use egui::{\n    Context,\n};\nuse egui::Window as W;",
        ];
        let passed = [
            "        let win = super::Window::new(egui::vec2(1280.0, 800.0));",
            "        win: super::window::Window::new(Self::SCREEN),",
            "/// `egui::Window::new(` is refused by clippy",
            "use egui::WindowLevel;",
            "    qymcad_shell::window(title, id, ctx)",
            "use egui::*;\nlet win = super::Window::new(egui::vec2(1.0, 1.0));",
            "use egui::{\n    Context,\n    WindowLevel,\n};\nlet w = Window::new(1);",
        ];
        let missed: Vec<&str> = caught.iter().copied().filter(|t| windows_opened(t).is_empty()).collect();
        let wrong: Vec<&str> = passed.iter().copied().filter(|t| !windows_opened(t).is_empty()).collect();
        assert!(missed.is_empty() && wrong.is_empty(), "the signal is off: missed {missed:?}, caught by mistake {wrong:?}");
    }

    /// The signal of Esc read past the door: a window reading the key itself is caught; one that takes it through the door,
    /// one that names the key in a comment or in its tests, and a file that opens no window pass.
    #[test]
    fn the_signal_catches_a_window_reading_its_own_esc() {
        let window = "    qymcad_shell::window(title, id, ctx).show(ctx, |ui| {});\n";
        let caught = [format!("    let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));\n{window}")];
        let passed = [
            format!("    let cancel = qymcad_shell::esc_closes(id, ctx);\n{window}"),
            format!("    // a bare key_pressed(egui::Key::Escape) reached the tool behind\n{window}"),
            format!("{window}#[cfg(test)]\nmod tests {{\n    fn f(h: &mut Hand) {{ h.key(egui::Key::Escape); }}\n}}\n"),
            "    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {}\n".to_string(),
        ];
        // a test-only item early in the file is not the test module: the working part goes on past it
        let late = format!("#[cfg(test)]\npub(crate) const PANICS: bool = false;\n\n    let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));\n{window}");
        let caught = [caught[0].clone(), late];
        let missed: Vec<&String> = caught.iter().filter(|t| !reads_esc_past_the_door(t)).collect();
        let wrong: Vec<&String> = passed.iter().filter(|t| reads_esc_past_the_door(t)).collect();
        assert!(missed.is_empty() && wrong.is_empty(), "the signal is off: missed {missed:?}, caught by mistake {wrong:?}");
    }

    /// The signal of a window closing on no Esc: a question with an id of its own and no Esc handed to it is caught; one
    /// handed its Esc, a window of the record and the notice of a crash pass.
    #[test]
    fn the_signal_catches_a_window_that_closes_on_no_esc() {
        let caught = "    qymcad_shell::window(tr1(\"mesh-title\", \"format\", name), egui::Id::new(\"win_mesh_quality\"), ctx).show(ctx, |ui| {});\n";
        let handed = "    let question = egui::Id::new(\"q\");\n    let esc = qymcad_shell::esc_closes(question, ctx);\n    qymcad_shell::window(format!(\"{} {}\", a, b), question, ctx);\n";
        let recorded = "    qymcad_shell::window(title, qymcad_ui_state::WinKind::About.id(), ctx);\n";
        let crash = "    qymcad_shell::window(title, egui::Id::new(\"win_crash\"), ctx);\n";
        assert_eq!(windows_closing_on_no_esc(caught), vec!["egui::Id::new(\"win_mesh_quality\")".to_string()], "the question with no Esc was missed");
        for t in [handed, recorded, crash] {
            assert!(windows_closing_on_no_esc(t).is_empty(), "caught by mistake: {t}");
        }
    }

    /// A path found on Windows is written with `/` as well, as the door is named.
    #[test]
    fn a_path_is_written_with_forward_slashes() {
        let root = std::path::Path::new("crates");
        let path: std::path::PathBuf = ["crates", "qymcad-shell", "src", "windows.rs"].iter().collect();
        assert_eq!(Root(root).name_of(&path), DOOR);
    }

    /// The sweep over every crate: the call stands once, at the door.
    #[test]
    fn a_window_is_opened_only_through_the_door() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates directory").to_path_buf();
        let mut found: Vec<String> = Vec::new();
        let mut esc_read: Vec<String> = Vec::new();
        let mut no_esc: Vec<String> = Vec::new();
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
                let rel = Root(&root).name_of(&p);
                found.extend(windows_opened(&text).into_iter().map(|n| format!("{rel}:{n}")));
                if reads_esc_past_the_door(&text) {
                    esc_read.push(rel.clone());
                }
                no_esc.extend(windows_closing_on_no_esc(&text).into_iter().map(|id| format!("{rel}: {id}")));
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
        assert!(no_esc.is_empty(), "a window closes on no Esc - neither of the record of windows nor handed its Esc by `qymcad_shell::esc_closes(id, ctx)`:\n{}", no_esc.join("\n"));
        assert!(esc_read.is_empty(), "a file opens a window and reads Esc itself, past the door of the window in front (`qymcad_shell::esc_closes`):\n{}", esc_read.join("\n"));
    }
}
