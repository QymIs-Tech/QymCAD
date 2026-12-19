//! The panel of joints of the Assembly, as data: the start of a joint, the grounding of each part of the assembly
//! worked in, the connectors made on their own and the one list of what holds the assembly together - its joints, its
//! mates and its relations in the order they were made, each by its name, its kind and the parts it joins - and the
//! stops of each joint's freedoms to put the freedom on. The one job owned here: what the panel lists and what a row of
//! it asks; which joints and mates an assembly shows is the document's one rule ([`joint_acts_in`],
//! [`mate_acts_in`]), so the panel lists what the solve of that assembly holds and nothing else.
//!
//! Under the list, what the last solve left says itself: a rule that could not enter the solve, with why; a rule that
//! argues with the others (its freedoms cannot be counted then); for a joint, the freedoms the whole stack of joints
//! leaves the part it drives and whether a freedom stands at its stop. The clashes of the assembly are counted while
//! the switch of the path bar asks for them. All of it is read from the facts of the derived data
//! ([`qymcad_ops::DerivedFacts::rule_state`], [`qymcad_ops::DerivedFacts::freedom`],
//! [`qymcad_ops::DerivedFacts::clashes`]), the facts a tool reads too.
//!
//! A row picked reopens what it names in its tool (a joint, a mate, a relation, a connector), as a double click in the
//! tree does, and the cross of its row deletes it; a part of the grounding list picked is fixed or freed. A stop
//! pressed drives the freedom at its limit, as the limit is typed (a formula stays one): a mechanism with limits is
//! looked at at its ends, where it meets its neighbours.

use qymcad_doc::Nest;
use qymcad_doc::{
    AnyId, AssemblyRule, ComponentRec, ConnectorLife, ConnectorRec, DocView, Id, ItemRef, JointRec, JointSlot,
    JointValue, MateKind, RelationSlot, SlotRole, ValueKey, display_name, joint_kind_name, joint_parts, mate_parts,
    rules_in,
};
use qymcad_notice::Notice;
use qymcad_ops::{AssemblyOp, ClashFacts, DerivedFacts, OpRequest, RuleState, SetValue, ValueOp, slot_frees};
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Said, Tone, key};
use qymcad_pick::WantKind;
use qymcad_scheme::Role;
use qymcad_tool::{
    BenchAsk, BenchView, IconId, IconRef, ItemButton, ItemChoice, ItemDelete, ItemGlyph, ItemLit, ItemSaid, ListCarry,
    ListItem, ListPicked, ListRow, Lit, PathSwitchRef, ReopenTarget, RowCode, SwitchKey, TintedRow, ToolRequest, UiRow,
};

use crate::common::{KitFault, Solved, assembly_worked_in, at_stop, bench, slot_number, slot_of_number, slot_reading};
use crate::declared::INTERFERENCE;

/// The list of the parts grounded or free.
const GROUNDING: &str = "grounding";
/// The list of the connectors made on their own.
const CONNECTORS: &str = "connectors";
/// The list of the joints, mates and relations.
const RULES: &str = "rules";
/// The prefix of an item of a list: its place in the list follows it.
const ITEM: &str = "i";
/// The prefix of an entry that puts a freedom on a stop: the joint's place among the rules, the slot and the stop
/// follow it.
const STOP: &str = "stop";

/// The names the panel answers events by, checked once when the workbench is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PanelRows {
    /// The list of the parts grounded or free.
    grounding: RowCode,
    /// The list of the connectors.
    connectors: RowCode,
    /// The list of the joints, mates and relations.
    rules: RowCode,
}

impl PanelRows {
    /// The names of the lists of the panel.
    pub(crate) fn new() -> Result<PanelRows, KitFault> {
        Ok(PanelRows {
            grounding: RowCode::new(GROUNDING)?,
            connectors: RowCode::new(CONNECTORS)?,
            rules: RowCode::new(RULES)?,
        })
    }
}

/// What reopens a rule in its tool.
fn reopen(rule: AssemblyRule) -> ReopenTarget {
    match rule {
        AssemblyRule::Joint(id) => ReopenTarget::Joint(id),
        AssemblyRule::Mate(id) => ReopenTarget::Mate(id),
        AssemblyRule::Relation(id) => ReopenTarget::Relation(id),
    }
}

/// The parts standing directly in the assembly `at`, in their order.
fn children(doc: DocView<'_>, at: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
    doc.components().children(at).map(|c| c.id).collect()
}

