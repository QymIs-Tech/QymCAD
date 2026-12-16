//! A tool as data, from the package's `tool-spec` to the program's [`ToolSpec`]: every code checked, every key
//! scoped to the plugin, every condition made a tree again.

use qymcad_help::ArticleId;
use qymcad_icons::IconId;
use qymcad_pick::{PickScope, PlaceKind, SketchKind, WantKind, Wants};
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    AfterApply, ArticleRef, BoxLayout, BoxPlace, ChoiceKey, Condition, Drawing, Drives, EditingKind, Ends, FieldAnchor,
    FieldDefault, FieldKey, FieldSpec, FieldValue, Finish, Flow, HandleKey, HandleKind, HandleSpec, IconRef, Lays, Lit,
    ModeChoice, ModeGroup, ModeIs, ModeKey, NameReach, Naming, Need, OpField, OpKind, PluginArticle, PluginIcon,
    PressKey, PressSpec, PreviewKind, ProductKind, Remember, Reopens, Reset, Shown, SlotKey, SlotSpec, SwitchIs,
    SwitchKey, SwitchSpec, Takes, TakesBefore, ToolHead, ToolId, ToolSpec,
};

use super::{Scope, feature_code_in, feature_field_in, row_kind_in, value_spec_in};
use crate::bindings::wit_uit;

