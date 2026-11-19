//! The plugin host: every plugin found in the person's plugin folder and the folders given, loaded or refused, and
//! the workbenches of those loaded. The one job owned here: [`PluginHost::load`] is the one place a plugin enters the
//! program, and [`PluginHost::benches`] the one list the program adds to its own workbenches before the registry is
//! built, so nothing downstream knows which workbench is a plugin's.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_doc::DocRev;
use qymcad_home::{Folder, Home};
use qymcad_notice::Notice;
use qymcad_phrase::{PluginId, Said};
use qymcad_tool::{ArticleRef, ArticleShelf, Workbench};

use crate::bindings::wit_lifecycle;
use crate::engine::Ticked;
use crate::load::{LoadEnv, load, manifest_of};
use crate::slot::PluginSlot;
use crate::state::Following;
use crate::worker::CallWork;
use crate::{
    Capability, Doors, EngineRefusal, Grants, PluginArrived, PluginHealth, PluginLimits, PluginRefusal, PluginVersion,
};

/// The folder of plugins under the program's folder of this person: each folder in it is one plugin.
pub const PLUGIN_FOLDER: &str = "plugins";

/// The folder of the person's plugins.
#[must_use]
pub fn plugin_folder(home: &Home) -> PathBuf {
    home.folder(Folder::Data).join(PLUGIN_FOLDER)
}

/// What loading the plugins reads.
pub struct LoadAsk<'a> {
    /// The folders to look in, each holding one folder per plugin: the person's ([`plugin_folder`]) and any given.
    pub folders: Vec<PathBuf>,
    /// The person's grants.
    pub grants: &'a Grants,
    /// The caps of every plugin's store.
    pub limits: PluginLimits,
    /// The doors their calls end at.
    pub doors: Doors,
}

/// Where a plugin found stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Standing {
    /// It is loaded.
    Loaded {
        /// What it asked for.
        asks: Vec<Capability>,
        /// What of that the person granted: what is linked.
        granted: Vec<Capability>,
        /// Its registrations that were refused, in words.
        refused: Vec<Notice>,
    },
    /// It was not loaded, and why.
    Refused(PluginRefusal),
}

/// A plugin found, as the plugins section of the settings lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginRow {
    /// Its folder.
    pub folder: PathBuf,
    /// Its id, when its manifest reads.
    pub plugin: Option<PluginId>,
    /// Its version, when its manifest reads.
    pub version: Option<PluginVersion>,
    /// Where it stands.
    pub standing: Standing,
}

/// Something a plugin said, or its fault, for the board.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginSaid {
    /// The plugin.
    pub plugin: PluginId,
    /// What.
    pub notice: Notice,
}

/// A loaded plugin.
struct Held {
    slot: Arc<PluginSlot>,
    benches: Vec<Arc<dyn Workbench>>,
}

/// Every plugin found, loaded or refused.
pub struct PluginHost {
    held: Vec<Held>,
    rows: Vec<PluginRow>,
    // Dropped last: the plugins hold the engine, and the ticker stops with the host.
    _ticked: Ticked,
}

/// The plugin folders of `folders`, in name order within each; a folder that does not exist holds none.
fn plugin_dirs(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in folders {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        let mut dirs: Vec<PathBuf> =
            entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
        dirs.sort();
        found.extend(dirs);
    }
    found
}

impl PluginHost {
    /// Every plugin of `ask.folders`, loaded with exactly the interfaces the person granted, or refused with the
    /// reason; a plugin refused is listed, never a crash.
    ///
    /// # Errors
    ///
    /// [`EngineRefusal`] when the engine or its ticker cannot be made on this machine: no plugin runs then.
    pub fn load(ask: &LoadAsk<'_>) -> Result<PluginHost, EngineRefusal> {
        let ticked = Ticked::start()?;
        let mut held = Vec::new();
        let mut rows = Vec::new();
        let mut taken: Vec<PluginId> = Vec::new();
        for folder in plugin_dirs(&ask.folders) {
            let env = LoadEnv {
                engine: ticked.engine(),
                grants: ask.grants,
                limits: ask.limits,
                doors: &ask.doors,
                taken: &taken,
            };
            let manifest = manifest_of(&folder).ok();
            let row = |standing| PluginRow {
                folder: folder.clone(),
                plugin: manifest.as_ref().map(|m| m.id.clone()),
                version: manifest.as_ref().map(|m| m.version),
                standing,
            };
            match load(&folder, &env) {
                Ok(loaded) => {
                    let shelf = loaded.slot.shelf();
                    let asks = shelf.manifest.asks.clone();
                    let granted = asks.iter().copied().filter(|c| shelf.linked.contains(c)).collect();
                    taken.push(shelf.manifest.id.clone());
                    rows.push(row(Standing::Loaded { asks, granted, refused: loaded.refused }));
                    held.push(Held { slot: loaded.slot, benches: loaded.benches });
                }
                Err(refusal) => rows.push(row(Standing::Refused(refusal))),
            }
        }
        Ok(PluginHost { held, rows, _ticked: ticked })
    }

