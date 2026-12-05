//! The one owner of the settings files and the one door that changes a setting.
//!
//! The store reads `settings.ron` and `machine.ron` once, judges every number by its row, and writes the file again
//! after every change that changed something. Every change - from the window, a menu, a profile import, a reset -
//! goes through [`SettingsStore::apply`] or [`SettingsStore::reset`], and the answer lists the [`Effect`]s the program
//! must perform. Reported behaviour: the settings window set the language directly besides the door that applied
//! settings at start, so the help kept the old language; the menu cleared the recent files by hand.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{Home, Refusal, write_atomically};
use qymcad_phrase::{Arg, Key, Phrase, Said, key};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::field::FieldId;
use crate::machine::{LastAsked, MachineState, RecentGone, RecentOpen};
use crate::page::PageId;
use crate::rows::{RowKind, SettingRow, own_rows};
use crate::value::{ChangeRefused, Effect, Held, SettingValue, effects_of, read, workbench_stored, write};
use crate::{Settings, WorkbenchField};

/// The most bytes a settings profile may hold before it is read. A whole record with a full set of changed keys and
/// panel places is a few kilobytes; a megabyte leaves room and refuses a stray archive picked by mistake.
const PROFILE_MAX_BYTES: u64 = 1024 * 1024;

/// A value of a workbench's field as it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchValue {
    /// The field.
    pub field: WorkbenchField,
    /// Its value: set by the person, or the row's factory value.
    pub value: SettingValue,
}

/// A change of one setting.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsChange {
    /// The setting.
    pub field: FieldId,
    /// Its new value.
    pub value: SettingValue,
}

/// Whether a change reached the disk.
#[derive(Clone, Debug, PartialEq)]
pub enum Saved {
    /// The file was written.
    Written,
    /// Nothing changed, so nothing was written.
    Unchanged,
    /// The change holds in this run, but the file could not be written; the words say why.
    NotWritten(Refusal),
}

/// What a change did.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// What the program must perform, sorted, each once.
    pub effects: Vec<Effect>,
    /// Whether the files were written.
    pub saved: Saved,
    /// Values of an imported profile that were out of their range and took their factory value.
    pub notes: Vec<Phrase>,
}

/// A store just opened, and what the person should be told about the files it read.
#[derive(Debug)]
pub struct Opened {
    /// The store.
    pub store: SettingsStore,
    /// Files that did not read, values that were out of range: each said once, at start.
    pub notes: Vec<Phrase>,
}

/// The settings of a run, the machine state, and the rows that judge them.
#[derive(Clone, Debug)]
pub struct SettingsStore {
    home: Home,
    settings: Settings,
    machine: MachineState,
    rows: Vec<SettingRow>,
}

impl SettingsStore {
    /// Read the settings and the machine state of `home`. At the first start after an update - no settings file, the
    /// released program's `app.ron` in this folder ([`Home::released_settings_file`]) - the released settings are
    /// carried over once and written as this program's files ([`crate::carried_from_released`]). A missing file is the
    /// factory record; a file that does not read is put aside beside itself (`settings.ron.broken`) so the next write
    /// does not destroy it, and the factory record is used; a number out of its range takes its factory value. Each of
    /// these is a note.
    #[must_use]
    pub fn open(home: Home) -> Opened {
        let mut notes = Vec::new();
        if let Some(carried) = carried_once(&home) {
            notes.push(Phrase::new(key!("settings-carried-from-released")));
            let _settings = save(&home.settings_file(), &carried.settings);
            let _machine = save(&home.machine_file(), &carried.machine);
        }
        let mut settings: Settings = read_record(&home.settings_file(), &mut notes);
        let machine: MachineState = read_record(&home.machine_file(), &mut notes);
        let rows = own_rows();
        notes.extend(check(&mut settings, &rows));
        Opened { store: SettingsStore { home, settings, machine, rows }, notes }
    }

    /// The settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The machine state.
    #[must_use]
    pub fn machine(&self) -> &MachineState {
        &self.machine
    }

    /// Every row: the program's own, then the workbenches' in the order they registered.
    #[must_use]
    pub fn rows(&self) -> &[SettingRow] {
        &self.rows
    }

