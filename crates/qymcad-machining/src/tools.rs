//! THE TOOL OF AN OPERATION CHOSEN ON ITS BAR: the group "Tool" of every tool of an operation - a fresh tool of the
//! diameter typed, a tool of the table of the section, or a cutter of a library of the shelf - listed live, and the
//! tool a request names read back. The one job owned here: the choices of the tool of an operation and the tool a
//! choice is, for the preview of the tool and the operation of the section alike.

use qymcad_cam::{CamSection, CamTool, CamToolId, LibraryCutter, ToolChangeAsk, ToolOrigin};
use qymcad_doc::Refusal;
use qymcad_home::{Resource as _, ResourceId, ResourceKind};
use qymcad_phrase::{Arg, DisplayName, Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    ChoiceKey, Condition, FieldKey, LiveChoice, LiveChoices, ModeChoice, ModeGroup, ModeIs, ModeKey, SectionCode,
    SectionRequest, ShelfDoor, Shown, ToolRead, ToolSpec, ToolState,
};
use qymcad_tooling::{ToolLibrary, shown_tool};
use qymcad_toolpath::CutterUse;

use crate::chain::ChainRead;
use crate::section::told;

/// The mode group of the tool of an operation.
pub(crate) const GROUP: &str = "tool";
/// The choice of a fresh tool of the diameter typed: the one the spec holds, a fresh take opens on.
pub(crate) const TYPED: &str = "typed";
/// The beginning of the key of a tool of the table: the raw of its id follows.
const TABLE: &str = "tool-";
/// The beginning of the key of a cutter of a library: the place of the library on the shelf and of the cutter in it.
const LIBRARY: &str = "lib-";

/// Why the tool a request names is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolSaid {
    /// The choice names a tool the table no longer holds, or a cutter of no library of the shelf.
    Gone,
    /// The tool to update from its library was typed or carried from an older file: no library holds it.
    NotOfLibrary,
    /// The library the tool came from is no longer on the shelf, or holds its cutter no more.
    LibraryGone,
}

impl Said for ToolSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ToolSaid::Gone => Phrase::new(key!("cam-tool-gone")),
            ToolSaid::NotOfLibrary => Phrase::new(key!("cam-tool-not-of-library")),
            ToolSaid::LibraryGone => Phrase::new(key!("cam-tool-library-gone")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ToolSaid::Gone | ToolSaid::NotOfLibrary | ToolSaid::LibraryGone => Tone::Refusal,
        }
    }
}

/// THE GROUP "TOOL" of the bar of an operation: the spec holds the fresh tool of the diameter typed, the take lists
/// the tools of the table and the cutters of the shelf ([`live`]).
///
/// # Errors
///
/// A code of the group is no code.
pub(crate) fn tool_group(group: &ModeKey) -> Result<ModeGroup, KitFault> {
    let typed = ChoiceKey::new(TYPED)?;
    let choices =
        vec![ModeChoice { key: typed.clone(), word: builtin(key!("cam-tool-typed")), icon: None, hint: None }];
    Ok(ModeGroup { caption: Some(builtin(key!("cam-tool"))), ..ModeGroup::plain(group.clone(), choices, typed) })
}

/// What the live list of the tools of an operation is read from.
#[derive(Clone, Copy)]
pub(crate) struct ToolsOffered<'a> {
    /// The section: its table of tools.
    pub(crate) section: &'a CamSection,
    /// The shelf: its libraries of cutters.
    pub(crate) shelves: &'a dyn ShelfDoor,
    /// The job the operation asks of its tool.
    pub(crate) job: CutterUse,
}

