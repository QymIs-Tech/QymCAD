//! THE KEYS: a key goes down in a frame and comes up in the next, with the modifiers of its chord held over both; text
//! is typed into the widget that holds the keyboard. A key of the settings ([`Chord`], [`Binding`]) is given as the
//! toolkit's key it is read back from, so a binding is pressed exactly as a person presses it.

use qymcad_settings::hotkeys::{Binding, Chord};

use super::Driver;
use crate::error::DriverError;

/// What a binding came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyGiven {
    /// Its chords were pressed.
    Pressed,
    /// It holds no key: nothing was pressed.
    Unbound,
}

impl Driver {
    /// PRESS AND LET GO `key` with `modifiers` held, each in a frame of its own; then the program comes to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn key_with(&mut self, key: egui::Key, modifiers: egui::Modifiers) -> Result<(), DriverError> {
        self.key_now(key, modifiers);
        self.settle()
    }

    /// COPY, CUT OR PASTE BY THE KEYS as the windowing layer reports them: Ctrl+C and Ctrl+X as `Event::Copy` and
    /// `Event::Cut` with no key, Ctrl+V as `Event::Paste` with the text of the clipboard of the system, and nothing at
    /// all while that clipboard is empty, as egui-winit 0.35 sends them; the clipboard of the system is what the
    /// program last put there. Then the program comes to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn clip_key(&mut self, clip: ClipKey) -> Result<(), DriverError> {
        let event = match clip {
            ClipKey::Copy => Some(egui::Event::Copy),
            ClipKey::Cut => Some(egui::Event::Cut),
            ClipKey::Paste => {
                self.harness().copied().last().filter(|text| !text.is_empty()).cloned().map(egui::Event::Paste)
            }
        };
        self.frame(event.into_iter().collect());
        self.frame(Vec::new());
        self.settle()
    }

    /// PRESS AND LET GO `key` with `modifiers` held, each in a frame of its own, and nothing more: the program is not
    /// waited for, so the key lands while a job it started before still runs (an edit, an undo while a rebuild runs).
    pub fn key_now(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        let before = self.held;
        self.held = modifiers;
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
        self.held = before;
    }

    /// HOLD `key` DOWN over a frame, `seen` called while it is still down, then let it go: a key that acts while it is
    /// held (seeing through the bodies).
    pub fn while_held(&mut self, key: egui::Key, seen: impl FnOnce(&Driver)) {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![event(true)]);
        self.frame(Vec::new());
        seen(self);
        self.frame(vec![event(false)]);
    }

    /// PRESS AND LET GO `key` alone.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn key(&mut self, key: egui::Key) -> Result<(), DriverError> {
        self.key_with(key, egui::Modifiers::NONE)
    }

    /// Enter: the tool in hand applies, a field takes its value.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn enter(&mut self) -> Result<(), DriverError> {
        // a drag held is applied by letting its button go, as a person ends a drag
        if self.dragging() {
            return self.let_go_held();
        }
        self.key(egui::Key::Enter)
    }

    /// Esc: a step back, then the tool put down.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn escape(&mut self) -> Result<(), DriverError> {
        // a drag held is given up: Esc with the button still down, then the button let go
        if self.dragging() {
            self.key_now(egui::Key::Escape, egui::Modifiers::NONE);
            return self.let_go_held();
        }
        self.key(egui::Key::Escape)
    }

    /// Tab: the next field of the tool in hand.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn tab(&mut self) -> Result<(), DriverError> {
        self.key(egui::Key::Tab)
    }

    /// Undo, by its factory chord (Ctrl+Z): the home of a check holds the factory keys.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn undo(&mut self) -> Result<(), DriverError> {
        self.key_with(egui::Key::Z, egui::Modifiers::COMMAND)
    }

    /// Redo, by its factory chord (Ctrl+Y).
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn redo(&mut self) -> Result<(), DriverError> {
        self.key_with(egui::Key::Y, egui::Modifiers::COMMAND)
    }

    /// PRESS A CHORD of the settings.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the chord.
    pub fn chord(&mut self, chord: &Chord) -> Result<(), DriverError> {
        let pressed = qymcad_ui::press_of(chord);
        self.key_with(pressed.key, pressed.modifiers)
    }

    /// PRESS A BINDING of the settings: its chord, or its chords one after another.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after a chord.
    pub fn binding(&mut self, binding: &Binding) -> Result<KeyGiven, DriverError> {
        match binding {
            Binding::Chord(chord) => self.chord(chord).map(|()| KeyGiven::Pressed),
            Binding::Sequence(chords) => {
                for chord in chords {
                    self.chord(chord)?;
                }
                Ok(KeyGiven::Pressed)
            }
            Binding::Unbound => Ok(KeyGiven::Unbound),
        }
    }

    /// TYPE `text` into the widget that holds the keyboard, then let the program come to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the text.
    pub fn type_text(&mut self, text: &str) -> Result<(), DriverError> {
        self.frame(vec![egui::Event::Text(text.to_owned())]);
        self.settle()
    }

    /// TYPE `text` into the widget that holds the keyboard, and nothing more: the program is not waited for, so what
    /// stands while the check of the text runs is read before it answers.
    pub fn type_now(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.to_owned())]);
    }

    /// TYPE `text` into the widget that holds the keyboard and press Enter in the frames right after, and nothing
    /// more: Enter lands while the check of the value just typed still runs, as a person's fast hand lands it, and what
    /// it answered is read before the program is let come to rest ([`Driver::settle`]).
    pub fn type_and_enter_at_once(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.to_owned())]);
        self.key_now(egui::Key::Enter, egui::Modifiers::NONE);
    }

    /// REPLACE the text of the widget that holds the keyboard: all of it selected (Ctrl+A), `text` typed over it.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest.
    pub fn replace_text(&mut self, text: &str) -> Result<(), DriverError> {
        self.key_with(egui::Key::A, egui::Modifiers::COMMAND)?;
        if text.is_empty() {
            // Nothing typed over a selection leaves it standing: an empty text is the selection deleted.
            return self.key(egui::Key::Backspace);
        }
        self.type_text(text)
    }
}

/// A key of the clipboard: Ctrl+C, Ctrl+X, Ctrl+V.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKey {
    /// Copy.
    Copy,
    /// Cut.
    Cut,
    /// Paste.
    Paste,
}