    /// The settings file, for the window's line that names it.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        self.home.settings_file()
    }

    /// The value of a setting as the window shows it: a workbench's field its record does not hold reads as the
    /// factory value its row declares.
    #[must_use]
    pub fn value(&self, field: &FieldId) -> SettingValue {
        let stored = read(&self.settings, &self.machine, field);
        if stored != SettingValue::Workbench(ron::Value::Unit) {
            return stored;
        }
        let factory = self.rows.iter().find(|row| &row.field == field).and_then(|row| row.factory.clone());
        factory.unwrap_or(stored)
    }

    /// THE VALUES OF THE WORKBENCHES' FIELDS, every row a workbench registered with the value it holds now, its
    /// factory value while the person has not set it: what the tools and the workbenches read of their settings (the
    /// length a fresh extrusion starts with, whether the sketch hides after the first operation), in the order the
    /// rows registered.
    #[must_use]
    pub fn workbench_values(&self) -> Vec<WorkbenchValue> {
        self.rows
            .iter()
            .filter_map(|row| {
                let FieldId::Workbench { bench, name } = &row.field else { return None };
                let value = self.value(&row.field);
                Some(WorkbenchValue { field: WorkbenchField { bench: bench.clone(), name: name.clone() }, value })
            })
            .collect()
    }

    /// Take back the rows of the workbench `bench` (an add-on switched off) - its section and the ticks of its panels:
    /// its page leaves the window, its records stay in the file, so switching it on again finds what the person set.
    pub fn withdraw(&mut self, bench: &crate::WorkbenchCode) {
        self.rows.retain(|row| {
            row.section != crate::SectionId::Workbench(bench.clone())
                && row.field != FieldId::AddOnPlaces(bench.clone())
        });
    }

    /// Add a workbench's rows (a row of a field already registered replaces it). A stored value out of a new row's
    /// range is dropped, so the workbench reads its factory value; the notes say which.
    pub fn register(&mut self, rows: Vec<SettingRow>) -> Vec<Phrase> {
        for row in &rows {
            self.rows.retain(|known| known.field != row.field);
        }
        let notes = check(&mut self.settings, &rows);
        self.rows.extend(rows);
        notes
    }

    /// Change one setting. The value is judged by the field's row; a refused value changes nothing. A value equal to
    /// the present one changes nothing and writes nothing.
    ///
    /// # Errors
    ///
    /// The refusal of the value: out of range, an unknown choice, a value of another kind, a field with no row.
    pub fn apply(&mut self, change: SettingsChange) -> Result<Applied, ChangeRefused> {
        let row = self.rows.iter().find(|row| row.field == change.field).cloned().ok_or(ChangeRefused::NoSuchRow)?;
        let mut settings = self.settings.clone();
        let mut machine = self.machine.clone();
        let mut value = change.value;
        let notes =
            if let SettingValue::Profile(profile) = &mut value { check(profile, &self.rows) } else { Vec::new() };
        write(&mut Held { settings: &mut settings, machine: &mut machine }, &row, value)?;
        let effects = if change.field == FieldId::Profile {
            self.differences(&settings, &machine)
        } else if read(&self.settings, &self.machine, &change.field) == read(&settings, &machine, &change.field) {
            Vec::new()
        } else {
            effects_of(&change.field)
        };
        Ok(self.commit(settings, machine, Commit { effects, notes }))
    }

    /// Put the rows of a page back to their factory values, row by row: a page gathers rows of several records (the
    /// engine of the view stands under "System"), so a reset of the page touches those rows and no other field of
    /// their records. A workbench's field is dropped from its record, so the workbench reads its factory value. The
    /// update check takes the time of the last check with it. The buttons of the bars are put back per workbench by
    /// their own button, not by the reset of the panels page, and the profile is no value to put back.
    pub fn reset_page(&mut self, page: &PageId) -> Applied {
        let mut settings = self.settings.clone();
        let mut machine = self.machine.clone();
        let factory = Settings::default();
        let factory_machine = MachineState::default();
        for row in self.rows.iter().filter(|row| row.place.page == *page) {
            if matches!(row.field, FieldId::Profile | FieldId::BarSets) {
                continue;
            }
            if let FieldId::Workbench { bench, name } = &row.field {
                if let Some(ron::Value::Map(map)) = settings.workbenches.get_mut(bench) {
                    map.remove(&ron::Value::String(name.clone()));
                }
                continue;
            }
            let back = read(&factory, &factory_machine, &row.field);
            // The factory value of a field is in its own range, so this write is taken.
            let _ = write(&mut Held { settings: &mut settings, machine: &mut machine }, row, back);
            if row.field == FieldId::UpdateEvery {
                machine.update_last_asked = LastAsked::Never;
            }
        }
        let effects = self.differences(&settings, &machine);
        self.commit(settings, machine, Commit { effects, notes: Vec::new() })
    }

    /// Change what the machine remembers (the graphics step, the time of the update check, the recent files) and
    /// write it.
    pub fn remember(&mut self, change: impl FnOnce(&mut MachineState)) -> Saved {
        let before = self.machine.clone();
        change(&mut self.machine);
        let limit = usize::try_from(self.settings.general.recent_limit.0).unwrap_or(usize::MAX);
        self.machine.recent.limit(limit);
        if self.machine == before {
            return Saved::Unchanged;
        }
        save(&self.home.machine_file(), &self.machine)
    }

    /// REMEMBER A FILE THE PERSON OPENED OR SAVED: first among the recent files, once, the list cut to the setting's
    /// length. One door for "opened" and "remembered": spread over the places a file is opened, one would be forgotten.
    pub fn remember_opened(&mut self, path: &Path) -> Saved {
        let limit = usize::try_from(self.settings.general.recent_limit.0).unwrap_or(usize::MAX);
        self.remember(|machine| machine.recent.opened(path, limit))
    }

    /// A FILE OF THE RECENT LIST ASKED FOR: there, it is answered to be opened; gone from the disk, it leaves the list
    /// and the answer says so.
    pub fn open_recent(&mut self, path: &Path) -> RecentOpen {
        if path.is_file() {
            return RecentOpen::There(path.to_path_buf());
        }
        let _saved = self.remember(|machine| machine.recent.forget(path));
        RecentOpen::Gone(RecentGone { path: path.to_path_buf() })
    }

    /// Write the settings, without the machine state, to a profile file.
    ///
    /// # Errors
    ///
    /// A refusal when the file cannot be written.
    pub fn export_profile(&self, path: &Path) -> Result<(), Refusal> {
        match save(path, &self.settings) {
            Saved::Written | Saved::Unchanged => Ok(()),
            Saved::NotWritten(refusal) => Err(refusal),
        }
    }

    /// Read a profile file and take it whole through [`SettingsStore::apply`]; a file that does not read changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// A refusal when the file cannot be read, is too large, or is not a settings record.
    pub fn import_profile(&mut self, path: &Path) -> Result<Applied, Refusal> {
        let size = fs::metadata(path).map_err(|error| Refusal::read_failed(path, &error))?.len();
        if size > PROFILE_MAX_BYTES {
            return Err(Refusal::at(said_path(key!("settings-profile-too-big"), path), path));
        }
        let text = fs::read_to_string(path).map_err(|error| Refusal::read_failed(path, &error))?;
        let profile: Settings =
            ron::from_str(&text).map_err(|_| Refusal::at(said_path(key!("settings-profile-broken"), path), path))?;
        self.apply(SettingsChange { field: FieldId::Profile, value: SettingValue::Profile(Box::new(profile)) })
            .map_err(|refused| Refusal::at(refused.phrase(), path))
    }

    /// Every effect of the fields that differ between the store's values and `settings` / `machine`.
    fn differences(&self, settings: &Settings, machine: &MachineState) -> Vec<Effect> {
        let mut effects: Vec<Effect> = self
            .rows
            .iter()
            .filter(|row| row.field != FieldId::Profile)
            .filter(|row| read(&self.settings, &self.machine, &row.field) != read(settings, machine, &row.field))
            .flat_map(|row| effects_of(&row.field))
            .collect();
        let benches = self.settings.workbenches.keys().chain(settings.workbenches.keys());
        for bench in benches {
            if self.settings.workbenches.get(bench) != settings.workbenches.get(bench) {
                effects.push(Effect::Workbench(bench.clone()));
            }
        }
        effects.sort();
        effects.dedup();
        effects
    }

    /// Take the new records and write what changed.
    fn commit(&mut self, settings: Settings, mut machine: MachineState, commit: Commit) -> Applied {
        // The list is cut to the limit BEFORE it is compared with what the file holds: a lower limit is a change of
        // the machine's file. Reported behaviour: the list was cut in memory only, and the next start brought the
        // files cut away back.
        let limit = usize::try_from(settings.general.recent_limit.0).unwrap_or(usize::MAX);
        machine.recent.limit(limit);
        let settings_changed = settings != self.settings;
        let machine_changed = machine != self.machine;
        self.settings = settings;
        self.machine = machine;
        let mut saved = Saved::Unchanged;
        if settings_changed {
            saved = save(&self.home.settings_file(), &self.settings);
        }
        if machine_changed {
            let machine_saved = save(&self.home.machine_file(), &self.machine);
            if matches!(saved, Saved::Unchanged | Saved::Written) {
                saved = machine_saved;
            }
        }
        let mut effects = commit.effects;
        effects.sort();
        effects.dedup();
        Applied { effects, saved, notes: commit.notes }
    }
}

