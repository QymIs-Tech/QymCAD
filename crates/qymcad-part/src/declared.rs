//! What the Part puts on screen besides its tools, as data: its cards of the properties, its switches of the path bar,
//! its section of the settings and its section of the help. The one job owned here: the declarations and the content
//! of each card; the interface draws them with its own widgets.

use qymcad_doc::{FeatureCode, FeatureField};
use qymcad_help::{SectionId, WorkbenchHelp};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_settings::{
    ChoiceItem, Element, FieldId, PageId, RowKind, RowPlace, RowRange, SettingValue, Switched, WorkbenchField,
    WorkbenchRow, workbench_row,
};
use qymcad_tool::{
    BenchView, ButtonDoes, ButtonRow, CardKey, CardSpec, Code, CommandId, DeclaredCard, IconId, IconRef, Lit,
    PathSwitchSpec, Registrar, SNAP_SWITCH, SettingsSectionSpec, SwitchHeld, SwitchKey, SwitchShown, UiRow,
};

use crate::common::{PartFault, bench, builtin};
use crate::profile::{DATUM_PLANE, LENGTH_SETTING};
use qymcad_tool::kit::KitFault;

/// The length a fresh extrusion starts with as the program comes, mm: the old setting's factory value.
const EXTRUDE_LENGTH_FACTORY: f64 = 10.0;

/// The step the length's control moves by, mm: the old settings window's drag speed of it.
const EXTRUDE_LENGTH_STEP: f64 = 0.5;

/// The place of the Part's section in the contents of the help: after the start, the groundwork and the sketch.
const HELP_ORDER: u16 = 3;

/// The switch of the path bar that designs in context: the neighbouring parts are shown as ghosts and a sketch may be
/// laid on a face of one of them (held through a live external reference). Off before the person sets it: outside
/// the context the other parts are not taken.
pub(crate) const IN_CONTEXT: &str = qymcad_tool::IN_CONTEXT_SWITCH;

/// A card of the properties the Part declares: one per kind of thing selected in a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Card {
    /// A face of a body.
    Face,
    /// An edge of a body.
    Edge,
    /// A vertex of a body.
    Vertex,
}

impl Card {
    /// Every card.
    const ALL: [Card; 3] = [Card::Face, Card::Edge, Card::Vertex];

    /// Its code.
    fn code(self) -> &'static str {
        match self {
            Card::Face => "face",
            Card::Edge => "edge",
            Card::Vertex => "vertex",
        }
    }

    /// Its place among the cards, lower first: a body before its face, edge and vertex, the datums after.
    fn order(self) -> u16 {
        match self {
            Card::Face => 2,
            Card::Edge => 3,
            Card::Vertex => 4,
        }
    }

    /// The kinds of selected things it is shown for.
    fn shows_for(self) -> Vec<WantKind> {
        match self {
            Card::Face => vec![WantKind::Face],
            Card::Edge => vec![WantKind::Edge],
            Card::Vertex => vec![WantKind::Corner, WantKind::AnyVertex],
        }
    }

    /// Its title.
    fn title(self) -> Key {
        match self {
            Card::Face => key!("face-props-title"),
            Card::Edge => key!("edge-props-title"),
            Card::Vertex => key!("vertex-props-title"),
        }
    }
}

/// Registers the cards, the switches of the path bar and the help section.
pub(crate) fn register(help: &SectionId, reg: &mut Registrar) -> Result<(), PartFault> {
    for card in Card::ALL {
        reg.card(CardSpec { key: CardKey::new(card.code())?, shows_for: card.shows_for(), order: card.order() });
    }
    // The switch of the path bar that makes the gizmo move and turn a body in whole steps: the one snap of the settings,
    // which the snap of a sketch's cursor is too.
    let snap = SwitchKey::new(SNAP_SWITCH)?;
    reg.path_switch(PathSwitchSpec {
        key: snap,
        word: builtin(key!("wb-snap")),
        held: SwitchHeld::Setting { field: FieldId::SnapInference },
        shown: SwitchShown::PathBar,
    });
    reg.path_switch(PathSwitchSpec {
        key: SwitchKey::new(IN_CONTEXT)?,
        word: builtin(key!("wb-in-context")),
        held: SwitchHeld::Shared { default: Lit::Off },
        shown: SwitchShown::PathBar,
    });
    reg.help(WorkbenchHelp { section: help.clone(), title: builtin(key!("help-section-part")), order: HELP_ORDER });
    let mut rows = vec![extrude_length()?];
    rows.extend(part_choices()?);
    reg.settings(SettingsSectionSpec { title: builtin(key!("wb-part")), rows });
    Ok(())
}

/// The row of the length a fresh extrusion starts with ([`LENGTH_SETTING`], what the extrusion's length field reads by
/// [`qymcad_tool::FieldDefault::Setting`]): judged by the range the extrusion's own length takes
/// ([`qymcad_ops::kind_field_spec`], the one place of it), so the setting can hold no length the field would refuse;
/// 10 as the program comes.
fn extrude_length() -> Result<qymcad_settings::SettingRow, PartFault> {
    let fault = || PartFault::from(KitFault::Setting { name: LENGTH_SETTING });
    let spec = qymcad_ops::kind_field_spec(FeatureCode::Prism, FeatureField::Distance).ok_or_else(fault)?;
    let code = bench()?.settings_code().clone();
    workbench_row(WorkbenchRow {
        field: WorkbenchField { bench: code.clone(), name: LENGTH_SETTING.to_owned() },
        place: RowPlace::in_group(PageId::Workbench(code), key!("settings-group-values")),
        label: key!("settings-default-extrude"),
        hint: None,
        kind: RowKind::Number(RowRange { spec, step: EXTRUDE_LENGTH_STEP, special: None, unit: None }),
        element: Element::OfKind,
        factory: SettingValue::Number(EXTRUDE_LENGTH_FACTORY),
    })
    .map_err(|_| fault())
}

