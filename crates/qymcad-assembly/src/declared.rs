//! What the Assembly puts on screen besides its tools, as data: the panel of joints, the switch of the path bar and the
//! section of the help (the card of a component is the program's own). The one job owned here: the declarations, the
//! head of the panel, and what a row of it asks; the lists of the panel are `crate::panel`'s. The
//! interface draws them with its own widgets, and every change a row asks is an operation request or a tool taken.

use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_settings::{Element, PageId, RowKind, RowPlace, SettingRow, SettingValue, Switched, WorkbenchField};
use qymcad_settings::{FieldId, WorkbenchRow, workbench_row};
use qymcad_tool::{
    ActOutcome, BenchAsk, BenchView, ButtonDoes, ButtonRow, CommandId, DeclaredPanel, IconId, IconRef, Origin,
    PanelCode, PanelSlot, PanelSpec, PathSwitchSpec, Registrar, RowCode, SNAP_SWITCH, SettingsSectionSpec, SwitchHeld,
    SwitchKey, SwitchShown, TakeRequest, ToolId, ToolRequest, UiEvent, UiRow, WorkbenchId,
};

use crate::all::{connector, joint};
use crate::commands::command;
use crate::common::{KitFault, assembly_worked_in, builtin, tool_id};
use crate::panel::{self, PanelRows};

/// The place of the Assembly's section in the contents of the help: after the start, the groundwork, the sketch and
/// the part.
const HELP_ORDER: u16 = 4;

/// The switch of the path bar that counts the clashes of the assembly worked in on the panel of joints: off before the
/// person sets it, as the old check was, a measure of every pair of bodies by the kernel being dear.
pub(crate) const INTERFERENCE: &str = "interference";
/// The switch and the field of the Assembly's settings that show the contours of the sketches of the parts.
pub(crate) const CONTOURS: &str = "show-contours";
/// The switch and the field of the Assembly's settings that show the datums of the parts.
pub(crate) const DATUMS: &str = "show-datums";
/// The switch and the field of the Assembly's settings that show the glyphs of the joints.
pub(crate) const JOINTS: &str = "show-joints";
/// The field of the Assembly's record of the settings that holds the check of the interferences, which the switch
/// [`INTERFERENCE`] of the path bar sets.
const INTERFERENCE_SETTING: &str = "show-interference";

/// The button of the panel that takes the connector tool.
const NEW_CONNECTOR: &str = "new-connector";

/// The fewest parts a joint stands between.
const PARTS_OF_A_JOINT: usize = 2;

/// A panel the Assembly declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    /// The joints of the assembly worked in: the start of a joint, the grounding of its parts, the connectors made on
    /// their own, its joints, mates and relations, the stops of the joints' freedoms.
    Joints,
}

impl Panel {
    /// Every panel.
    const ALL: [Panel; 1] = [Panel::Joints];

    /// Its code.
    fn code(self) -> &'static str {
        match self {
            Panel::Joints => "joints",
        }
    }

    /// Where it docks: under the properties, in the place of the cards, as the released program stood it.
    fn slot(self) -> PanelSlot {
        match self {
            Panel::Joints => PanelSlot::Cards,
        }
    }

    /// Its title.
    fn title(self) -> Key {
        match self {
            Panel::Joints => key!("jp-title"),
        }
    }
}

/// The names the panel answers events by, checked once when the workbench is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rows {
    /// The connector button of the panel.
    new_connector: RowCode,
    /// The tool that button takes.
    connector: ToolId,
    /// The command the button of the joint runs.
    joint: CommandId,
    /// The lists of the panel.
    lists: PanelRows,
}

impl Rows {
    /// The names of the rows of the Assembly.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<Rows, KitFault> {
        Ok(Rows {
            new_connector: RowCode::new(NEW_CONNECTOR)?,
            connector: tool_id(bench, connector::TOOL)?,
            joint: command(bench, joint::TOOL)?,
            lists: PanelRows::new()?,
        })
    }
}

