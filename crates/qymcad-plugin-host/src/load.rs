//! Loading one plugin folder: the manifest, the component, the words, the icons and the help it brought; the
//! interfaces it imports against what it asked and what the person granted; its linker; its first start. The one job
//! owned here: a plugin is either loaded whole - linked with exactly the interfaces granted, started, its workbenches
//! made - or refused with the reason, and nothing between.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use qymcad_home::Refusal as FileRefusal;
use qymcad_icons::{SvgUse, check_svg};
use qymcad_notice::Notice;
use qymcad_phrase::{LanguageCode, PluginId};
use qymcad_tool::{CatalogueFile, CatalogueSource, IconFile, IconSource, Workbench};
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, HasSelf, Linker, ResourceType};
use wasmtime::{Engine, StoreContextMut};

use crate::adapt::{Contribution, WasmWorkbench};
use crate::bindings::{PluginPre, qymcad::plugin as wit_all};
use crate::ops::StepHandle;
use crate::slot::{PluginSlot, StartAsk};
use crate::state::{PluginState, Registration, Shelf};
use crate::view::ViewHandle;
use crate::wire::bench_code;
use crate::worker::StartFailed;
use crate::{
    Capability, ComponentDigest, Doors, Grants, MANIFEST_FILE, PluginLimits, PluginManifest, PluginRefusal,
    TYPE_INTERFACES,
};

/// A plugin loaded, with what it contributes.
pub(crate) struct Loaded {
    /// The plugin.
    pub(crate) slot: Arc<PluginSlot>,
    /// Its workbenches.
    pub(crate) benches: Vec<Arc<dyn Workbench>>,
    /// What of its registrations was refused, in words.
    pub(crate) refused: Vec<Notice>,
}

/// What loading a folder reads besides the folder.
pub(crate) struct LoadEnv<'a> {
    /// The engine.
    pub(crate) engine: &'a Engine,
    /// The person's grants.
    pub(crate) grants: &'a Grants,
    /// The caps of every plugin.
    pub(crate) limits: PluginLimits,
    /// The doors its calls end at.
    pub(crate) doors: &'a Doors,
    /// The plugins loaded before it.
    pub(crate) taken: &'a [PluginId],
}

/// The manifest of `folder`.
pub(crate) fn manifest_of(folder: &Path) -> Result<PluginManifest, PluginRefusal> {
    let path = folder.join(MANIFEST_FILE);
    if !path.is_file() {
        return Err(PluginRefusal::NoManifest);
    }
    let text =
        fs::read_to_string(&path).map_err(|error| PluginRefusal::File(FileRefusal::read_failed(&path, &error)))?;
    PluginManifest::read(&text).map_err(PluginRefusal::Manifest)
}

/// The files of `folder` with the extension `extension`, by their stem, in name order; none when it holds none.
fn files(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == extension))
        .collect();
    paths.sort();
    paths
}

fn stem(path: &Path) -> Option<&str> {
    path.file_stem().and_then(|stem| stem.to_str())
}

/// The catalogue of a plugin: `i18n/<lang>.ftl`, English required.
fn words_of(folder: &Path, plugin: &PluginId) -> Result<CatalogueSource, PluginRefusal> {
    let mut catalogue = CatalogueSource { plugin: plugin.clone(), files: Vec::new() };
    for path in files(&folder.join("i18n"), "ftl") {
        let Some(language) = stem(&path).and_then(LanguageCode::parse) else { continue };
        let text =
            fs::read_to_string(&path).map_err(|error| PluginRefusal::File(FileRefusal::read_failed(&path, &error)))?;
        catalogue.files.push(CatalogueFile { language, text });
    }
    if !catalogue.files.iter().any(|file| file.language == LanguageCode::english()) {
        return Err(PluginRefusal::NoEnglishWords);
    }
    Ok(catalogue)
}

/// The icons of a plugin that pass the program's check of an icon: `icons/<name>.svg`. An icon refused here is
/// not offered, and a registration naming it is refused with the name.
fn icons_of(folder: &Path, plugin: &PluginId) -> IconSource {
    let mut icons = IconSource { plugin: plugin.clone(), files: Vec::new() };
    for path in files(&folder.join("icons"), "svg") {
        let Some(name) = stem(&path).and_then(|name| qymcad_value::Code::new(name).ok()) else { continue };
        let Ok(svg) = fs::read(&path) else { continue };
        if check_svg(&svg, SvgUse::Icon).is_ok() {
            icons.files.push(IconFile { name, svg });
        }
    }
    icons
}