/// The connectors made on their own on a part standing in the assembly `at`, at any depth, in the order made. A
/// connector made for a joint or a mate is that rule's own and is reached through it.
fn connectors(doc: DocView<'_>, at: Id<ComponentRec>) -> Vec<Id<ConnectorRec>> {
    doc.connectors()
        .iter()
        .filter(|c| c.life == ConnectorLife::Standalone && doc.components().within(Nest { inner: c.owner, outer: at }))
        .map(|c| c.id)
        .collect()
}

/// A rule's kind, its icon and the parts it joins.
struct Shown {
    kind: Phrase,
    icon: IconId,
    parts: Vec<Id<ComponentRec>>,
}

/// What a row of a rule shows of it; `None` for a record gone.
fn shown(doc: DocView<'_>, rule: AssemblyRule) -> Option<Shown> {
    Some(match rule {
        AssemblyRule::Joint(id) => {
            let joint = doc.joint(id)?;
            Shown { kind: joint_kind_name(joint.kind), icon: IconId::AssemblyJoint, parts: joint_parts(doc, joint) }
        }
        AssemblyRule::Mate(id) => {
            let mate = doc.mate(id)?;
            let icon = match mate.kind {
                MateKind::Group { .. } => IconId::AssemblyGroup,
                MateKind::Width(_) => IconId::AssemblyWidth,
                MateKind::Tangent(_) => IconId::AssemblyTangent,
            };
            Shown { kind: qymcad_doc::mate_kind_name(&mate.kind), icon, parts: mate_parts(doc, mate) }
        }
        AssemblyRule::Relation(id) => {
            let relation = doc.relation(id)?;
            let mut parts = Vec::new();
            for joint in [relation.first.joint, relation.second.joint].iter().filter_map(|j| doc.joint(*j)) {
                for part in joint_parts(doc, joint) {
                    if !parts.contains(&part) {
                        parts.push(part);
                    }
                }
            }
            Shown { kind: qymcad_doc::relation_kind_name(relation.kind), icon: IconId::AssemblyRelation, parts }
        }
    })
}

/// The code of the item at `place` of a list.
fn item_code(place: usize) -> Option<RowCode> {
    RowCode::numbered(ITEM, u64::try_from(place).ok()?)
}

/// The place an item of a list names.
fn item_place(item: &RowCode) -> Option<usize> {
    usize::try_from(item.number(ITEM)?).ok()
}

/// A stop of a freedom: its lower or its upper limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// The lower limit.
    Lower,
    /// The upper limit.
    Upper,
}

impl Stop {
    /// Both stops.
    const ALL: [Stop; 2] = [Stop::Lower, Stop::Upper];

    /// Its code in the code of its button.
    fn code(self) -> &'static str {
        match self {
            Stop::Lower => "lo",
            Stop::Upper => "up",
        }
    }

    /// The words of its button.
    fn word(self) -> Key {
        match self {
            Stop::Lower => key!("jp-limit-lower"),
            Stop::Upper => key!("jp-limit-upper"),
        }
    }
}

/// THE BUTTON OF THE STOPS of a joint with a limit set, on its row, as the released row offered them: one menu, an
/// entry per stop a freedom has ("to the lower stop", "to the upper stop"), each with the freedom it is of where the
/// joint has stops on more than one; `None` for a joint with no limit.
fn stop_menu(place: usize, joint: &JointRec) -> Option<ItemButton> {
    let limited: Vec<JointSlot> = JointSlot::ALL
        .into_iter()
        .filter(|slot| slot_frees(joint.kind, *slot))
        .filter(|slot| {
            let limits = &joint.slots.get(*slot).limits;
            limits.min.is_some() || limits.max.is_some()
        })
        .collect();
    let mut menu = Vec::new();
    for slot in &limited {
        let limits = &joint.slots.get(*slot).limits;
        let has = |stop: Stop| match stop {
            Stop::Lower => limits.min.is_some(),
            Stop::Upper => limits.max.is_some(),
        };
        for stop in Stop::ALL.into_iter().filter(|stop| has(*stop)) {
            let Ok(code) = RowCode::new(&format!("{STOP}-{place}-{}-{}", slot_number(*slot), stop.code())) else {
                continue;
            };
            let words = match limited.len() {
                1 => Phrase::new(stop.word()),
                _ => Phrase::new(key!("jp-stop-of-slot"))
                    .with("stop", Arg::Phrase(Box::new(Phrase::new(stop.word()))))
                    .with(
                        "slot",
                        Arg::Phrase(Box::new(Phrase::new(crate::all::joint::slot_caption(joint.kind, *slot)))),
                    ),
            };
            menu.push(ItemChoice { code, words, hint: Some(Phrase::new(key!("jp-apply-limit-hint"))) });
        }
    }
    (!menu.is_empty()).then(|| ItemButton { glyph: ItemGlyph::Stop, hint: Phrase::new(key!("jp-apply-limit")), menu })
}

