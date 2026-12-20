//! The keys: which action a press runs, and how a person rebinds one.
//!
//! An action is named by an [`ActionId`] (its area and its code), never by its key: a key is rebindable, an action is
//! not. The rows of the table ([`HotkeyRow`]) are declared by whoever owns the actions - the general rows here
//! ([`general_rows`]), each workbench its own through the command registry - and passed to every question, so this
//! crate names no workbench. The person's record ([`HotkeySettings`]) holds only what differs from the factory: a
//! record of the full layout would freeze it, and an action added later would never get its key for anyone who had
//! ever touched the keys.

mod again;
mod chord;
mod keys;
mod platform;
mod table;

use std::collections::BTreeMap;

use qymcad_home::Platform;
use qymcad_phrase::{Arg, Phrase, key};
use serde::{Deserialize, Serialize};

pub use again::{KeyAgain, KeyboardSettings};
pub use chord::{Binding, Chord, Modifier, NotABinding};
pub use keys::{Bindable, KeyName};
pub use platform::{ControlKey, Held, Kept, PlatformKeys};
pub use table::{
    ActionId, ActionSpelling, AltKey, AreaId, Code, Focus, Followed, HotkeyRow, KeyTrail, NotAnAction, Press, Rebind,
    chord_of, general_rows,
};

/// The person's bindings: only those that differ from the factory ones. A factory binding is never stored, so the
/// record survives any growth of the table.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HotkeySettings {
    changed: BTreeMap<ActionId, Binding>,
}

/// What became of a request to bind an action.
#[derive(Clone, Debug, PartialEq)]
pub enum BindOutcome {
    /// The action has the binding now.
    Bound,
    /// The binding cannot go to this action; the words say why.
    Refused(Phrase),
    /// Another action that acts where this one does holds a binding this one would collide with. Nothing changed; the
    /// person settles it with [`HotkeySettings::settle`].
    Clash(Clash),
}

/// A binding asked for by one action while another holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The action being bound.
    pub asking: ActionId,
    /// The binding asked for.
    pub binding: Binding,
    /// The action that holds a colliding binding now.
    pub holder: ActionId,
}

/// How a clash is settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClashChoice {
    /// The holder gets the binding the asking action had: nothing ends up without a key.
    Swap,
    /// The asking action takes the binding, the holder is left with none.
    Unbind,
}

/// What became of a reset of one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResetOutcome {
    /// The action has its factory binding again.
    Reset,
    /// Another action holds the factory binding now; nothing changed. Settled like a clash of a press.
    Clash(Clash),
}

impl HotkeySettings {
    /// The bindings a person changed, as a record of another program holds them (the released program kept the same
    /// spelling `area.code` and only the differences too), each already judged by its reader.
    pub(crate) fn of_changed(changed: BTreeMap<ActionId, Binding>) -> HotkeySettings {
        HotkeySettings { changed }
    }

    /// The binding of `action` now: the person's, else the factory one, else none.
    #[must_use]
    pub fn binding(&self, rows: &[HotkeyRow], action: &ActionId) -> Binding {
        match self.changed.get(action) {
            Some(binding) => binding.clone(),
            None => rows.iter().find(|row| &row.action == action).map_or(Binding::Unbound, |row| row.factory.clone()),
        }
    }

    /// Bind `action` to `binding`, unless the system or the program keeps a chord of it, or another action that acts
    /// where this one does holds a colliding binding. An action's own factory binding is never refused: putting it back
    /// as it was must always be possible by hand.
    #[must_use]
    pub fn bind(&mut self, rows: &[HotkeyRow], platform: Platform, request: BindRequest) -> BindOutcome {
        let BindRequest { action, binding } = request;
        let Some(row) = rows.iter().find(|row| row.action == action) else {
            return BindOutcome::Refused(no_such_action(&action));
        };
        if row.rebind == Rebind::Fixed {
            return BindOutcome::Refused(Phrase::new(key!("hotkeys-fixed")));
        }
        let refused = if binding == row.factory { None } else { refusal(PlatformKeys::of(platform), &binding) };
        if let Some(why) = refused {
            return BindOutcome::Refused(why);
        }
        if let Some(holder) = self.holder(rows, &action, &binding) {
            return BindOutcome::Clash(Clash { asking: action, binding, holder });
        }
        self.record(rows, action, binding);
        BindOutcome::Bound
    }

    /// Settle a clash: the asking action always gets its binding, the holder gets what the choice says.
    pub fn settle(&mut self, rows: &[HotkeyRow], clash: Clash, choice: ClashChoice) {
        let for_holder = match choice {
            ClashChoice::Swap => self.binding(rows, &clash.asking),
            ClashChoice::Unbind => Binding::Unbound,
        };
        self.record(rows, clash.asking, clash.binding);
        self.record(rows, clash.holder, for_holder);
    }

    /// Put `action` back to its factory binding, unless another action holds that binding now: then nothing changes and
    /// the clash is handed back, to be settled like a press of that key. Applied regardless, two actions would share
    /// one key.
    #[must_use]
    pub fn reset(&mut self, rows: &[HotkeyRow], action: &ActionId) -> ResetOutcome {
        let factory = rows.iter().find(|row| &row.action == action).map_or(Binding::Unbound, |row| row.factory.clone());
        if let Some(holder) = self.holder(rows, action, &factory) {
            return ResetOutcome::Clash(Clash { asking: action.clone(), binding: factory, holder });
        }
        self.changed.remove(action);
        ResetOutcome::Reset
    }