/// The codes of a plugin's help articles in English: `help/en/<code>.md`.
fn articles_of(folder: &Path) -> BTreeSet<String> {
    files(&folder.join("help").join("en"), "md").iter().filter_map(|path| stem(path).map(str::to_owned)).collect()
}

/// The plugin's own state, as every interface of it is served from.
fn us(state: &mut PluginState) -> &mut PluginState {
    state
}

/// A resource type of a capability's interface, defined without one function of the interface: what the linker holds
/// for a capability not granted, so a component whose exports only name the type (every hook is handed a
/// `doc-view`) still links, while a call of the interface finds nothing to link to.
fn type_only(linker: &mut Linker<PluginState>, capability: Capability) -> wasmtime::Result<()> {
    match capability {
        Capability::DocRead => {
            linker.instance(capability.interface())?.resource("doc-view", ResourceType::host::<ViewHandle>(), no_drop())
        }
        Capability::DocOps => {
            linker.instance(capability.interface())?.resource("step", ResourceType::host::<StepHandle>(), no_drop())
        }
        Capability::NetLocal => {
            let mut instance = linker.instance(capability.interface())?;
            instance.resource("listener", ResourceType::host::<wit_all::net_local::Listener>(), no_drop())?;
            instance.resource("exchange", ResourceType::host::<wit_all::net_local::Exchange>(), no_drop())
        }
        Capability::Ui | Capability::Net | Capability::Log | Capability::Words => Ok(()),
    }
}