/// The rows of the panel below the start of a joint, for the assembly `at`.
pub(crate) fn rows(view: &BenchView<'_>, names: &PanelRows, at: Id<ComponentRec>, new_connector: UiRow) -> Vec<UiRow> {
    let doc = view.doc;
    let all = rules_in(doc, at);
    let mut rows = Vec::new();
    rows.extend(clashes(view, at));
    let parts = children(doc, at);
    if !parts.is_empty() {
        rows.push(UiRow::Line);
        rows.push(UiRow::Heading(Phrase::new(key!("jp-grounding"))));
    }
    let items = parts
        .iter()
        .enumerate()
        .filter_map(|(place, part)| {
            // a grounded part stands lit behind a closed lock, a free one plain behind an open lock, as the released
            // list drew a grounded part apart from a free one by its glyph (`ph::ANCHOR` / `ph::ANCHOR_SIMPLE`): the
            // state is read off the list at a glance, and a click fixes or frees it
            let grounded =
                doc.component(*part).is_some_and(|component| component.grounding == qymcad_doc::Grounding::Grounded);
            Some(ListItem {
                id: item_code(place)?,
                text: Phrase::new(key!("jp-part-row"))
                    .with("name", qymcad_doc::display_name_arg(&doc, AnyId::Component(*part))),
                icon: Some(IconRef::Glyph(if grounded { ItemGlyph::Lock } else { ItemGlyph::LockOpen })),
                about: Some(AnyId::Component(*part)),
                delete: ItemDelete::Kept,
                lit: if grounded { ItemLit::Lit } else { ItemLit::Plain },
                extras: qymcad_tool::ItemExtras {
                    hint: Some(Phrase::new(key!("jp-grounding-hint"))),
                    ..qymcad_tool::ItemExtras::default()
                },
            })
        })
        .collect();
    rows.push(UiRow::List(ListRow {
        id: names.grounding.clone(),
        items,
        picks: vec![WantKind::Body],
        carry: ListCarry::Fixed,
        search: None,
        heads: None,
    }));
    // a grounding that does not hold is said under the list, as released: a part grounded inside a sub-assembly a
    // joint moves travels with it (measured on a machine: a frame part grounded in the X beam went 100 mm with it)
    let lying = qymcad_notice::grounded_inside_moving(doc);
    if !parts.is_empty() && !lying.is_empty() {
        let names = Arg::names(lying.iter().map(|part| display_name(&doc, AnyId::Component(*part))));
        rows.push(UiRow::Tinted(TintedRow {
            role: Role::Hint,
            words: Phrase::new(key!("jp-grounded-inside-moving")).with("list", names),
            hint: Some(Phrase::new(key!("jp-grounded-inside-moving-hint"))),
        }));
    }
    rows.push(UiRow::Line);
    rows.push(new_connector);
    let items = connectors(doc, at)
        .into_iter()
        .enumerate()
        .filter_map(|(place, id)| {
            let connector = doc.connector(id)?;
            let held = doc.standing_on(id).len();
            let connector_name = qymcad_doc::display_name_arg(&doc, AnyId::Connector(id));
            let part = qymcad_doc::display_name_arg(&doc, AnyId::Component(connector.owner));
            // "name - part", and how many mates it holds weak after it where it holds some, as the released row read
            let text = Phrase::new(key!("jp-conn-row")).with("name", connector_name).with("part", part);
            let note = (held > 0).then(|| Phrase::new(key!("j-conn-users")).with("n", Arg::count(held)));
            Some(ListItem {
                id: item_code(place)?,
                text,
                icon: None,
                about: Some(AnyId::Connector(id)),
                delete: ItemDelete::Offered,
                lit: ItemLit::Plain,
                extras: qymcad_tool::ItemExtras { note, ..qymcad_tool::ItemExtras::default() },
            })
        })
        .collect();
    rows.push(UiRow::List(ListRow {
        id: names.connectors.clone(),
        items,
        picks: Vec::new(),
        carry: ListCarry::Fixed,
        search: None,
        heads: None,
    }));
    let items = rule_items(view, &all);
    rows.push(UiRow::List(ListRow {
        id: names.rules.clone(),
        items,
        picks: Vec::new(),
        carry: ListCarry::Fixed,
        search: None,
        heads: None,
    }));
    for rule in &all {
        rows.extend(states(view, *rule));
    }
    rows
}