/// What a commit carries besides the records.
struct Commit {
    effects: Vec<Effect>,
    notes: Vec<Phrase>,
}

/// A record from its file: the factory record when the file is missing; when it does not read, the factory record and
/// a note, the file put aside.
fn read_record<T: DeserializeOwned + Default>(path: &Path, notes: &mut Vec<Phrase>) -> T {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return T::default(),
        Err(error) => {
            notes.push(Refusal::read_failed(path, &error).phrase);
            return T::default();
        }
    };
    if let Ok(record) = ron::from_str::<T>(&text) {
        return record;
    }
    let aside = path.with_extension("ron.broken");
    let key =
        if fs::rename(path, &aside).is_ok() { key!("settings-file-put-aside") } else { key!("settings-file-broken") };
    notes.push(said_path(key, path).with("aside", Arg::path(&aside)));
    T::default()
}

/// Write a record to its file.
fn save<T: Serialize>(path: &Path, record: &T) -> Saved {
    let Ok(text) = ron::ser::to_string_pretty(record, ron::ser::PrettyConfig::default()) else {
        return Saved::NotWritten(Refusal::at(said_path(key!("settings-not-written"), path), path));
    };
    match write_atomically(path, text.as_bytes()) {
        Ok(()) => Saved::Written,
        Err(refusal) => Saved::NotWritten(refusal),
    }
}