/// Registers the panel, the switch of the path bar and the help section.
pub(crate) fn register(help: &SectionId, reg: &mut Registrar) -> Result<(), KitFault> {
    for panel in Panel::ALL {
        reg.panel(PanelSpec { key: PanelCode::new(panel.code())?, slot: panel.slot(), title: builtin(panel.title()) });
    }
    // The snap of the drags of the Assembly: a handle of the gizmo and a drag of a part a joint places move in whole
    // steps of the grid and of a turn; the one snap of the settings, which the snap of a sketch's cursor is too. The
    // check of the interferences is the switch of the Assembly's page of the settings.
    let code = crate::common::bench()?.settings_code().clone();
    let snap = SwitchKey::new(SNAP_SWITCH)?;
    reg.path_switch(PathSwitchSpec {
        key: snap,
        word: builtin(key!("wb-snap")),
        held: SwitchHeld::Setting { field: FieldId::SnapInference },
        shown: SwitchShown::PathBar,
    });
    // the parts of the assemblies above the one worked in, shown as ghosts while it is on, as the released path bar
    // offered "In context" in every workbench
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(qymcad_tool::IN_CONTEXT_SWITCH)?,
        word: builtin(key!("wb-in-context")),
        held: SwitchHeld::Shared { default: qymcad_tool::Lit::Off },
        shown: SwitchShown::PathBar,
    });
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(INTERFERENCE)?,
        word: builtin(key!("tree-interference")),
        held: SwitchHeld::Setting {
            field: FieldId::Workbench { bench: code.clone(), name: INTERFERENCE_SETTING.to_owned() },
        },
        shown: SwitchShown::PathBar,
    });
    // the contours of the sketches of the parts, the same value as the row of the settings, as the released tree of an
    // assembly held its tick "Contours"
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(CONTOURS)?,
        word: builtin(key!("tree-contours-toggle")),
        held: SwitchHeld::Setting { field: FieldId::Workbench { bench: code.clone(), name: CONTOURS.to_owned() } },
        shown: SwitchShown::PathBar,
    });
    // the datums of the parts, the same value as the row of the settings, as the contours beside it
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(DATUMS)?,
        word: builtin(key!("tree-datums-toggle")),
        held: SwitchHeld::Setting { field: FieldId::Workbench { bench: code.clone(), name: DATUMS.to_owned() } },
        shown: SwitchShown::PathBar,
    });
    // the glyphs of the joints, the same value as the row of the settings, as the released tree held its tick
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(JOINTS)?,
        word: builtin(key!("tree-show-joints")),
        held: SwitchHeld::Setting { field: FieldId::Workbench { bench: code.clone(), name: JOINTS.to_owned() } },
        shown: SwitchShown::PathBar,
    });
    reg.help(WorkbenchHelp { section: help.clone(), title: builtin(key!("help-section-assembly")), order: HELP_ORDER });
    reg.settings(SettingsSectionSpec { title: builtin(key!("wb-assembly")), rows: settings_rows()? });
    Ok(())
}

/// A switch of the Assembly's record of the settings, as the page shows it.
struct SwitchRow {
    /// The name of the field in the record.
    name: &'static str,
    /// Its words.
    label: Key,
    /// What it does, under it.
    hint: Option<Key>,
    /// Its state as the program comes.
    factory: Switched,
}

/// The switches of the Assembly's page of the settings, as the released page had them: the contours of the sketches of
/// the parts shown in an assembly (the same value as the switch of the assembly's tree), the datums of the parts alike,
/// the glyphs of the joints, and
/// the check of the interferences, off as the program comes because measuring every pair of bodies is dear.
const SWITCHES: [SwitchRow; 4] = [
    SwitchRow {
        name: CONTOURS,
        label: key!("settings-show-contours"),
        hint: Some(key!("tree-contours-hint")),
        factory: Switched::On,
    },
    SwitchRow {
        name: DATUMS,
        label: key!("settings-show-datums"),
        hint: Some(key!("tree-datums-hint")),
        factory: Switched::On,
    },
    SwitchRow {
        name: JOINTS,
        label: key!("settings-show-joints"),
        hint: Some(key!("tree-joints-hint")),
        factory: Switched::On,
    },
    SwitchRow {
        name: INTERFERENCE_SETTING,
        label: key!("settings-show-interference"),
        hint: None,
        factory: Switched::Off,
    },
];