impl Scope<'_> {
    /// The tool of a plugin's `tool-ref`, its bench scoped to the plugin.
    pub(crate) fn tool_id(&self, tool: &wit_uit::ToolRef) -> Option<ToolId> {
        Some(ToolId { bench: self.bench(&tool.bench)?, tool: qymcad_value::Code::new(&tool.tool).ok()? })
    }

    /// An icon a plugin names: the program's own by its path (`sketch/line`), or one of its archive.
    pub(crate) fn icon(&self, icon: &wit_uit::IconRef) -> Option<IconRef> {
        match icon {
            wit_uit::IconRef::Builtin(path) => {
                IconId::ALL.iter().find(|id| id.path() == path.as_str()).map(|id| IconRef::Builtin(*id))
            }
            wit_uit::IconRef::Own(code) => Some(IconRef::Plugin(PluginIcon {
                plugin: self.plugin.clone(),
                name: qymcad_value::Code::new(code).ok()?,
            })),
        }
    }

    /// A help article a plugin names: the program's own, or one of its archive.
    pub(crate) fn article(&self, article: &wit_uit::ArticleRef) -> Option<ArticleRef> {
        match article {
            wit_uit::ArticleRef::Builtin(path) => ArticleId::new(path).map(ArticleRef::Builtin),
            wit_uit::ArticleRef::Own(code) => Some(ArticleRef::Plugin(PluginArticle {
                plugin: self.plugin.clone(),
                path: qymcad_value::Code::new(code).ok()?,
            })),
        }
    }

    /// A tool a plugin declares.
    pub(crate) fn tool_spec(&self, spec: &wit_uit::ToolSpec) -> Option<ToolSpec> {
        Some(ToolSpec {
            id: self.tool_id(&spec.id)?,
            head: ToolHead {
                name: self.key(&spec.head.name)?,
                icon: self.icon(&spec.head.icon)?,
                help: self.article(&spec.head.help)?,
            },
            flow: flow_in(spec.flow),
            modes: spec.modes.iter().map(|mode| self.mode_group(mode)).collect::<Option<_>>()?,
            switches: spec.switches.iter().map(|switch| self.switch_spec(switch)).collect::<Option<_>>()?,
            presses: spec.presses.iter().map(|press| self.press_spec(press)).collect::<Option<_>>()?,
            slots: spec.slots.iter().map(|slot| self.slot_spec(slot)).collect::<Option<_>>()?,
            fields: spec.fields.iter().map(|field| self.field_spec(field)).collect::<Option<_>>()?,
            handles: spec.handles.iter().map(handle_spec).collect::<Option<_>>()?,
            ends: match spec.ends {
                wit_uit::Ends::ApplyCancel => Ends::ApplyCancel,
                wit_uit::Ends::Close => Ends::Close,
                wit_uit::Ends::Nothing => Ends::Nothing,
            },
            after_apply: match spec.after_apply {
                wit_uit::AfterApply::PutDown => AfterApply::PutDown,
                wit_uit::AfterApply::Fresh => AfterApply::Fresh,
                wit_uit::AfterApply::Continue => AfterApply::Continue,
            },
            product: product_in(spec.product),
            reopens: spec
                .reopens
                .iter()
                .map(|reopens| match reopens {
                    wit_uit::Reopens::Node(code) => Reopens::Node(feature_code_in(*code)),
                })
                .collect(),
            remembers: match spec.remembers {
                wit_uit::Remember::Nothing => Remember::Nothing,
                wit_uit::Remember::ModesAndFields => Remember::ModesAndFields,
            },
            box_place: match &spec.box_place {
                wit_uit::BoxPlace::BySlot(slot) => BoxPlace::BySlot(SlotKey::new(slot).ok()?),
                wit_uit::BoxPlace::ByHandle(handle) => BoxPlace::ByHandle(HandleKey::new(handle).ok()?),
                wit_uit::BoxPlace::ByPicks => BoxPlace::ByPicks,
                wit_uit::BoxPlace::ViewCorner => BoxPlace::ViewCorner,
                wit_uit::BoxPlace::OnSheet => BoxPlace::OnSheet,
            },
            preview: match spec.preview {
                wit_uit::PreviewKind::OfOperation => PreviewKind::OfOperation,
                wit_uit::PreviewKind::InputsOnly => PreviewKind::InputsOnly,
            },
            // a plugin's box lays its fields a row each: the interface declares no sections
            layout: BoxLayout::default(),
        })
    }

    /// A group of modes a plugin declares.
    pub(crate) fn mode_group(&self, mode: &wit_uit::ModeGroup) -> Option<ModeGroup> {
        let caption = match &mode.caption {
            Some(caption) => Some(self.key(caption)?),
            None => None,
        };
        Some(ModeGroup {
            place: GroupPlace::Row,
            key: ModeKey::new(&mode.key).ok()?,
            caption,
            choices: mode.choices.iter().map(|choice| self.mode_choice(choice)).collect::<Option<_>>()?,
            default: ChoiceKey::new(&mode.default).ok()?,
            shown: shown_in(&mode.shown)?,
        })
    }

    /// One choice of a mode group, or of a choice row.
    pub(crate) fn mode_choice(&self, choice: &wit_uit::ModeChoice) -> Option<ModeChoice> {
        Some(ModeChoice {
            key: ChoiceKey::new(&choice.key).ok()?,
            word: self.key(&choice.word)?,
            icon: match &choice.icon {
                Some(icon) => Some(self.icon(icon)?),
                None => None,
            },
            hint: None,
        })
    }

    fn switch_spec(&self, switch: &wit_uit::SwitchSpec) -> Option<SwitchSpec> {
        Some(SwitchSpec {
            key: SwitchKey::new(&switch.key).ok()?,
            word: self.key(&switch.word)?,
            default: lit_in(switch.default),
            shown: shown_in(&switch.shown)?,
            hint: None,
            // a package's switch is a tick box: the wire carries no faces of a held switch
            look: qymcad_tool::SwitchLook::Tick,
        })
    }

    fn press_spec(&self, press: &wit_uit::PressSpec) -> Option<PressSpec> {
        Some(PressSpec {
            key: PressKey::new(&press.key).ok()?,
            word: self.key(&press.word)?,
            face: match &press.icon {
                Some(icon) => qymcad_tool::PressFace::IconWords(self.icon(icon)?),
                None => qymcad_tool::PressFace::Words,
            },
            shown: shown_in(&press.shown)?,
            hint: None,
        })
    }

    fn slot_spec(&self, slot: &wit_uit::SlotSpec) -> Option<SlotSpec> {
        Some(SlotSpec {
            key: SlotKey::new(&slot.key).ok()?,
            ask: self.key(&slot.ask)?,
            readout: self.key(&slot.readout)?,
            wants: wants_in(&slot.wants),
            rows: slot.rows.iter().map(|kind| row_kind_in(*kind)).collect(),
            takes: match slot.takes {
                wit_uit::Takes::One => Takes::One,
                wit_uit::Takes::Many(max) => Takes::Many { max },
                wit_uit::Takes::Exactly(count) => Takes::Exactly { count },
            },
            need: match slot.need {
                wit_uit::Need::Required => Need::Required,
                wit_uit::Need::Optional => Need::Optional,
            },
            before: match slot.before {
                wit_uit::TakesBefore::FromSelection => TakesBefore::FromSelection,
                wit_uit::TakesBefore::Never => TakesBefore::Never,
            },
            reset: match slot.reset {
                wit_uit::Reset::Offered => Reset::Offered,
                wit_uit::Reset::Never => Reset::Never,
            },
            shown: shown_in(&slot.shown)?,
            picks: Shown::Always,
        })
    }

    fn field_spec(&self, field: &wit_uit::FieldSpec) -> Option<FieldSpec> {
        Some(FieldSpec {
            key: FieldKey::new(&field.key).ok()?,
            caption: self.key(&field.caption)?,
            value: match &field.value {
                wit_uit::FieldValue::Feature(number) => FieldValue::Op(OpField::Feature {
                    kind: feature_code_in(number.kind),
                    field: feature_field_in(number.field),
                }),
                wit_uit::FieldValue::Param => FieldValue::Op(OpField::Param),
                wit_uit::FieldValue::Own(spec) => FieldValue::Own(value_spec_in(spec)?),
            },
            default: match field.default {
                wit_uit::FieldDefault::Number(number) => FieldDefault::Number(number),
                wit_uit::FieldDefault::Derived => FieldDefault::Derived,
                wit_uit::FieldDefault::Kept(first) => FieldDefault::Kept { first },
            },
            anchor: match &field.anchor {
                wit_uit::FieldAnchor::InBox => FieldAnchor::InBox,
                wit_uit::FieldAnchor::AtSlot(slot) => FieldAnchor::AtSlot(SlotKey::new(slot).ok()?),
                wit_uit::FieldAnchor::AtHandle(handle) => FieldAnchor::AtHandle(HandleKey::new(handle).ok()?),
            },
            naming: match field.naming {
                wit_uit::Naming::Nameable => Naming::Nameable(NameReach::Number),
                wit_uit::Naming::Plain => Naming::Plain,
            },
            shown: shown_in(&field.shown)?,
        })
    }
}