/// The records that stand lit as picked: those selected and those the tool in hand holds in its slots - the row of a
/// joint in the list and its glyph in the view read it alike, as the released row and glyph of a joint picked, held or
/// taken by the relation stood lit.
pub(crate) fn picked_or_held(view: &BenchView<'_>) -> Vec<AnyId> {
    view.selection
        .items()
        .iter()
        .filter_map(|picked| if let ItemRef::Record(id) = picked.item { Some(id) } else { None })
        .chain(view.held.iter().copied())
        .collect()
}

/// THE ROWS OF THE RULES of the list: each its name, its kind and parts weak after it (a relation its ratio too); a
/// joint lit while it is picked or held by the tool in hand, as the released row of a joint picked, held or taken by
/// the relation stood lit (a mate or a relation stands plain, as released).
fn rule_items(view: &BenchView<'_>, all: &[AssemblyRule]) -> Vec<ListItem> {
    let doc = view.doc;
    let picked_rules = picked_or_held(view);
    all.iter()
        .enumerate()
        .filter_map(|(place, rule)| {
            let seen = shown(doc, *rule)?;
            // the name, and weak after it what it is and what it ties, as the released row read; a relation its ratio
            // too
            let text = Phrase::new(key!("jp-mate-row")).with("name", qymcad_doc::display_name_arg(&doc, rule.id()));
            let parts =
                joined(seen.parts.iter().map(|part| qymcad_doc::display_name_arg(&doc, AnyId::Component(*part))));
            let kind = Arg::Phrase(Box::new(seen.kind));
            let note = match ratio_of(view, *rule) {
                Some(ratio) => Phrase::new(key!("jp-mate-kind-parts-ratio"))
                    .with("kind", kind)
                    .with("parts", parts)
                    .with("what", Arg::Phrase(Box::new(Phrase::new(ratio.what))))
                    .with("value", Arg::Number(Measure { value: ratio.value, precision: Precision::Thousandths })),
                None => Phrase::new(key!("jp-mate-kind-parts")).with("kind", kind).with("parts", parts),
            };
            Some(ListItem {
                id: item_code(place)?,
                text,
                icon: Some(IconRef::Builtin(seen.icon)),
                about: Some(rule.id()),
                delete: ItemDelete::Offered,
                // a joint picked stands lit; a mate or a relation stays plain, as released
                lit: match rule {
                    AssemblyRule::Joint(_) if picked_rules.contains(&rule.id()) => ItemLit::Lit,
                    AssemblyRule::Joint(_) | AssemblyRule::Mate(_) | AssemblyRule::Relation(_) => ItemLit::Plain,
                },
                extras: qymcad_tool::ItemExtras {
                    note: Some(note),
                    said: said_of(view, *rule),
                    button: match rule {
                        AssemblyRule::Joint(id) => doc.joint(*id).and_then(|joint| stop_menu(place, joint)),
                        AssemblyRule::Mate(_) | AssemblyRule::Relation(_) => None,
                    },
                    ..qymcad_tool::ItemExtras::default()
                },
            })
        })
        .collect()
}

/// Names joined by "<->", as the released row of a rule joined the parts it ties: the first two, then each next after
/// them.
fn joined(names: impl Iterator<Item = Arg>) -> Arg {
    names
        .reduce(|before, next| {
            Arg::Phrase(Box::new(Phrase::new(key!("jp-parts-joined")).with("a", before).with("b", next)))
        })
        .unwrap_or(Arg::Text(String::new()))
}

/// The number of a relation and what it means.
struct Ratio {
    what: Key,
    value: f64,
}