    /// Put every action of `area` back to its factory binding. An action whose factory binding is held by an action of
    /// another area is left without a key rather than sharing it.
    pub fn reset_area(&mut self, rows: &[HotkeyRow], area: &AreaId) {
        self.changed.retain(|action, _| &action.area != area);
        for row in rows.iter().filter(|row| &row.action.area == area) {
            if self.holder(rows, &row.action, &row.factory).is_some() {
                self.changed.insert(row.action.clone(), Binding::Unbound);
            }
        }
    }

    /// The binding a press of `action` answers to on the system of `keys`: its binding, but for one the person changed
    /// onto a chord that system keeps (a profile carried from a Mac binds Ctrl+W, which erases a word in a field on
    /// Linux), which runs nothing there, as released. The binding stays stored, so the same settings on the system it
    /// was made on press as before; a factory binding on a kept chord (Ctrl+Z for undo) runs everywhere.
    /// A stored entry equal to the factory binding is the factory binding, as [`HotkeySettings::bind`] takes it.
    fn pressed_binding(&self, rows: &[HotkeyRow], action: &ActionId, keys: &PlatformKeys) -> Binding {
        let factory = rows.iter().find(|row| &row.action == action).map(|row| &row.factory);
        match self.changed.get(action) {
            Some(changed) if Some(changed) != factory && refusal(keys, changed).is_some() => Binding::Unbound,
            Some(_) | None => self.binding(rows, action),
        }
    }

    /// The action `chord` runs in `area` on the system of `keys`: an action of the area or a general one bound to
    /// exactly this chord.
    #[must_use]
    pub fn action_for(&self, rows: &[HotkeyRow], press: KeyPress<'_>) -> Option<ActionId> {
        let pressed = Binding::Chord(press.chord.clone());
        rows.iter()
            .filter(|row| row.action.area.acts_in(press.area))
            .find(|row| self.pressed_binding(rows, &row.action, press.keys) == pressed)
            .map(|row| row.action.clone())
    }

    /// Follow a press through key sequences: an action when the chords pressed so far are a whole binding, a wait when
    /// they begin one, nothing otherwise. A chord that ends no sequence begun before it starts afresh, so a stray first
    /// chord never swallows the next binding.
    #[must_use]
    pub fn follow(&self, rows: &[HotkeyRow], press: KeyPress<'_>, trail: &mut KeyTrail) -> Followed {
        let KeyPress { area, chord, keys } = press;
        let chord = chord.clone();
        trail.push(chord.clone());
        let scope: Vec<&HotkeyRow> = rows.iter().filter(|row| row.action.area.acts_in(area)).collect();
        let pressed = trail.chords().to_vec();
        let whole =
            scope.iter().find(|row| self.pressed_binding(rows, &row.action, keys).chords() == pressed.as_slice());
        if let Some(row) = whole {
            trail.clear();
            return Followed::Action(row.action.clone());
        }
        let begins = scope.iter().any(|row| {
            let binding = self.pressed_binding(rows, &row.action, keys);
            binding.chords().len() > pressed.len() && binding.chords().starts_with(&pressed)
        });
        if begins {
            return Followed::Waiting;
        }
        trail.clear();
        if pressed.len() > 1 {
            self.follow(rows, KeyPress { area, chord: &chord, keys }, trail)
        } else {
            Followed::Nothing
        }
    }

    /// Every action whose binding the person changed.
    #[must_use]
    pub fn changed(&self) -> Vec<ActionId> {
        self.changed.keys().cloned().collect()
    }

    /// Record a binding, keeping the record clean: a factory binding removes the entry rather than repeating it.
    fn record(&mut self, rows: &[HotkeyRow], action: ActionId, binding: Binding) {
        let factory = rows.iter().find(|row| row.action == action).map(|row| &row.factory);
        if factory == Some(&binding) {
            self.changed.remove(&action);
        } else {
            self.changed.insert(action, binding);
        }
    }

    /// Another action that acts where `action` does and holds a binding colliding with `binding`. Compared as chords,
    /// not as text: `Shift+Ctrl+W` written by hand and `Ctrl+Shift+W` are one key.
    fn holder(&self, rows: &[HotkeyRow], action: &ActionId, binding: &Binding) -> Option<ActionId> {
        rows.iter()
            .filter(|row| &row.action != action && row.action.area.meets(&action.area))
            .find(|row| self.binding(rows, &row.action).overlaps(binding))
            .map(|row| row.action.clone())
    }
}

/// A request to bind one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindRequest {
    /// The action.
    pub action: ActionId,
    /// The binding asked for.
    pub binding: Binding,
}

/// A chord pressed: in which area, and the keys of the system it is pressed on.
#[derive(Clone, Copy, Debug)]
pub struct KeyPress<'a> {
    /// Where it is pressed.
    pub area: &'a AreaId,
    /// The chord.
    pub chord: &'a Chord,
    /// What the system keeps.
    pub keys: &'a PlatformKeys,
}

/// Why a binding cannot be pressed on a system: a key that keeps its meaning, or a combination the system keeps.
fn refusal(platform: &PlatformKeys, binding: &Binding) -> Option<Phrase> {
    for chord in binding.chords() {
        if chord.key.bindable() == Bindable::Kept {
            return Some(Phrase::new(key!("hotkeys-reserved")));
        }
        if let Some(why) = platform.refusal(chord) {
            return Some(Phrase::new(why));
        }
    }
    None
}

/// The refusal of an action no row declares.
fn no_such_action(action: &ActionId) -> Phrase {
    Phrase::new(key!("hotkeys-no-such-action")).with("action", Arg::Text(action.to_string()))
}
