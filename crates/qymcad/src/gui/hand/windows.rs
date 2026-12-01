use super::*;

impl<'a> Hand<'a> {
    /// FOLD THE WINDOW `title` by the arrow of its title bar, and wait as a person does until the fold is over: frames
    /// until egui asks for none at once (`repaint_delay`), at most two seconds of them. Ten frames left the body of the
    /// settings laid out under the folding title.
    pub fn fold_titled(&mut self, title: &str) -> bool {
        let Some(window) = self.window_titled(title) else { return false };
        let arrow = self
            .win
            .widgets
            .iter()
            .find(|w| w.kind == super::super::window::Kind::Button && w.label == "Hide" && window.contains(w.rect.center()) && w.rect.center().y < window.min.y + 40.0)
            .map(|w| w.rect.center());
        let Some(at) = arrow else { return false };
        self.press_screen(at);
        for _ in 0..120 {
            self.frame(Vec::new());
            if !self.win.repaint.is_zero() {
                break;
            }
        }
        true
    }

    /// TYPE `text` into the focused field, and answer how many passes egui ran for it: one, unless something drawn
    /// for the first time asked to throw its pass away and draw again (`request_discard`).
    pub fn passes_to_type(&mut self, text: &str) -> u64 {
        let before = self.win.ctx.cumulative_pass_nr();
        self.frame(vec![egui::Event::Text(text.to_string())]);
        self.win.ctx.cumulative_pass_nr() - before
    }

    /// THE CONTEXT OF THE WINDOW, for a check that reads what a frame left in its memory - the textures a window keeps
    /// and lets go of.
    pub fn ctx(&self) -> &egui::Context {
        &self.win.ctx
    }

    /// RIGHT-CLICK WHERE `word` IS WRITTEN, nearest `near`: a press and a release of the right button, each in a frame of
    /// its own, the pointer come to rest there first. Answers whether the word was on screen.
    pub fn right_click_word(&mut self, word: &str, near: egui::Pos2) -> bool {
        self.frame(Vec::new());
        let Some(at) = self.win.drawn.iter().filter(|(t, _)| t == word).map(|(_, r)| r.center()).min_by(|a, b| a.distance(near).total_cmp(&b.distance(near))) else {
            return false;
        };
        self.win.clock += 1.0;
        self.frame(vec![egui::Event::PointerMoved(at)]);
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        true
    }

    /// ONE FRAME OF `events` WITH `modifiers` HELD, as a keyboard sends keys pressed together - Esc and Ctrl+Z in one
    /// frame of a slow machine.
    pub fn frame_keys_held(&mut self, modifiers: egui::Modifiers, events: Vec<egui::Event>) -> &mut Self {
        self.frame_holding(modifiers, events)
    }
}