/// The number of the relation `rule` as the released row of a relation wrote it under: a ratio, or a travel per
/// revolution in mm ([`qymcad_doc::RelationKind::ratio_meaning`]); none for a joint or a mate, or a number not
/// evaluated.
fn ratio_of(view: &BenchView<'_>, rule: AssemblyRule) -> Option<Ratio> {
    let AssemblyRule::Relation(id) = rule else { return None };
    let relation = view.doc.relation(id)?;
    let what = match relation.kind.ratio_meaning() {
        qymcad_doc::RatioMeaning::Plain => key!("j-relation-ratio"),
        qymcad_doc::RatioMeaning::PerTurn => key!("j-relation-per-turn"),
    };
    let value = view.evaluation.number(&ValueKey::Relation(id)).ok()?;
    Some(Ratio { what, value })
}

/// THE CONFLICT OF THE JOINTS OF `at`, said under the title of the panel: some rule that cannot hold with the others.
pub(crate) fn conflict(view: &BenchView<'_>, at: Id<ComponentRec>) -> Option<UiRow> {
    rules_in(view.doc, at)
        .iter()
        .any(|rule| view.facts.rule_state(rule.id()) == RuleState::Conflict)
        .then(|| UiRow::Say(Notice { tone: Tone::Error, phrase: Phrase::new(key!("jp-conflict")) }))
}

/// A rule's words, said of it by its name: "Joint 1: ...".
fn of_rule(doc: DocView<'_>, rule: AssemblyRule, said: Phrase) -> Phrase {
    Phrase::new(key!("jp-rule-said"))
        .with("name", qymcad_doc::display_name_arg(&doc, rule.id()))
        .with("said", Arg::Phrase(Box::new(said)))
}

/// WHY A RULE OF THE ASSEMBLY COULD NOT ENTER THE SOLVE, in red, in the released program's words with what to do
/// under the pointer: a joint whose connector is gone from the document (`j-fault-connector-lost`), whose end stands
/// on geometry gone (`j-fault-anchor-lost`), whose anchor is on a part moving inside the assembly
/// (`j-fault-anchor-on-moving-part`); any other by its refusal. `None` while the rule entered the solve. What its row
/// of the panel and the plate of the joint reopened both say, as the released bar and list spoke from one source
/// (`joint_faults`).
pub(crate) fn fault_said(doc: DocView<'_>, facts: &dyn DerivedFacts, rule: AssemblyRule) -> Option<ItemSaid> {
    let RuleState::Fault(refusal) = facts.rule_state(rule.id()) else { return None };
    let ends = match rule {
        AssemblyRule::Joint(id) => doc.joint(id).map(|joint| [joint.first, joint.second]),
        AssemblyRule::Mate(_) | AssemblyRule::Relation(_) => None,
    };
    let gone = ends.is_some_and(|ends| ends.iter().any(|end| doc.connector(*end).is_none()));
    let lost = ends.is_some_and(|ends| ends.iter().any(|end| facts.connector_frame(*end).is_none()));
    let phrase = refusal.phrase();
    let moving = phrase.key == qymcad_phrase::MessageKey::Builtin(key!("j-anchor-on-moving-part-refused"));
    let error = |words, hint| ItemSaid {
        notice: Notice { tone: Tone::Error, phrase: Phrase::new(words) },
        hint: Some(Phrase::new(hint)),
    };
    // a connector gone from the document, an anchor whose geometry does not resolve, an anchor on a part moving inside
    // the assembly: each with what to do, as the released `joint_faults` said them
    Some(if gone {
        error(key!("j-fault-connector-lost"), key!("j-fault-connector-lost-hint"))
    } else if lost {
        error(key!("j-fault-anchor-lost"), key!("j-fault-anchor-lost-hint"))
    } else if moving {
        error(key!("j-fault-anchor-on-moving-part"), key!("j-fault-anchor-on-moving-part-hint"))
    } else {
        ItemSaid { notice: Notice { tone: Tone::Error, phrase }, hint: None }
    })
}
/// THE STATE OF A RULE in words on its row, as the released row said it after the kind and the parts: a rule that
/// could not enter the solve says why in red, a joint whose end lost its geometry with what to do under the pointer;
/// one the others leave unsatisfied says so in red; a joint that holds with a freedom at its stop says so, why under
/// the pointer.
fn said_of(view: &BenchView<'_>, rule: AssemblyRule) -> Vec<ItemSaid> {
    let doc = view.doc;
    if let Some(said) = fault_said(doc, view.facts, rule) {
        return vec![said];
    }
    if view.facts.rule_state(rule.id()) == RuleState::Conflict {
        return vec![ItemSaid {
            notice: Notice { tone: Tone::Error, phrase: Phrase::new(key!("jp-dof-conflict")) },
            hint: None,
        }];
    }
    let AssemblyRule::Joint(id) = rule else { return Vec::new() };
    let Some(joint) = doc.joint(id) else { return Vec::new() };
    let solved = Solved { facts: view.facts, evaluation: view.evaluation };
    let stopped = JointSlot::ALL.into_iter().filter(|slot| slot_frees(joint.kind, *slot)).any(|slot| {
        slot_reading(solved, id, slot, joint.kind)
            .is_some_and(|reading| at_stop(solved, reading, RelationSlot { joint: id, slot }))
    });
    if stopped {
        let notice = Notice { tone: Tone::Info, phrase: Phrase::new(key!("jp-at-limit")) };
        vec![ItemSaid { notice, hint: Some(Phrase::new(key!("jp-at-limit-hint"))) }]
    } else {
        Vec::new()
    }
}