fn handle_spec(handle: &wit_uit::HandleSpec) -> Option<HandleSpec> {
    let kind = match handle.kind {
        wit_uit::HandleKind::Arrow => HandleKind::Arrow,
        wit_uit::HandleKind::Ring => HandleKind::Ring,
    };
    // The package's handle is a handle of its command: drawn and dragged as the program's own commands' handles are,
    // following the pointer as it is; only the gizmos of the program's bodies and components snap. It drives one field;
    // a direction turned by a ring is not carried.
    Some(HandleSpec::of_command(
        &HandleKey::new(&handle.key).ok()?,
        kind,
        Drives::Field(FieldKey::new(&handle.drives).ok()?),
    ))
}

fn flow_in(flow: wit_uit::Flow) -> Flow {
    match flow {
        wit_uit::Flow::Command => Flow::Command,
        wit_uit::Flow::Drawing(drawing) => Flow::Drawing(Drawing {
            lays: match drawing.lays {
                wit_uit::Lays::EachShape => Lays::EachShape,
                wit_uit::Lays::AtFinish => Lays::AtFinish,
            },
            finish: match drawing.finish {
                wit_uit::Finish::LastClick => Finish::LastClick,
                wit_uit::Finish::DoubleClick => Finish::DoubleClick,
                wit_uit::Finish::Placed => Finish::Placed,
                wit_uit::Finish::EnterAt => Finish::EnterAt,
            },
        }),
        wit_uit::Flow::Action => Flow::Action,
        wit_uit::Flow::Drag => Flow::Drag,
    }
}

/// What a tool a plugin declares makes.
pub(crate) fn product_in(product: wit_uit::ProductKind) -> ProductKind {
    match product {
        wit_uit::ProductKind::Operation(kind) => ProductKind::Operation(match kind {
            wit_uit::OpKind::Doc => OpKind::Doc,
            wit_uit::OpKind::Value => OpKind::Value,
            wit_uit::OpKind::Sketch => OpKind::Sketch,
            wit_uit::OpKind::Feature(code) => OpKind::Feature(feature_code_in(code)),
            wit_uit::OpKind::Body => OpKind::Body,
            wit_uit::OpKind::Timeline => OpKind::Timeline,
            wit_uit::OpKind::Assembly => OpKind::Assembly,
        }),
        wit_uit::ProductKind::Nothing => ProductKind::Nothing,
    }
}

/// A state of a switch a plugin wrote.
pub(crate) fn lit_in(lit: wit_uit::Lit) -> Lit {
    match lit {
        wit_uit::Lit::On => Lit::On,
        wit_uit::Lit::Off => Lit::Off,
    }
}

