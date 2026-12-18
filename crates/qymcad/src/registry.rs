//! THE WORKBENCHES OF THE PROGRAM: the list of the built-in ones - the only place the workbench crates are named -
//! the plugins' beside them, and the registry built from both through the tool crate's one door
//! ([`Registry::build`]). The shelves the registry checks articles and words against are adapters over the help index,
//! the plugins and the catalogue.
//!
//! A plugin whose contribution breaks the registry does not take the program down: the registry is built again from
//! the built-in workbenches alone, and what the plugins broke is said.

use std::sync::Arc;

use qymcad_assembly::AssemblyBench;
use qymcad_help::HelpIndex;
use qymcad_machining::MachiningBench;
use qymcad_notice::Notice;
use qymcad_part::PartBench;
use qymcad_phrase::{MessageKey, Tone};
use qymcad_plugin_host::PluginHost;
use qymcad_settings::{AddOnStates, SettingsStore};
use qymcad_sketch::SketchBench;
use qymcad_tool::{
    ArticleRef, ArticleShelf, BuiltinHelp, ChoiceKey, Code, Lit, ModeIs, ModeKey, Registry, Remember, Remembered,
    SettingRef, Shelves, ToolId, ToolSettings, ToolSpec, WordsOf, Workbench, WorkbenchId,
};
use qymcad_words::{Catalogue, FtlFile, LanguageSource, Words};

use crate::program::World;
use crate::start::StartFailure;

/// THE BUILT-IN WORKBENCHES, in the order the registry asks them which is worked in: an open sketch is the Sketch's
/// before the kind of the component decides between the Part and the Assembly; the Machining, an add-on, is worked in
/// only when chosen.
///
/// # Errors
/// The first workbench that refused to be made; a sound build never meets one.
pub(crate) fn built_in() -> Result<Vec<Arc<dyn Workbench>>, StartFailure> {
    let sketch = SketchBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    let part = PartBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    let assembly = AssemblyBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    let machining = MachiningBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    Ok(vec![Arc::new(sketch), Arc::new(part), Arc::new(assembly), Arc::new(machining)])
}

/// Where the workbenches of a registry come from.
#[derive(Clone, Copy)]
pub(crate) struct Benches<'a> {
    /// The built-in ones, made once for a run of the program ([`built_in`]): what one keeps of its own - the texts of
    /// the window "Libraries" not written yet - outlives a registry built again.
    pub(crate) own: &'a [Arc<dyn Workbench>],
    /// The plugins, when their engine started.
    pub(crate) plugins: Option<&'a PluginHost>,
}

/// THE REGISTRY of the built-in workbenches and the plugins', the add-ons as `switches` hold them. What could not be
/// registered is added to `said`.
///
/// # Errors
/// What the built-in workbenches alone could not register: a fault of the build, said in words.
pub(crate) fn build(
    benches: Benches<'_>,
    switches: &AddOnStates,
    words: &Words,
    help: &HelpIndex,
    said: &mut Vec<Notice>,
) -> Result<Registry, StartFailure> {
    let Benches { own, plugins } = benches;
    let articles = Articles { help, plugins };
    let holds = |key: &qymcad_phrase::Key| words.catalogue().holds_english(key);
    let shelf = WordsOf { holds: &holds };
    let shelves = Shelves { articles: &articles, words: &shelf };
    let mut all = own.to_vec();
    if let Some(host) = plugins {
        all.extend(host.benches());
    }
    if all.len() > own.len() {
        match Registry::build(&all, switches, &shelves) {
            Ok(registry) => return Ok(registry),
            Err(errors) => said.extend(errors.iter().map(|error| Notice::of(error))),
        }
    }
    Registry::build(own, switches, &shelves).map_err(|errors| StartFailure::Registry { errors })
}

/// The name a plugin's catalogue of one language is read under.
const PLUGIN_WORDS_FILE: &str = "plugin.ftl";

/// THE CATALOGUE of the program with the words every plugin registered, each under its plugin.
pub(crate) fn catalogue_with_plugins(registry: &Registry) -> Catalogue {
    registry.words().iter().fold(Catalogue::embedded(), |catalogue, source| {
        let sources = source
            .files
            .iter()
            .map(|file| LanguageSource {
                folder: file.language.as_str().to_owned(),
                files: vec![FtlFile { name: PLUGIN_WORDS_FILE.to_owned(), bytes: file.text.clone().into_bytes() }],
            })
            .collect();
        catalogue.with_plugin(source.plugin.clone(), sources)
    })
}

