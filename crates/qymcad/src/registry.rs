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
use qymcad_notice::Notice;
use qymcad_part::PartBench;
use qymcad_phrase::{LanguageCode, MessageKey};
use qymcad_plugin_host::PluginHost;
use qymcad_settings::SettingsStore;
use qymcad_sketch::SketchBench;
use qymcad_tool::{
    AddOnSwitches, ArticleRef, ArticleShelf, Code, Registry, SettingRef, Shelves, ToolSettings, WordShelf, Workbench,
};
use qymcad_words::{Catalogue, FtlFile, LanguageSource, Words};

use crate::start::StartFailure;

/// THE BUILT-IN WORKBENCHES, in the order the registry asks them which is worked in: an open sketch is the Sketch's
/// before the kind of the component decides between the Part and the Assembly.
///
/// # Errors
/// The first workbench that refused to be made; a sound build never meets one.
pub(crate) fn built_in() -> Result<Vec<Arc<dyn Workbench>>, StartFailure> {
    let sketch = SketchBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    let part = PartBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    let assembly = AssemblyBench::new().map_err(|fault| StartFailure::Workbench(Notice::of(&fault)))?;
    Ok(vec![Arc::new(sketch), Arc::new(part), Arc::new(assembly)])
}

/// THE REGISTRY of the built-in workbenches and the plugins'. What could not be registered is added to `said`.
///
/// # Errors
/// What the built-in workbenches alone could not register: a fault of the build, said in words.
pub(crate) fn build(
    plugins: Option<&PluginHost>,
    words: &Words,
    help: &HelpIndex,
    said: &mut Vec<Notice>,
) -> Result<Registry, StartFailure> {
    let own = built_in()?;
    let articles = Articles { help, plugins };
    let shelf = WordsShelf { words };
    let shelves = Shelves { articles: &articles, words: &shelf };
    let switches = AddOnSwitches::default();
    let mut all = own.clone();
    if let Some(host) = plugins {
        all.extend(host.benches());
    }
    if all.len() > own.len() {
        match Registry::build(&all, &switches, &shelves) {
            Ok(registry) => return Ok(registry),
            Err(errors) => said.extend(errors.iter().map(|error| Notice::of(error))),
        }
    }
    Registry::build(&own, &switches, &shelves).map_err(|errors| StartFailure::Registry { errors })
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
    settings
}

/// The articles the registry checks a command's help against: the program's own and the plugins'.
struct Articles<'a> {
    help: &'a HelpIndex,
    plugins: Option<&'a PluginHost>,
}

impl ArticleShelf for Articles<'_> {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(id) => {
                let english = self.help.language(&[LanguageCode::english()]);
                self.help.every_article(&english).iter().any(|entry| entry.id == *id)
            }
            ArticleRef::Plugin(_) => self.plugins.is_some_and(|host| host.has(article)),
        }
    }
}

/// The words the registry checks a key against: the English catalogue of the program. A plugin's words are its own
/// catalogue, registered with it and merged after the registry is built; its keys are taken here as it gives them.
struct WordsShelf<'a> {
    words: &'a Words,
}

impl WordShelf for WordsShelf<'_> {
    fn has(&self, key: &MessageKey) -> bool {
        match key {
            MessageKey::Builtin(key) => {
                self.words.catalogue().entries(&LanguageCode::english()).iter().any(|entry| entry.key == key.as_str())
            }
            MessageKey::Plugin(_) => true,
        }
    }
}