/// The rows of the Assembly's page of the settings.
fn settings_rows() -> Result<Vec<SettingRow>, KitFault> {
    let code = crate::common::bench()?.settings_code().clone();
    SWITCHES
        .iter()
        .map(|row| {
            workbench_row(WorkbenchRow {
                field: WorkbenchField { bench: code.clone(), name: row.name.to_owned() },
                place: RowPlace::on(PageId::Workbench(code.clone())),
                label: row.label,
                hint: row.hint,
                kind: RowKind::Switch,
                element: Element::OfKind,
                factory: SettingValue::Switch(row.factory),
            })
            .map_err(|_refused| KitFault::Setting { name: row.name })
        })
        .collect()
}

/// The content of a panel. A code the Assembly did not declare is answered with an empty panel.
pub(crate) fn panel(code: &PanelCode, view: &BenchView<'_>, names: &Rows) -> DeclaredPanel {
    let Some(panel) = Panel::ALL.into_iter().find(|panel| panel.code() == code.as_str()) else {
        return DeclaredPanel { rows: Vec::new() };
    };
    let mut rows = Vec::new();
    match panel {
        Panel::Joints => {
            let Some(assembly) = assembly_worked_in(view.doc, view.context) else {
                return DeclaredPanel { rows: Vec::new() };
            };
            // the joints that cannot hold together are said first, under the title, as the released panel said them
            rows.extend(panel::conflict(view, assembly));
            // A joint is created through its command only: the button starts the tool, it makes nothing itself.
            if view.doc.components().children(assembly).count() >= PARTS_OF_A_JOINT {
                rows.push(UiRow::Button(ButtonRow {
                    word: builtin(key!("jp-start-joint")),
                    icon: Some(IconRef::Builtin(IconId::AssemblyJoint)),
                    does: ButtonDoes::Command(names.joint.clone()),
                    hint: Some(builtin(key!("jp-start-joint-hint"))),
                    can: qymcad_tool::ButtonCan::Pressable,
                }));
            } else {
                rows.push(UiRow::Note(Phrase::new(key!("jp-need-two-parts"))));
            }
            // A connector is an element in its own right: it is made ahead of the joints that will stand on it; its
            // button stands under the grounding, over the list of the connectors.
            let new_connector = UiRow::Button(ButtonRow {
                word: builtin(key!("j-conn-new")),
                icon: Some(IconRef::Builtin(IconId::DatumPoint)),
                does: ButtonDoes::Event(names.new_connector.clone()),
                hint: Some(builtin(key!("j-conn-new-hint"))),
                can: qymcad_tool::ButtonCan::Pressable,
            });
            rows.extend(panel::rows(view, &names.lists, assembly, new_connector));
        }
    }
    DeclaredPanel { rows }
}

/// What a row of the panel asks.
pub(crate) fn ui_event(event: &UiEvent, view: &BenchView<'_>, names: &Rows) -> ActOutcome {
    let ask = match event {
        UiEvent::Button(row) if *row == names.new_connector => {
            let take = TakeRequest::fresh(names.connector.clone(), None, Origin::Properties);
            Some(BenchAsk::Tool(ToolRequest::Take(take)))
        }
        UiEvent::ListChosen(chosen) => panel::stop_pressed(view, &chosen.choice),
        UiEvent::ListPicked(picked) => return ActOutcome { asks: panel::picked(view, &names.lists, picked) },
        UiEvent::ListOpened(picked) => panel::opened(view, &names.lists, picked),
        UiEvent::ListDeleted(picked) => panel::deleted(view, &names.lists, picked),
        UiEvent::Toggled(toggled) => crate::joint_card::toggled(view, toggled),
        UiEvent::Button(_)
        | UiEvent::ChoiceMade(_)
        | UiEvent::ListPressed(_)
        | UiEvent::Renamed(_)
        | UiEvent::Numbered(_)
        | UiEvent::TextGiven(_)
        | UiEvent::FolderChosen(_)
        | UiEvent::ListCarried(_)
        | UiEvent::ListCarriedOut(_)
        | UiEvent::ListTicked(_) => None,
    };
    ActOutcome { asks: ask.into_iter().collect() }
}
