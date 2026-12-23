//! THE TOOL OF AN OPERATION CHOSEN ON ITS BAR: the group "Tool" of every tool of an operation - a fresh tool of the
//! diameter typed, a tool of the table of the section, or a cutter of a library of the shelf - listed live, and the
//! tool a request names read back. The one job owned here: the choices of the tool of an operation and the tool a
//! choice is, for the preview of the tool and the operation of the section alike.

use qymcad_cam::{CamSection, CamTool, CamToolId, LibraryRecord, ToolChangeAsk, ToolOrigin};
use qymcad_doc::Refusal;
use qymcad_phrase::{Arg, DisplayName, Phrase, Said, Tone, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    ChoiceKey, Condition, FieldKey, LiveChoice, LiveChoices, ModeGroup, ModeIs, ModeKey, SectionRequest, ShelfDoor,
    Shown, ToolSpec,
};
use qymcad_tooling::shown_tool;
use qymcad_toolpath::{CutterUse, ToolNumber, ToolRecord};
use qymcad_value::CountRange;

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, CutSort};
use crate::section::told;
use crate::shelved::{Shelved, chosen_of, shelved};
use crate::tool_parts::FirstChoice;

/// The mode group of the tool of an operation.
pub(crate) const GROUP: &str = "tool";
/// The choice of a fresh tool of the diameter typed: the one the spec holds, a fresh take opens on.
pub(crate) const TYPED: &str = "typed";
/// The beginning of the key of a tool of the table: the raw of its id follows.
const TABLE: &str = "tool-";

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
    TYPED_CHOICE.group(group, key!("cam-tool"))
}

/// The fresh tool of the diameter typed, first in the group "Tool".
const TYPED_CHOICE: FirstChoice = FirstChoice { code: TYPED, word: key!("cam-tool-typed") };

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
    let mut choices: Vec<LiveChoice> = TYPED_CHOICE.live().into_iter().collect();
    for entry in offered.section.tools().filter(|entry| entry.tool.record.shape.serves(offered.job)) {
        let Some(key) = table_key(entry.id) else { continue };
        choices.push(LiveChoice { key, name: DisplayName::Made(tool_name(entry.tool)) });
    }
    let served =
        shelved::<ToolRecord>(offered.shelves).into_iter().filter(|cutter| cutter.record.shape.serves(offered.job));
    choices.extend(served.filter_map(|cutter| cutter.choice()));
    LiveChoices::keeping(group.clone(), choices, chosen.map(LiveChoice::coded))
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

/// The cutter `from` as its library of the shelf holds it now; `None` for a library or a cutter no longer there.
pub(crate) fn cutter_of(shelves: &dyn ShelfDoor, from: &LibraryRecord) -> Option<Shelved<ToolRecord>> {
    shelved(shelves).into_iter().find(|cutter| cutter.from == *from)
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
    let held = cutter_of(read.shelves, from).ok_or_else(|| told(&ToolSaid::LibraryGone))?;
    Ok(ToolChangeAsk { id, tool: CamTool::from_library(tool.number, held.record, held.from) })
}

/// THE TOOL `id` OF THE TABLE WITH THE CUTTER OF A LIBRARY `request` CHOOSES in its place, its number kept: every
/// operation that cuts with it cuts with the new one.
///
/// # Errors
///
/// A tool of no table, a cutter of no library of the shelf; one that does not serve an operation, or is as the tool
/// already, is the refusal of the section's.
pub(crate) fn replaced(id: CamToolId, request: &SectionRequest, read: ChainRead<'_>) -> Result<ToolChangeAsk, Refusal> {
    let tool = read.section.tool(id).ok_or_else(|| told(&ToolSaid::Gone))?;
    let choice = crate::named::chosen_in(&request.choices, GROUP);
    let cutter = choice.and_then(|chosen| chosen_of(shelved::<ToolRecord>(read.shelves), &chosen.choice));
    let cutter = cutter.ok_or_else(|| told(&ToolSaid::Gone))?;
    Ok(ToolChangeAsk { id, tool: CamTool::from_library(tool.number, cutter.record, cutter.from) })
}

/// The job the tool of the code `tool` asks of the cutter chosen on its bar; `None` for a tool of no operation.
pub(crate) fn job_of(tool: &str) -> Option<CutterUse> {
    match tool {
        crate::cut_tool::CONTOUR => Some(CutSort::Contour.job()),
        crate::cut_tool::POCKET => Some(CutSort::Pocket.job()),
        crate::cut_tool::FLATS => Some(CutSort::Flats.job()),
        crate::cut_tool::FACE => Some(CutSort::Face.job()),
        crate::cut_tool::SLOT => Some(CutSort::Slot.job()),
        crate::engrave_tool::TOOL => Some(CutterUse::Engrave),
        crate::engrave_tool::V_CARVE | crate::chamfer_tool::TOOL => Some(CutterUse::Flank),
        crate::drill_tool::TOOL => Some(CutterUse::Hole),
        other => crate::surface_sorts::SurfaceSort::of_tool(other).map(crate::surface_sorts::SurfaceSort::job),
    }
}

/// THE TOOL `id` OF THE TABLE GIVEN THE NUMBER `request` TYPES, its cutter and where it came from kept.
///
/// # Errors
///
/// A tool of no table, no number typed or no whole one; a number another cutter holds is the refusal of the section's
/// (`NumberHeld`).
pub(crate) fn renumbered(
    id: CamToolId,
    request: &SectionRequest,
    section: &CamSection,
) -> Result<ToolChangeAsk, Refusal> {
    let tool = section.tool(id).ok_or_else(|| told(&ToolSaid::Gone))?;
    let given = crate::section::typed(request, crate::tool_table::NUMBER, &CutSaid::NotNumber)?;
    let number = given
        .and_then(|number| qymcad_value::count_of(number, CountRange { min: 1, max: ToolNumber::MOST }))
        .ok_or_else(|| told(&CutSaid::NotNumber))?;
    Ok(ToolChangeAsk { id, tool: CamTool { number, ..tool.clone() } })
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
    let Some(choice) = crate::named::chosen_in(&request.choices, GROUP) else { return Ok(None) };
    let text = choice.choice.as_str();
    if text == TYPED {
        return Ok(None);
    }
    if let Some(raw) = text.strip_prefix(TABLE) {
        let id = raw.parse::<u64>().ok().map(CamToolId::of_raw);
        let tool = id.and_then(|id| read.section.tool(id)).ok_or_else(|| told(&ToolSaid::Gone))?;
        return Ok(Some(tool.clone()));
    }
    let cutter = chosen_of(shelved::<ToolRecord>(read.shelves), &choice.choice).ok_or_else(|| told(&ToolSaid::Gone))?;
    let origin = ToolOrigin::Library(cutter.from.clone());
    let copied = read.section.tools().find(|held| held.tool.origin == origin && held.tool.record == cutter.record);
    Ok(Some(match copied {
        Some(held) => held.tool.clone(),
        None => CamTool::from_library(read.section.next_tool_number(), cutter.record, cutter.from),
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