/// What the last solve left of a joint that holds, under the list, by its name: the freedoms the whole stack of joints
/// leaves the part it drives (its second end's), in the colour of the state.
fn states(view: &BenchView<'_>, rule: AssemblyRule) -> Vec<UiRow> {
    let doc = view.doc;
    if !matches!(view.facts.rule_state(rule.id()), RuleState::Holds | RuleState::NotDerived) {
        return Vec::new();
    }
    let AssemblyRule::Joint(id) = rule else { return Vec::new() };
    let Some(joint) = doc.joint(id) else { return Vec::new() };
    let driven = doc.connector(joint.second).map(|connector| connector.owner);
    let Some(freedom) = driven.and_then(|part| view.facts.freedom(part)) else { return Vec::new() };
    // in the colour of the state, as the released line was drawn: defined in the colour of a good state, free in that
    // of a shape not yet defined
    let (colour, state) =
        if freedom == 0 { (Role::Ok, key!("jp-defined")) } else { (Role::Underdefined, key!("jp-underdefined")) };
    let said = Phrase::new(key!("jp-dof"))
        .with("d", Arg::count(freedom))
        .with("state", Arg::Phrase(Box::new(Phrase::new(state))));
    vec![UiRow::Tinted(TintedRow { role: colour, words: of_rule(doc, rule, said), hint: None })]
}

/// THE BODIES OF THE CLASHES PAINTED in the colour of a clash, while the switch of the path bar asks for them and an
/// assembly is worked in: the scene's one door ([`qymcad_scene::clash_looks`]) over the facts the count reads.
pub(crate) fn clash_looks(view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
    let (Ok(bench), Ok(key)) = (bench(), SwitchKey::new(INTERFERENCE)) else { return Vec::new() };
    if view.switches.lit(&PathSwitchRef { bench, key }) != Some(Lit::On) {
        return Vec::new();
    }
    let Some(at) = assembly_worked_in(view.doc, view.context) else { return Vec::new() };
    qymcad_scene::clash_looks(&view.facts.clashes(at))
}

/// The clashes of the assembly `at`, counted while the switch of the path bar asks for them: how many pairs of bodies
/// of different parts go into each other, that the kernel is measuring them, or why it could not.
fn clashes(view: &BenchView<'_>, at: Id<ComponentRec>) -> Vec<UiRow> {
    let (Ok(bench), Ok(key)) = (bench(), SwitchKey::new(INTERFERENCE)) else { return Vec::new() };
    if view.switches.lit(&PathSwitchRef { bench, key }) != Some(Lit::On) {
        return Vec::new();
    }
    let notice = match view.facts.clashes(at) {
        // said only where parts cross, in red, as the released line under the switch said it; none found, nothing said
        ClashFacts::Measured(found) if found.is_empty() => return Vec::new(),
        ClashFacts::Measured(found) => Notice {
            tone: Tone::Error,
            phrase: Phrase::new(key!("tree-interference-n")).with("n", Arg::count(found.len())),
        },
        ClashFacts::Measuring => Notice { tone: Tone::Info, phrase: Phrase::new(key!("asm-interference-measuring")) },
        ClashFacts::Refused(refusal) => Notice::of(&refusal),
        ClashFacts::NotDerived => return Vec::new(),
    };
    vec![UiRow::Say(notice)]
}

/// What an item of a list of the panel names.
enum Listed {
    /// A part of the grounding list.
    Part(Id<ComponentRec>),
    /// A connector made on its own.
    Connector(Id<ConnectorRec>),
    /// A joint, a mate or a relation.
    Rule(AssemblyRule),
}