/// The destructor of a resource type linked without its interface: no function of the interface hands out a handle
/// of it, so a handle the plugin drops is one the host lent and keeps.
fn no_drop() -> impl Fn(StoreContextMut<'_, PluginState>, u32) -> wasmtime::Result<()> + Send + Sync + 'static {
    |_store, _rep| Ok(())
}

/// The package of the interfaces of WASI, as an import names it.
const WASI: &str = "wasi:";

/// The linker of a plugin: the interfaces of types, WASI with no ambient authority, every interface it asked for and
/// the person granted, and of every other capability its resource types only.
fn linker_of(engine: &Engine, allowed: &BTreeSet<Capability>) -> wasmtime::Result<Linker<PluginState>> {
    let mut linker = Linker::<PluginState>::new(engine);
    wit_all::types::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
    wit_all::requests::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
    wit_all::ui_types::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
    wit_all::http_types::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    // The monotonic clock is the plugin's own: a sleep ends at the end of its call ([`crate::clock`]).
    linker.allow_shadowing(true);
    wasmtime_wasi::p2::bindings::clocks::monotonic_clock::add_to_linker::<PluginState, HasSelf<PluginState>>(
        &mut linker,
        us,
    )?;
    linker.allow_shadowing(false);
    for capability in Capability::ALL.into_iter().filter(|capability| !allowed.contains(capability)) {
        type_only(&mut linker, capability)?;
    }
    for capability in allowed {
        match capability {
            Capability::DocRead => {
                wit_all::doc_read::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::DocOps => {
                wit_all::doc_ops::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::Ui => {
                wit_all::ui::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::Net => {
                wit_all::net::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::NetLocal => {
                wit_all::net_local::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::Log => {
                wit_all::log::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
            Capability::Words => {
                wit_all::words::add_to_linker::<PluginState, HasSelf<PluginState>>(&mut linker, us)?;
            }
        }
    }
    Ok(linker)
}

/// Whether an import brings a function: an interface imported for its types only (the `doc-view` every hook is
/// handed) uses no capability.
fn calls(engine: &Engine, import: &ComponentItem) -> bool {
    match import {
        ComponentItem::ComponentInstance(instance) => {
            instance.exports(engine).any(|(_, item)| matches!(item.ty, ComponentItem::ComponentFunc(_)))
        }
        ComponentItem::ComponentFunc(_)
        | ComponentItem::CoreFunc(_)
        | ComponentItem::Module(_)
        | ComponentItem::Component(_)
        | ComponentItem::Type(_)
        | ComponentItem::Resource(_) => true,
    }
}

/// The capabilities `component` calls, or the refusal of an import outside the package.
fn imports_of(engine: &Engine, component: &Component) -> Result<BTreeSet<Capability>, PluginRefusal> {
    let mut capabilities = BTreeSet::new();
    let mut foreign = Vec::new();
    for (name, import) in component.component_type().imports(engine) {
        // The interfaces of WASI are linked for every plugin and grant nothing ([`crate::stdio`]); one the host does
        // not link fails the linking, as an interface of the package does.
        if TYPE_INTERFACES.contains(&name) || name.starts_with(WASI) {
            continue;
        }
        match Capability::of_interface(name) {
            Some(capability) => {
                if calls(engine, &import.ty) {
                    capabilities.insert(capability);
                }
            }
            None => foreign.push(name.to_owned()),
        }
    }
    if foreign.is_empty() { Ok(capabilities) } else { Err(PluginRefusal::ImportsForeign { imports: foreign }) }
}

/// Loads the plugin of `folder`.
pub(crate) fn load(folder: &Path, env: &LoadEnv<'_>) -> Result<Loaded, PluginRefusal> {
    let manifest = manifest_of(folder)?;
    if env.taken.contains(&manifest.id) {
        return Err(PluginRefusal::Twice { id: manifest.id });
    }
    let path = folder.join(&manifest.component);
    let bytes = fs::read(&path).map_err(|error| PluginRefusal::File(FileRefusal::read_failed(&path, &error)))?;
    let words = words_of(folder, &manifest.id)?;
    let icons = icons_of(folder, &manifest.id);
    let component = Component::from_binary(env.engine, &bytes).map_err(|_| PluginRefusal::NotAComponent)?;
    let imported = imports_of(env.engine, &component)?;
    let unasked: Vec<Capability> = imported.iter().copied().filter(|c| !manifest.asks_for(*c)).collect();
    if !unasked.is_empty() {
        return Err(PluginRefusal::ImportsUnasked { capabilities: unasked });
    }
    let granted = env.grants.of(&manifest.id, &ComponentDigest::of(&bytes));
    let allowed: BTreeSet<Capability> = manifest.asks.iter().copied().filter(|c| granted.holds(*c)).collect();
    let linker = linker_of(env.engine, &allowed).map_err(|_| PluginRefusal::NotAComponent)?;
    let Ok(pre) = linker.instantiate_pre(&component) else {
        let capabilities: Vec<Capability> = imported.difference(&allowed).copied().collect();
        return Err(if capabilities.is_empty() {
            PluginRefusal::ImportsMismatched
        } else {
            PluginRefusal::NotGranted { capabilities }
        });
    };
    let pre = PluginPre::new(pre).map_err(|_| PluginRefusal::MissingExports)?;
    let shelf = Arc::new(Shelf {
        icons: icons.files.iter().map(|icon| icon.name.as_str().to_owned()).collect(),
        articles: articles_of(folder),
        manifest,
        granted,
        linked: allowed,
    });
    let ask = StartAsk { shelf, doors: env.doors.clone(), limits: env.limits, engine: env.engine, pre };
    let started = PluginSlot::start(ask).map_err(|failed| match failed {
        StartFailed::Fault(fault) => PluginRefusal::StartFaulted(fault),
        StartFailed::Refused(said) => PluginRefusal::StartRefused { said },
    })?;
    let slot = Arc::new(started.slot);
    let mut found = started.found;
    let refused = std::mem::take(&mut found.refused);
    let benches = benches_of(&slot, found, Gifts { words, icons });
    Ok(Loaded { slot, benches, refused })
}

/// What a plugin brings for every workbench it has: given by its first workbench only.
struct Gifts {
    words: CatalogueSource,
    icons: IconSource,
}

/// The workbenches of a plugin, each with what its start registered for it.
fn benches_of(slot: &Arc<PluginSlot>, found: Registration, gifts: Gifts) -> Vec<Arc<dyn Workbench>> {
    let plugin = slot.shelf().manifest.id.clone();
    let mut gifts = Some(gifts);
    let mut benches: Vec<Arc<dyn Workbench>> = Vec::new();
    for decl in found.benches {
        let Some(code) = bench_code(&plugin, &decl.id).map(str::to_owned) else { continue };
        let given = gifts.take();
        let contribution = Contribution {
            commands: found.commands.iter().filter(|row| row.id.bench == decl.id).cloned().collect(),
            tools: found.tools.iter().filter(|tool| tool.spec.id.bench == decl.id).cloned().collect(),
            panels: found
                .panels
                .iter()
                .filter(|panel| panel.bench == decl.id)
                .map(|panel| panel.item.clone())
                .collect(),
            cards: found.cards.iter().filter(|card| card.bench == decl.id).map(|card| card.item.clone()).collect(),
            words: given.as_ref().map(|gifts| gifts.words.clone()),
            icons: given.map(|gifts| gifts.icons),
        };
        benches.push(Arc::new(WasmWorkbench::new(Arc::clone(slot), decl, code, contribution)));
    }
    benches
}