/// THE TOOLS AN OPERATION MAY BE CUT WITH, as the choices of `group`: the fresh one of the diameter typed first, then
/// every tool of the table that serves the job ("T1 Flat end mill 6 mm, 2 flutes"), then every cutter of a library of
/// the shelf that serves it, by its name and its library; `chosen` listed by its key when the table and the shelf no
/// longer hold it.
pub(crate) fn live(group: &ModeKey, offered: ToolsOffered<'_>, chosen: Option<&ChoiceKey>) -> LiveChoices {
    let mut choices = Vec::new();
    if let Ok(key) = ChoiceKey::new(TYPED) {
        choices.push(LiveChoice { key, name: DisplayName::Made(Phrase::new(key!("cam-tool-typed"))) });
    }
    for entry in offered.section.tools().filter(|entry| entry.tool.record.shape.serves(offered.job)) {
        let Some(key) = table_key(entry.id) else { continue };
        choices.push(LiveChoice { key, name: DisplayName::Made(tool_name(entry.tool)) });
    }
    for (place, library) in libraries(offered.shelves).iter().enumerate() {
        for (at, entry) in library.tools().iter().enumerate() {
            if !entry.tool.shape.serves(offered.job) {
                continue;
            }
            let Ok(key) = ChoiceKey::new(&format!("{LIBRARY}{place}-{at}")) else { continue };
            let name = Phrase::new(key!("cam-tool-of-library"))
                .with("name", Arg::from(shown_tool(&entry.tool)))
                .with("library", Arg::from(library.shown()));
            choices.push(LiveChoice { key, name: DisplayName::Made(name) });
        }
    }
    LiveChoices::keeping(group.clone(), choices, chosen)
}

/// THE NAME OF A TOOL OF THE TABLE: its number and its cutter ("T1 Flat end mill 6 mm, 2 flutes") - what its choice on
/// a bar, its row and its card in the panel of the tools show.
pub(crate) fn tool_name(tool: &CamTool) -> Phrase {
    Phrase::new(key!("cam-tool-row"))
        .with("number", Arg::count(tool.number))
        .with("name", Arg::from(shown_tool(&tool.record)))
}

/// The key of the choice of the tool of the table `id`: what a reopened operation is set to.
pub(crate) fn table_key(id: CamToolId) -> Option<ChoiceKey> {
    ChoiceKey::new(&format!("{TABLE}{}", id.raw())).ok()
}

/// The library of cutters of the shelf of the id `id`, if it is on the shelf and reads.
pub(crate) fn library_of(shelves: &dyn ShelfDoor, id: &ResourceId) -> Option<ToolLibrary> {
    libraries(shelves).into_iter().find(|library| library.id() == id)
}

/// THE TOOL `id` OF THE TABLE UPDATED FROM ITS LIBRARY: its cutter copied again as the library of the shelf holds it
/// now, its number and where it came from kept - the change of the tool every operation naming it takes.
///
/// # Errors
///
/// A tool of no table, one typed or of an older file, a library or a cutter no longer on the shelf; a tool as its
/// library holds it already is the refusal of the section's (`ToolUnchanged`).
pub(crate) fn updated(id: CamToolId, read: ChainRead<'_>) -> Result<ToolChangeAsk, Refusal> {
    let tool = read.section.tool(id).ok_or_else(|| told(&ToolSaid::Gone))?;
    let ToolOrigin::Library(from) = &tool.origin else { return Err(told(&ToolSaid::NotOfLibrary)) };
    let library = library_of(read.shelves, &from.library).ok_or_else(|| told(&ToolSaid::LibraryGone))?;
    let entry =
        library.tools().iter().find(|entry| entry.key == from.key).ok_or_else(|| told(&ToolSaid::LibraryGone))?;
    Ok(ToolChangeAsk { id, tool: CamTool::from_library(tool.number, entry.tool.clone(), from.clone()) })
}

/// The libraries of cutters of the shelf that read, in the order of the shelf.
fn libraries(shelves: &dyn ShelfDoor) -> Vec<ToolLibrary> {
    shelves
        .items(ResourceKind::ToolLibrary)
        .iter()
        .filter_map(|item| ToolLibrary::read(item.bytes.clone()).ok())
        .collect()
}