/// The record an item of a list of the panel names, read from the lists as they stand in the assembly worked in.
fn listed(view: &BenchView<'_>, names: &PanelRows, chosen: &ListPicked) -> Option<Listed> {
    let doc = view.doc;
    let at = assembly_worked_in(doc, view.context)?;
    let place = item_place(&chosen.item)?;
    let list = &chosen.row;
    if *list == names.grounding {
        Some(Listed::Part(*children(doc, at).get(place)?))
    } else if *list == names.connectors {
        Some(Listed::Connector(*connectors(doc, at).get(place)?))
    } else if *list == names.rules {
        Some(Listed::Rule(*rules_in(doc, at).get(place)?))
    } else {
        None
    }
}

/// What a click on an item of a list of the panel asks: a part fixed or freed, a connector reopened in its tool, a rule
/// picked - for the tool in hand, or selected - as the released list took a joint clicked: the relation in hand took
/// it, else it was held (`PropsAsk::RelationPick`, `hold_joint`); a double click reopened it ([`opened`]).
pub(crate) fn picked(view: &BenchView<'_>, names: &PanelRows, chosen: &ListPicked) -> Vec<BenchAsk> {
    match listed(view, names, chosen) {
        // the same door and the same words as the ground tool's click
        Some(Listed::Part(part)) => crate::all::ground::grounding_turned(view.doc, part)
            .map_or_else(Vec::new, |turned| vec![BenchAsk::Operation(turned.request), BenchAsk::Say(turned.said)]),
        Some(Listed::Connector(connector)) => {
            vec![BenchAsk::Tool(ToolRequest::Reopen(ReopenTarget::Connector(connector)))]
        }
        Some(Listed::Rule(rule)) => vec![BenchAsk::Pick(rule.id())],
        None => Vec::new(),
    }
}

/// What a double click on an item of a list of the panel asks: a rule reopened in its tool, as the released double
/// click on a joint's row opened it for editing (`PropsAsk::EditJoint`); a part or a connector asks nothing more than
/// its click did.
pub(crate) fn opened(view: &BenchView<'_>, names: &PanelRows, chosen: &ListPicked) -> Option<BenchAsk> {
    match listed(view, names, chosen)? {
        Listed::Part(_) | Listed::Connector(_) => None,
        Listed::Rule(rule) => Some(BenchAsk::Tool(ToolRequest::Reopen(reopen(rule)))),
    }
}

/// What the cross of an item of a list of the panel asks: the connector or the rule it names deleted, through the
/// document's one door, so a connector a joint stands on is refused with the joints that hold it. A part of the
/// grounding list offers no delete: a part is deleted from the tree, with what stands in it.
pub(crate) fn deleted(view: &BenchView<'_>, names: &PanelRows, chosen: &ListPicked) -> Option<BenchAsk> {
    let op = match listed(view, names, chosen)? {
        Listed::Part(_) => return None,
        Listed::Connector(connector) => AssemblyOp::DeleteConnector(connector),
        Listed::Rule(rule) => AssemblyOp::delete_rule(rule),
    };
    Some(BenchAsk::Operation(OpRequest::Assembly(op)))
}

/// What an entry of the stops picked asks: the freedom driven at that limit, as the limit is typed.
pub(crate) fn stop_pressed(view: &BenchView<'_>, button: &RowCode) -> Option<BenchAsk> {
    let doc = view.doc;
    let at = assembly_worked_in(doc, view.context)?;
    let mut parts = button.as_str().strip_prefix(STOP)?.strip_prefix('-')?.split('-');
    let place: usize = parts.next()?.parse().ok()?;
    let slot = slot_of_number(parts.next()?.parse().ok()?)?;
    let stop_part = parts.next()?;
    let stop = Stop::ALL.into_iter().find(|stop| stop.code() == stop_part)?;
    let AssemblyRule::Joint(id) = *rules_in(doc, at).get(place)? else { return None };
    let limits = &doc.joint(id)?.slots.get(slot).limits;
    let limit = match stop {
        Stop::Lower => limits.min.as_ref(),
        Stop::Upper => limits.max.as_ref(),
    }?;
    let key = ValueKey::Joint(JointValue { joint: id, slot, role: SlotRole::Drive });
    Some(BenchAsk::Operation(OpRequest::Value(ValueOp::SetValue(SetValue { key, input: limit.input().clone() }))))
}
