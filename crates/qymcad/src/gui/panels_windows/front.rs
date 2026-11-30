//! THE WINDOW IN FRONT and the Esc it is owed.
use super::*;

/// ESC CLOSES THE WINDOW IN FRONT, whichever it is, and is taken off the frame: the tool in hand behind the window and
/// the selection never see it. Who the press is for is the shell's one answer (`qymcad_shell::esc_for`): a field of a
/// window typed into keeps it and lets the keyboard go, a menu open over the windows closes on it itself, the repeats of
/// a press held down are the windows' when the press was. Over the table of keys an open clash is answered "keep as it
/// was" first, and the settings stay.
///
/// Run at the top of the frame, before anything reads the keys. A window open by a record of its own (the list of
/// fonts, a question) takes it through `qymcad_shell::give_esc`. Answers whether Esc was the windows'.
pub(crate) fn esc_closes_the_front_window(win: &mut qymcad_ui_state::Windows, hk: &mut qymcad_ui_state::HotkeyCapture, ctx: &egui::Context) -> bool {
    let front = match qymcad_shell::esc_for(ctx) {
        qymcad_shell::EscFor::TheWork | qymcad_shell::EscFor::AMenu => return false,
        qymcad_shell::EscFor::AField | qymcad_shell::EscFor::TheHeldPress => return qymcad_shell::take_esc(ctx),
        qymcad_shell::EscFor::Window(front) => front,
    };
    let settings = front == WinKind::Settings.id();
    if settings && hk.clash.take().is_some() {
        return qymcad_shell::take_esc(ctx);
    }
    if !win.close_window(front) && !qymcad_shell::give_esc(front, ctx) {
        return false;
    }
    if settings {
        hk.settle();
    }
    qymcad_shell::take_esc(ctx)
}