/// THE TOOL `request` CHOSE for an operation: `None` for the fresh tool of the diameter typed (or no choice); a key of
/// neither a tool of the table nor a cutter of the shelf is gone; a tool
/// of the table as it is; a cutter of a library copied - the tool of the table copied from it before where one is,
/// else a fresh copy numbered one past the highest of the table. Whether it serves the operation is the check of the
/// section's.
///
/// # Errors
///
/// A tool of no table, a cutter of no library of the shelf.
pub(crate) fn chosen(request: &SectionRequest, read: ChainRead<'_>) -> Result<Option<CamTool>, Refusal> {
    let Some(choice) = request.choices.iter().find(|chosen| chosen.group.as_str() == GROUP) else { return Ok(None) };
    let text = choice.choice.as_str();
    if text == TYPED {
        return Ok(None);
    }
    if let Some(raw) = text.strip_prefix(TABLE) {
        let id = raw.parse::<u64>().ok().map(CamToolId::of_raw);
        let tool = id.and_then(|id| read.section.tool(id)).ok_or_else(|| told(&ToolSaid::Gone))?;
        return Ok(Some(tool.clone()));
    }
    let places = text.strip_prefix(LIBRARY).ok_or_else(|| told(&ToolSaid::Gone))?;
    let mut parts = places.split('-').map(str::parse::<usize>);
    let place = parts.next().and_then(Result::ok).ok_or_else(|| told(&ToolSaid::Gone))?;
    let at = parts.next().and_then(Result::ok).ok_or_else(|| told(&ToolSaid::Gone))?;
    if parts.next().is_some() {
        return Err(told(&ToolSaid::Gone));
    }
    let libraries = libraries(read.shelves);
    let library = libraries.get(place).ok_or_else(|| told(&ToolSaid::Gone))?;
    let entry = library.tools().get(at).ok_or_else(|| told(&ToolSaid::Gone))?;
    let from = LibraryCutter { library: library.id().clone(), key: entry.key.clone() };
    let copied = read
        .section
        .tools()
        .find(|held| held.tool.origin == ToolOrigin::Library(from.clone()) && held.tool.record == entry.tool);
    Ok(Some(match copied {
        Some(held) => held.tool.clone(),
        None => CamTool::from_library(read.section.next_tool_number(), entry.tool.clone(), from),
    }))
}

/// THE CONDITION OF A FIELD OF THE FRESH TOOL: shown while the tool is the one of the diameter typed, with `shown`.
///
/// # Errors
///
/// A code of the group is no code.
pub(crate) fn typed_and(group: &ModeKey, shown: Condition) -> Result<Condition, KitFault> {
    let typed = Condition::Mode(ModeIs { group: group.clone(), choice: ChoiceKey::new(TYPED)? });
    Ok(Condition::All(vec![shown, typed]))
}

/// THE GROUP "TOOL" PUT ON THE BAR OF `spec`, the field `diameter` shown only while the fresh tool of the diameter
/// typed is chosen: the group of every tool of an operation.
///
/// # Errors
///
/// A code of the group is no code.
pub(crate) fn with_tool_group(spec: &mut ToolSpec, diameter: &FieldKey) -> Result<ModeKey, KitFault> {
    let group = ModeKey::new(GROUP)?;
    spec.modes.push(tool_group(&group)?);
    for field in spec.fields.iter_mut().filter(|field| field.key == *diameter) {
        let typed = match field.shown.clone() {
            Shown::When(shown) => typed_and(&group, shown)?,
            Shown::Always | Shown::ByCommand => {
                Condition::Mode(ModeIs { group: group.clone(), choice: ChoiceKey::new(TYPED)? })
            }
        };
        field.shown = Shown::When(typed);
    }
    Ok(group)
}

/// The tool chosen in `state`, as a request carries it.
pub(crate) fn tool_choice(state: &ToolState, group: &ModeKey) -> Option<ModeIs> {
    state.choice(group).map(|choice| ModeIs { group: group.clone(), choice: choice.clone() })
}

/// Where the tools of an operation in hand are offered from.
#[derive(Clone, Copy)]
pub(crate) struct OfferAt<'a> {
    /// The group of the tool.
    pub(crate) group: &'a ModeKey,
    /// The section of the Machining.
    pub(crate) code: &'a SectionCode,
    /// The job the operation asks of its tool.
    pub(crate) job: CutterUse,
}

/// The live list of the tool of the operation in hand ([`live`]), read off its section and the shelf; none while the
/// section does not read.
pub(crate) fn offered(state: &ToolState, read: &ToolRead<'_>, at: OfferAt<'_>) -> Vec<LiveChoices> {
    let Ok(section) = crate::section::held_in(read.doc, at.code) else { return Vec::new() };
    let offered = ToolsOffered { section: &section, shelves: read.shelves, job: at.job };
    vec![live(at.group, offered, state.choice(at.group))]
}
