//! THE WINDOW IN FRONT and the Esc it is owed.
use super::*;

/// ESC CLOSES THE WINDOW IN FRONT, whichever it is, and is taken off the frame: the tool in hand behind the window and
/// the selection never see it. Who the press is for is the shell's one answer (`qymcad_shell::esc_for`): a field egui
/// let go on the press had all of it, a field of a window that locked Esc to itself gets it alone, a menu open over the
/// window in front is closed here, the repeats of a press held down are the windows' when the press was. Over the table
/// of keys an open clash is answered "keep as it was" first, and the settings stay.
///
/// Run at the top of the frame, before anything reads the keys. A window open by a record of its own (the list of
/// fonts, a question) takes it through `qymcad_shell::give_esc`. With the key taken off the frame, the other keys of
/// the frame still reach the commands: Ctrl+Z pressed with the Esc that closed Help undoes.
pub(crate) fn esc_closes_the_front_window(win: &mut qymcad_ui_state::Windows, hk: &mut qymcad_ui_state::HotkeyCapture, ctx: &egui::Context) {
    let windows = match qymcad_shell::esc_for(ctx) {
        qymcad_shell::EscFor::TheWork => return,
        // left in the frame for the field, which reads it as it is drawn (`qymcad_shell::esc_for_the_work`)
        qymcad_shell::EscFor::AFieldKeepsIt => return qymcad_shell::hold_esc(ctx),
        qymcad_shell::EscFor::AFieldLetGo | qymcad_shell::EscFor::TheHeldPress => {
            qymcad_shell::take_esc(ctx);
            return;
        }
        // the menus of the program keep their being open in egui's memory: closed here, the key is not needed after
        qymcad_shell::EscFor::AMenu => {
            egui::Popup::close_all(ctx);
            qymcad_shell::take_esc(ctx);
            return;
        }
        qymcad_shell::EscFor::Windows(windows) => windows,
    };
    if windows.first() == Some(&WinKind::Settings.id()) && hk.clash.take().is_some() {
        qymcad_shell::take_esc(ctx);
        return;
    }
    // a window closed in the frame before still stood on its layer: it closes nothing, and the one under it takes the key
    let Some(front) = windows.into_iter().find(|id| closes(*id, win, ctx)) else { return };
    if front == WinKind::Settings.id() {
        hk.settle();
    }
    qymcad_shell::take_esc(ctx);
}

/// Whether Esc closes the window `id` - by the record of the program's windows, or by a record of its own - and closes
/// it.
fn closes(id: egui::Id, win: &mut qymcad_ui_state::Windows, ctx: &egui::Context) -> bool {
    win.close_window(id) || qymcad_shell::give_esc(id, ctx)
}