    /// The workbenches of every plugin loaded, for the program to add to its own before the registry is built.
    #[must_use]
    pub fn benches(&self) -> Vec<Arc<dyn Workbench>> {
        self.held.iter().flat_map(|held| held.benches.iter().cloned()).collect()
    }

    /// Every plugin found, as the settings list them.
    #[must_use]
    pub fn rows(&self) -> &[PluginRow] {
        &self.rows
    }

    /// Where a loaded plugin stands; `None` for a plugin not loaded.
    #[must_use]
    pub fn health(&self, plugin: &PluginId) -> Option<PluginHealth> {
        self.slot(plugin).map(PluginSlot::health)
    }

    fn slot(&self, plugin: &PluginId) -> Option<&PluginSlot> {
        self.held.iter().map(|held| held.slot.as_ref()).find(|slot| slot.shelf().manifest.id == *plugin)
    }

    /// What the plugins and their faults said since the last time this was asked: each said once.
    #[must_use]
    pub fn take_said(&self) -> Vec<PluginSaid> {
        self.held
            .iter()
            .flat_map(|held| {
                let plugin = held.slot.shelf().manifest.id.clone();
                held.slot.take_said().into_iter().map(move |notice| PluginSaid { plugin: plugin.clone(), notice })
            })
            .collect()
    }

    /// The late answers of the plugins since the last time this was asked, each told once: an answer that came after
    /// the frame stopped waiting for it ([`PluginArrived`]). The program asks once a frame; on a
    /// [`crate::Arrival::Refresh`] it refreshes the tool in hand and redraws what the plugins' workbenches show, whose next
    /// call of the same input then answers at once; on [`crate::Arrival::Asks`] it carries the asks out.
    #[must_use]
    pub fn take_arrived(&self) -> Vec<PluginArrived> {
        self.held
            .iter()
            .flat_map(|held| {
                let plugin = held.slot.shelf().manifest.id.clone();
                held.slot.take_arrived().into_iter().map(move |arrived| PluginArrived {
                    plugin: plugin.clone(),
                    ticket: arrived.ticket,
                    brings: arrived.brings,
                })
            })
            .collect()
    }

    /// The head moved to `rev`: every plugin that asked to follow it is woken, on its own worker, the wakes of moves
    /// the worker has not reached yet merged into one at the last head; nothing waits for
    /// the wake, so this may be called from inside a door a plugin's call reached. A wake that fails is a fault of
    /// that plugin, said by its worker.
    pub fn document_changed(&self, rev: DocRev) {
        for held in &self.held {
            held.slot.wake(rev.number(), wake_work);
        }
    }
}

/// The work of a wake telling the head of revision `rev`: called only for a plugin that asked to follow the head.
fn wake_work(rev: u64) -> Box<CallWork<()>> {
    Box::new(move |plugin, store| {
        if store.data().following == Following::On {
            let reason = wit_lifecycle::WakeReason::DocumentChanged(rev);
            plugin.qymcad_plugin_lifecycle().call_wake(&mut *store, reason)?;
        }
        Ok(Ok(()))
    })
}

/// The help articles of the plugins loaded, in English: what the registry checks a plugin's article against.
impl ArticleShelf for PluginHost {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(_) => false,
            ArticleRef::Plugin(own) => {
                self.slot(&own.plugin).is_some_and(|slot| slot.shelf().articles.contains(own.path.as_str()))
            }
        }
    }
}

impl Said for EngineRefusal {
    fn phrase(&self) -> qymcad_phrase::Phrase {
        match self {
            EngineRefusal::NoEngine => qymcad_phrase::Phrase::new(qymcad_phrase::key!("plugin-no-engine")),
            EngineRefusal::NoTicker(refused) => refused.phrase(),
        }
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        match self {
            EngineRefusal::NoEngine | EngineRefusal::NoTicker(_) => qymcad_phrase::Tone::Error,
        }
    }
}