/// THE ADD-ONS WHOSE PANELS STAND APART: built into the program, on, and declaring panels. Their panels are ticked and
/// kept on their own page; a plugin's panels stay with the program's. One rule for the row of the panels, the keeping
/// of the layout and the list of the menu of the panels.
pub(crate) fn with_own_places(registry: &Registry) -> Vec<WorkbenchId> {
    registry
        .add_ons()
        .iter()
        .filter(|row| row.lit == Lit::On && matches!(row.head.name, MessageKey::Builtin(_)))
        .filter(|row| registry.panels().iter().any(|panel| panel.bench == row.id))
        .map(|row| row.id.clone())
        .collect()
}

/// THE SETTINGS ROWS OF THE WORKBENCHES THAT ARE ON registered with the store - their sections, and the ticks of the
/// panels of each add-on on its page - the rows of an add-on switched off taken back: one door for the start and for
/// an add-on switched. A stored value a new row refuses is said.
pub(crate) fn settings_rows(store: &mut SettingsStore, registry: &Registry) -> Vec<Notice> {
    for row in registry.add_ons().iter().filter(|row| row.lit == Lit::Off) {
        store.withdraw(row.id.settings_code());
    }
    let mut said = Vec::new();
    for add_on in with_own_places(registry) {
        let places = qymcad_settings::add_on_places_row(add_on.settings_code().clone());
        said.extend(store.register(vec![places]).into_iter().map(|phrase| Notice { tone: Tone::Warning, phrase }));
    }
    for section in registry.settings() {
        let notes = store.register(section.item.rows.clone());
        said.extend(notes.into_iter().map(|phrase| Notice { tone: Tone::Warning, phrase }));
    }
    said
}

/// The values the workbenches' settings rows hold, as the tools and the workbenches read them.
pub(crate) fn tool_defaults(store: &SettingsStore, registry: &Registry) -> ToolSettings {
    let mut settings = ToolSettings {
        snap: store.settings().snap,
        numbers: store.settings().general.numbers,
        ..ToolSettings::default()
    };
    for held in store.workbench_values() {
        let bench = registry.benches().map(|bench| bench.id()).find(|id| *id.settings_code() == held.field.bench);
        if let (Some(bench), Ok(name)) = (bench, Code::new(&held.field.name)) {
            let _replaced = settings.values.insert(SettingRef { bench, name }, held.value);
        }
    }
    let tools = registry.tools();
    let applied = tools.iter().map(|tool| tool.spec()).filter(|spec| keeps_applied(spec));
    for tool in applied.map(|spec| &spec.id) {
        if let Some(held) = store.machine().tool_choices.get(&kept_key(tool)) {
            let modes = held
                .iter()
                .filter_map(|(group, choice)| {
                    Some(ModeIs { group: ModeKey::new(group).ok()?, choice: ChoiceKey::new(choice).ok()? })
                })
                .collect();
            let kept = Remembered { tool: tool.clone(), modes, switches: Vec::new(), fields: Vec::new() };
            let _replaced = settings.kept.insert(tool.clone(), kept);
        }
    }
    settings
}

/// Whether the choices of the tool of `spec` are kept from one run of the program to the next.
fn keeps_applied(spec: &ToolSpec) -> bool {
    spec.remembers == Remember::AppliedModes
}

/// What the choices of `tool` are kept under in the state of the machine: `machining.machine`.
fn kept_key(tool: &ToolId) -> String {
    format!("{}.{}", tool.bench.settings_code().as_str(), tool.tool.as_str())
}

/// WHAT ENTER CHOSE IN A TOOL WHOSE CHOICES ARE KEPT BETWEEN RUNS written into the state of the machine, so the next
/// run starts on it ([`tool_defaults`] reads it back); nothing for any other tool.
pub(crate) fn keep_applied(world: &mut World, remembered: &Remembered) {
    let applied = world.registry.tools().get(&remembered.tool).is_some_and(|tool| keeps_applied(tool.spec()));
    if applied {
        let choices =
            remembered.modes.iter().map(|is| (is.group.as_str().to_owned(), is.choice.as_str().to_owned())).collect();
        let _saved = world.store.remember(|machine| {
            let _before = machine.tool_choices.insert(kept_key(&remembered.tool), choices);
        });
    }
}

/// The articles the registry checks a command's help against: the program's own and the plugins'.
struct Articles<'a> {
    help: &'a HelpIndex,
    plugins: Option<&'a PluginHost>,
}

impl ArticleShelf for Articles<'_> {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(_) => BuiltinHelp { help: self.help }.has(article),
            ArticleRef::Plugin(_) => self.plugins.is_some_and(|host| host.has(article)),
        }
    }
}