/// Judge every number of `settings` that `rows` declare; a number out of its range takes its factory value. A value of
/// a workbench's field its row refuses (a number out of range, a code of no choice, a value of another kind) is
/// dropped from its record, so the workbench reads its factory value.
fn check(settings: &mut Settings, rows: &[SettingRow]) -> Vec<Phrase> {
    let factory = Settings::default();
    let machine = MachineState::default();
    let mut scratch = MachineState::default();
    let mut notes = Vec::new();
    for row in rows {
        if let FieldId::Workbench { bench, name } = &row.field {
            if workbench_holds(settings, row) {
                continue;
            }
            if let Some(ron::Value::Map(map)) = settings.workbenches.get_mut(bench) {
                map.remove(&ron::Value::String(name.clone()));
            }
        } else {
            let RowKind::Number(range) = &row.kind else { continue };
            let SettingValue::Number(number) = read(settings, &machine, &row.field) else { continue };
            if range.spec.judge(number).is_ok() {
                continue;
            }
            let back = read(&factory, &machine, &row.field);
            // The factory value of a field is in its own range, so this write is taken; were it refused, the field
            // would keep the stored number and the note below would still say it.
            let _ = write(&mut Held { settings: &mut *settings, machine: &mut scratch }, row, back);
        }
        notes.push(
            Phrase::new(key!("settings-value-reset")).with("setting", Arg::Phrase(Box::new(Phrase::new(row.label)))),
        );
    }
    notes
}

/// Whether the record of a workbench holds a value of the field of `row` its row takes, or nothing: a panel's own
/// value is the workbench's to read and is not judged here.
fn workbench_holds(settings: &Settings, row: &SettingRow) -> bool {
    let stored = read(settings, &MachineState::default(), &row.field);
    stored == SettingValue::Workbench(ron::Value::Unit)
        || matches!(row.kind, RowKind::Panel)
        || workbench_stored(row, stored).is_ok()
}

/// A phrase with the path as the person's text.
fn said_path(key: Key, path: &Path) -> Phrase {
    Phrase::new(key).with("path", Arg::path(path))
}

/// The released program's settings, when this program has no settings file yet and the released file reads.
fn carried_once(home: &Home) -> Option<crate::Carried> {
    if home.settings_file().exists() {
        return None;
    }
    fs::read_to_string(home.released_settings_file()).ok().and_then(|text| crate::carried_from_released(&text))
}