/// The field of the Part's record: whether a sketch is hidden once its first operation is made of it.
const HIDE_SKETCH_SETTING: &str = qymcad_tool::HIDE_SKETCH_SETTING;
/// The field of the Part's record: whether a tool waiting for a face takes faces behind the near ones.
const SEE_THROUGH_SETTING: &str = "faces-see-through";

/// HOW A TOOL WAITING FOR A FACE TAKES ONE, as the Part's setting says: through the near faces always, never (only a
/// face seen is taken), or while the key of seeing through is held (the factory: the face seen, as the released pick
/// took it, and the back wall with the key).
pub(crate) fn faces_seen(view: &BenchView<'_>, key: qymcad_tool::KeyHeld) -> qymcad_pick::space::FacesSeen {
    use qymcad_pick::space::FacesSeen;
    let Ok(bench) = bench() else { return FacesSeen::Front };
    let Ok(name) = Code::new(SEE_THROUGH_SETTING) else { return FacesSeen::Front };
    match (view.settings.setting_choice(&qymcad_tool::SettingRef { bench, name }), key) {
        (Some("always"), _) => FacesSeen::Through,
        (Some("never"), _) | (Some(_) | None, qymcad_tool::KeyHeld::Free) => FacesSeen::Front,
        (Some(_) | None, qymcad_tool::KeyHeld::Held) => FacesSeen::Through,
    }
}

/// The Part's rows of what it does beside the values of its tools: a sketch hidden once its first operation is made
/// of it (on by factory; the operation reopened shows it for the while), and how a tool waiting for a face sees
/// through the near faces: always (a back wall can be clicked), never (only a face seen is taken), or while a key is
/// held (the factory; the key is set on the page of the keys).
fn part_choices() -> Result<Vec<qymcad_settings::SettingRow>, PartFault> {
    let code = bench()?.settings_code().clone();
    let fault = |name: &'static str| move |_refused| PartFault::from(KitFault::Setting { name });
    let hide = workbench_row(WorkbenchRow {
        field: WorkbenchField { bench: code.clone(), name: HIDE_SKETCH_SETTING.to_owned() },
        place: RowPlace::in_group(PageId::Workbench(code.clone()), key!("settings-group-sketch-after")),
        label: key!("settings-hide-sketch-after-first"),
        hint: Some(key!("settings-hide-sketch-after-first-hint")),
        kind: RowKind::Switch,
        element: Element::OfKind,
        factory: SettingValue::Switch(Switched::On),
    })
    .map_err(fault(HIDE_SKETCH_SETTING))?;
    let see_through = workbench_row(WorkbenchRow {
        field: WorkbenchField { bench: code.clone(), name: SEE_THROUGH_SETTING.to_owned() },
        place: RowPlace::in_group(PageId::Workbench(code), key!("settings-group-face-pick")),
        label: key!("settings-faces-see-through"),
        hint: None,
        kind: RowKind::Choice(vec![
            ChoiceItem { code: "always", label: key!("settings-faces-see-through-always"), hint: None },
            ChoiceItem { code: "never", label: key!("settings-faces-see-through-never"), hint: None },
            ChoiceItem {
                code: "while-key",
                label: key!("settings-faces-see-through-while-key"),
                hint: Some(key!("settings-faces-see-through-while-key-hint")),
            },
        ]),
        element: Element::OfKind,
        factory: SettingValue::Choice("while-key".to_owned()),
    })
    .map_err(fault(SEE_THROUGH_SETTING))?;
    Ok(vec![hide, see_through])
}

/// The content of a card. A key the Part did not declare is answered with a card saying so, never with nothing.
pub(crate) fn card(key: &CardKey, _view: &BenchView<'_>) -> DeclaredCard {
    match Card::ALL.into_iter().find(|card| card.code() == key.as_str()) {
        Some(card) => DeclaredCard { title: Phrase::new(card.title()), rows: card.rows() },
        None => DeclaredCard { title: Phrase::new(key!("part-card-unknown")), rows: Vec::new() },
    }
}

impl Card {
    /// The rows of a card. A face offers a datum plane offset from it: the button runs the datum plane's command, which
    /// takes the face selected at once, 10 off it, the offset at the geometry.
    fn rows(self) -> Vec<UiRow> {
        let plane = match (bench(), Code::new(DATUM_PLANE)) {
            (Ok(bench), Ok(command)) => Some(CommandId { bench, command }),
            (Err(_), _) | (_, Err(_)) => None,
        };
        match self {
            Card::Face => plane
                .map(|command| {
                    UiRow::Button(ButtonRow {
                        word: builtin(key!("plane-from-face")),
                        icon: Some(IconRef::Builtin(IconId::DatumPlane)),
                        does: ButtonDoes::Command(command),
                        hint: None,
                        can: qymcad_tool::ButtonCan::Pressable,
                    })
                })
                .into_iter()
                .collect(),
            Card::Edge | Card::Vertex => Vec::new(),
        }
    }
}