/// A state of a switch, as the package writes it.
pub(crate) fn lit_out(lit: Lit) -> wit_uit::Lit {
    match lit {
        Lit::On => wit_uit::Lit::On,
        Lit::Off => wit_uit::Lit::Off,
    }
}

/// The kinds a plugin's slot or command wants.
pub(crate) fn want_in(kind: wit_uit::WantKind) -> WantKind {
    match kind {
        wit_uit::WantKind::Face => WantKind::Face,
        wit_uit::WantKind::Edge => WantKind::Edge,
        wit_uit::WantKind::Corner => WantKind::Corner,
        wit_uit::WantKind::AnyVertex => WantKind::AnyVertex,
        wit_uit::WantKind::Body => WantKind::Body,
        wit_uit::WantKind::Plane => WantKind::Plane,
        wit_uit::WantKind::Axis => WantKind::Axis,
        wit_uit::WantKind::DatumPoint => WantKind::DatumPoint,
        wit_uit::WantKind::Sketch(kind) => WantKind::Sketch(match kind {
            wit_uit::SketchKind::Point => SketchKind::Point,
            wit_uit::SketchKind::Curve => SketchKind::Curve,
            wit_uit::SketchKind::Midpoint => SketchKind::Midpoint,
            wit_uit::SketchKind::Quadrant => SketchKind::Quadrant,
            wit_uit::SketchKind::Text => SketchKind::Text,
            wit_uit::SketchKind::Note => SketchKind::Note,
            wit_uit::SketchKind::Dimension => SketchKind::Dimension,
            wit_uit::SketchKind::Badge => SketchKind::Badge,
            wit_uit::SketchKind::Axis => SketchKind::Axis,
        }),
        wit_uit::WantKind::Contour => WantKind::Contour,
        wit_uit::WantKind::Place(place) => WantKind::Place(match place {
            wit_uit::PlaceKind::Sheet => PlaceKind::Sheet,
            wit_uit::PlaceKind::Space => PlaceKind::Space,
        }),
    }
}

fn wants_in(wants: &wit_uit::Wants) -> Wants {
    Wants {
        kinds: wants.kinds.iter().map(|kind| want_in(*kind)).collect(),
        scope: match wants.scope {
            wit_uit::PickScope::InContext => PickScope::InContext,
            wit_uit::PickScope::AnyVisible => PickScope::AnyVisible,
        },
    }
}

/// When a part of a plugin's tool is shown: the disjunctive form of the package made the program's tree again (any
/// clause, each clause all its atoms, an atom that must fail a `not`).
fn shown_in(shown: &wit_uit::Shown) -> Option<Shown> {
    match shown {
        wit_uit::Shown::Always => Some(Shown::Always),
        wit_uit::Shown::When(clauses) => {
            let any = clauses
                .iter()
                .map(|clause| {
                    let all = clause.all.iter().map(atom_in).collect::<Option<Vec<Condition>>>()?;
                    Some(Condition::All(all))
                })
                .collect::<Option<Vec<Condition>>>()?;
            Some(Shown::When(Condition::Any(any)))
        }
    }
}

fn atom_in(atom: &wit_uit::ConditionAtom) -> Option<Condition> {
    let test = match &atom.test {
        wit_uit::ConditionTest::Mode(mode) => Condition::Mode(ModeIs {
            group: ModeKey::new(&mode.group).ok()?,
            choice: ChoiceKey::new(&mode.choice).ok()?,
        }),
        wit_uit::ConditionTest::Switch(switch) => {
            Condition::Switch(SwitchIs { key: SwitchKey::new(&switch.key).ok()?, is: lit_in(switch.is) })
        }
        wit_uit::ConditionTest::Filled(slot) => Condition::Filled(SlotKey::new(slot).ok()?),
        wit_uit::ConditionTest::Empty(slot) => Condition::Empty(SlotKey::new(slot).ok()?),
        wit_uit::ConditionTest::Editing(kind) => Condition::Editing(match kind {
            wit_uit::EditingKind::New => EditingKind::New,
            wit_uit::EditingKind::Existing => EditingKind::Existing,
        }),
    };
    Some(match atom.sense {
        wit_uit::Sense::Holds => test,
        wit_uit::Sense::Fails => Condition::Not(Box::new(test)),
    })
}
