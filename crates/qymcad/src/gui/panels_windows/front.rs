//! THE WINDOW IN FRONT and the Esc it is owed.
use super::*;

/// ESC CLOSES THE WINDOW IN FRONT, whichever it is, and is taken off the frame: the tool in hand behind the window and
/// the selection never see it. Who the press is for is the shell's one answer (`qymcad_shell::esc_for`): a field egui
/// let go on the press had all of it, a field of a window that locked Esc to itself gets it alone, a menu open over the
/// window in front is closed here, the repeats of a press held down are the windows' when the press was. Over the table of keys an open clash is answered "keep as it
/// was" first, and the settings stay.
///
/// Run at the top of the frame, before anything reads the keys. A window open by a record of its own (the list of
/// fonts, a question) takes it through `qymcad_shell::give_esc`. Answers whether Esc was the windows'.
pub(crate) fn esc_closes_the_front_window(win: &mut qymcad_ui_state::Windows, hk: &mut qymcad_ui_state::HotkeyCapture, ctx: &egui::Context) -> bool {
    let front = match qymcad_shell::esc_for(ctx) {
        qymcad_shell::EscFor::TheWork => return false,
        // left in the frame for the field, which reads it as it is drawn; the ladder of the work behind does not run
        qymcad_shell::EscFor::AFieldKeepsIt => return true,
        qymcad_shell::EscFor::AFieldLetGo | qymcad_shell::EscFor::TheHeldPress => return qymcad_shell::take_esc(ctx),
        // the menus of the program keep their being open in egui's memory: closed here, the key is not needed after
        qymcad_shell::EscFor::AMenu => {
            egui::Popup::close_all(ctx);
            return qymcad_shell::take_esc(ctx);
        }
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
