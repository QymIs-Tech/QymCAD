//! The bar and the box of the joint as data: the codes of its slots, modes, switches, presses and fields, and when
//! each is shown. The one job owned here: every part of the joint's spec that is a function of nothing but the kinds
//! of joint, written once, so the hooks read the codes from one record.
//!
//! What a joint of a kind takes is read from the one door of the operations ([`qymcad_ops::slot_takes`]): a value and
//! its lock are shown for every slot that takes a drive (the freedoms, and the turn and the gap of a rigid joint, which
//! are its settings), the limits for every slot that takes limits (a freedom), which no slot of a rigid joint is and
//! the turn of a slider is not.
//!
//! What a reopened joint shows of its record is read by its facts ([`Condition::Fact`]), set as the joint is reopened:
//! where on its anchor an end stands only for an anchor with a length along its axis, the secondary axis derived
//! again only for an end whose axis was picked, the drive from the root only for a joint of a subassembly, the play of
//! a freedom only where it has a range, the stop only while a freedom plays.

use qymcad_doc::{Axis3, ConnectorField, JointKind, JointSlot, RelationMotion, SlotRole};
use qymcad_ops::{JointEnd, slot_frees, slot_motion, slot_takes};
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    BoxCell, BoxField, BoxLayout, BoxOption, BoxRow, BoxSection, Condition, FactKey, FieldDefault, FieldKey, FieldSpec,
    Lit, ModeChoice, ModeGroup, ModeIs, ModeKey, Need, OpField, Opens, PressKey, PressSpec, RowKind, SectionTitle,
    Shown, SlotKey, SlotSpec, SwitchKey, SwitchSpec, TitlePart,
};
use qymcad_tool::{GroupPlace, HeldFace, HeldFaces, ItemGlyph, NameReach, Naming, SwitchLook};

use super::super::connector::{EndRows, end_rows, points, roll_press};
use super::super::kit::{
    Chosen, ONE, SlotDraft, box_number, choices, editing, key_of, making, slot, when_fact, when_on,
};
use super::end_keys::EndKeys;
use crate::common::{KitFault, builtin, slot_number, slot_words};

/// The codes of one slot of the joint: its lock and its value, each limit's switch and value.
pub(super) struct SlotKeys {
    /// The slot of the joint.
    pub(super) slot: JointSlot,
    /// The value held while it is on.
    pub(super) lock: SwitchKey,
    /// The value.
    pub(super) drive: FieldKey,
    /// The lower limit held while it is on.
    pub(super) min_on: SwitchKey,
    /// The lower limit.
    pub(super) min: FieldKey,
    /// The upper limit held while it is on.
    pub(super) max_on: SwitchKey,
    /// The upper limit.
    pub(super) max: FieldKey,
}

/// A field of a number of a connector at one end.
pub(super) struct EndNumber<'a> {
    /// The field.
    pub(super) key: &'a FieldKey,
    /// The number of the connector.
    pub(super) field: ConnectorField,
    /// Its caption.
    caption: Key,
}

/// A setting of a reopened joint turned over by a press, as the released bar swapped the roles and flipped the axis
/// (`Opt::press`): the switch of the state, with no place of its own on the bar, and the press that turns it over.
pub(super) struct Turned {
    /// The switch of the state, read at Enter.
    pub(super) switch: SwitchKey,
    /// The press that turns it over.
    pub(super) press: PressKey,
    /// The words of the press.
    pub(super) word: Key,
    /// The words said under the pointer.
    pub(super) hint: Key,
    /// The glyph before the words.
    pub(super) glyph: ItemGlyph,
}

/// The presses that set the hold of a reopened joint, as the released box offered them at its foot.
pub(super) struct HoldPresses {
    /// Hold the arrangement as it stands: offered while the joint lines its connectors up.
    pub(super) hold: PressKey,
    /// Take the arrangement again as the parts stand now: offered while the joint holds one.
    pub(super) again: PressKey,
    /// Line the connectors up again: offered while the joint holds an arrangement.
    pub(super) line_up: PressKey,
}

/// The codes of the joint tool.
pub(super) struct Keys {
    /// The first anchor.
    pub(super) first: SlotKey,
    /// The second anchor.
    pub(super) second: SlotKey,
    /// The kind.
    pub(super) kind: ModeKey,
    /// The axis a slider travels along.
    pub(super) slide: ModeKey,
    /// Where on their anchors the new connectors stand.
    pub(super) point: ModeKey,
    /// The roles swapped.
    pub(super) swap: Turned,
    /// The main axis of the first end flipped.
    pub(super) flip: Turned,
    /// The side of a rigid joint between two faces: lit while the first face is turned to face the second.
    pub(super) side: SwitchKey,
    /// The new connectors stand at the origins of the parts clicked, not at the places clicked.
    pub(super) origin: SwitchKey,
    /// The arrangement as it stands held, the connectors not lined up.
    pub(super) as_built: SwitchKey,
    /// The arrangement of a joint held as built taken again as the parts stand now: set by its press at the foot of a
    /// reopened joint, a switch of the state with no place of its own on the bar.
    pub(super) again: SwitchKey,
    /// The presses at the foot of a reopened joint that set its hold: hold as it stands, take it again, line up.
    pub(super) holds: HoldPresses,
    /// The joint driven from the root too, not only from the assembly it stands in.
    pub(super) global: SwitchKey,
    /// The three slots.
    pub(super) slots: Vec<SlotKeys>,
    /// The first end.
    pub(super) end_a: EndKeys,
    /// The second end.
    pub(super) end_b: EndKeys,
    /// The fact of a joint of a subassembly, which may be driven from the root.
    pub(super) nested: FactKey,
    /// The fact of a joint whose two connectors stand on faces, which has a side to take.
    pub(super) faces: FactKey,
    /// The fact of a freedom playing.
    pub(super) playing: FactKey,
    /// The fact of a joint taken by the command that presets its kind (the key J), not by its button.
    pub(super) preset: FactKey,
    /// The fact of a joint made at the second click of this take and edited on: Esc takes it back.
    pub(super) made_here: FactKey,
    /// The fact of anchor A let go by a second click on its place, until an anchor is picked again.
    pub(super) let_go: FactKey,
    /// The fact of the pick of an axis put away by Esc, until the next pick.
    pub(super) axis_off: FactKey,
    /// The fact of an end picked anew put back by Esc, until the next pick.
    pub(super) end_back: FactKey,
    /// The fact of the side the joint stood on when reopened being face to face: what Esc puts the switch back to.
    pub(super) side_was: FactKey,
    /// The buttons that play a freedom, each of one slot.
    pub(super) plays: Vec<PlayKey>,
    /// The button that stops the play.
    pub(super) stop: PressKey,
}

/// A button that plays one slot's freedom over its range, in the words of what it moves.
pub(super) struct PlayKey {
    /// The slot.
    pub(super) slot: JointSlot,
    /// The words: a turn, a travel or a second travel.
    pub(super) moves: Moves,
    /// The button.
    pub(super) press: PressKey,
}

/// What a play moves, in the words of its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Moves {
    /// A turn.
    Turn,
    /// The first travel of the kind.
    Travel,
    /// The second travel of the kind.
    SecondTravel,
}

impl Moves {
    /// Every word, in the order of the bar.
    const ALL: [Moves; 3] = [Moves::Turn, Moves::Travel, Moves::SecondTravel];

    /// The code its button carries after the slot's.
    fn code(self) -> &'static str {
        match self {
            Moves::Turn => "angle",
            Moves::Travel => "travel",
            Moves::SecondTravel => "travel2",
        }
    }

    /// The words of its button.
    fn word(self) -> Key {
        match self {
            Moves::Turn => key!("j-anim-angle"),
            Moves::Travel => key!("j-anim-offset"),
            Moves::SecondTravel => key!("j-anim-offset2"),
        }
    }

    /// What a slot of a joint of `kind` moves, in these words: a turn; a travel, the second when a slot before it
    /// travels too; `None` for a slot that is no freedom of the kind.
    pub(super) fn of(kind: JointKind, slot: JointSlot) -> Option<Moves> {
        if !slot_frees(kind, slot) {
            return None;
        }
        match slot_motion(kind, slot)? {
            RelationMotion::Turn => Some(Moves::Turn),
            RelationMotion::Travel => {
                let before = JointSlot::ALL.iter().take_while(|one| **one != slot);
                let travels = before.filter(|one| slot_motion(kind, **one) == Some(RelationMotion::Travel)).count();
                Some(if travels == 0 { Moves::Travel } else { Moves::SecondTravel })
            }
        }
    }
}

/// The codes of one slot.
struct SlotCodes {
    slot: JointSlot,
    lock: &'static str,
    drive: &'static str,
    min_on: &'static str,
    min: &'static str,
    max_on: &'static str,
    max: &'static str,
}

impl SlotKeys {
    fn new(codes: &SlotCodes) -> Result<SlotKeys, KitFault> {
        Ok(SlotKeys {
            slot: codes.slot,
            lock: SwitchKey::new(codes.lock)?,
            drive: FieldKey::new(codes.drive)?,
            min_on: SwitchKey::new(codes.min_on)?,
            min: FieldKey::new(codes.min)?,
            max_on: SwitchKey::new(codes.max_on)?,
            max: FieldKey::new(codes.max)?,
        })
    }
}

impl Keys {
    pub(super) fn new() -> Result<Keys, KitFault> {
        let slot = |codes: SlotCodes| SlotKeys::new(&codes);
        Ok(Keys {
            first: SlotKey::new("first")?,
            second: SlotKey::new("second")?,
            kind: ModeKey::new(super::KIND)?,
            slide: ModeKey::new(super::SLIDE)?,
            point: ModeKey::new("point")?,
            swap: Turned {
                switch: SwitchKey::new("swap")?,
                press: PressKey::new("swap-roles")?,
                word: key!("jt-swap-roles"),
                hint: key!("jt-swap-roles-hint"),
                glyph: ItemGlyph::Swap,
            },
            flip: Turned {
                switch: SwitchKey::new("flip")?,
                press: PressKey::new("flip-axis")?,
                word: key!("jt-flip-axis"),
                hint: key!("jt-flip-axis-hint"),
                glyph: ItemGlyph::Flip,
            },
            side: SwitchKey::new("side")?,
            origin: SwitchKey::new("by-origin")?,
            as_built: SwitchKey::new("as-built")?,
            again: SwitchKey::new("as-built-again")?,
            holds: HoldPresses {
                hold: PressKey::new("hold")?,
                again: PressKey::new("hold-again")?,
                line_up: PressKey::new("line-up")?,
            },
            global: SwitchKey::new("global")?,
            slots: vec![
                slot(SlotCodes {
                    slot: JointSlot::First,
                    lock: "lock1",
                    drive: "drive1",
                    min_on: "min1-on",
                    min: "min1",
                    max_on: "max1-on",
                    max: "max1",
                })?,
                slot(SlotCodes {
                    slot: JointSlot::Second,
                    lock: "lock2",
                    drive: "drive2",
                    min_on: "min2-on",
                    min: "min2",
                    max_on: "max2-on",
                    max: "max2",
                })?,
                slot(SlotCodes {
                    slot: JointSlot::Third,
                    lock: "lock3",
                    drive: "drive3",
                    min_on: "min3-on",
                    min: "min3",
                    max_on: "max3-on",
                    max: "max3",
                })?,
            ],
            end_a: EndKeys::of(JointEnd::First)?,
            end_b: EndKeys::of(JointEnd::Second)?,
            nested: FactKey::new("nested")?,
            faces: FactKey::new("faces")?,
            playing: FactKey::new("playing")?,
            preset: FactKey::new("preset")?,
            let_go: FactKey::new("let-go")?,
            made_here: FactKey::new("made-here")?,
            axis_off: FactKey::new("axis-off")?,
            end_back: FactKey::new("end-back")?,
            side_was: FactKey::new("side-was")?,
            plays: plays()?,
            stop: PressKey::new("stop")?,
        })
    }

    /// The two ends, first then second.
    pub(super) fn ends(&self) -> Vec<&EndKeys> {
        vec![&self.end_a, &self.end_b]
    }
}

/// The buttons that play a freedom: one per slot and per word some kind gives the slot.
fn plays() -> Result<Vec<PlayKey>, KitFault> {
    let mut plays = Vec::new();
    for slot in JointSlot::ALL {
        for moves in Moves::ALL {
            if JointKind::ALL.iter().any(|kind| Moves::of(*kind, slot) == Some(moves)) {
                let code = format!("play{}-{}", slot_number(slot), moves.code());
                plays.push(PlayKey { slot, moves, press: PressKey::new(&code)? });
            }
        }
    }
    Ok(plays)
}

/// The kind set to one of the kinds `keep` holds for.
fn kinds_where(mode: &ModeKey, keep: impl Fn(JointKind) -> bool) -> Result<Condition, KitFault> {
    let mut any = Vec::new();
    for kind in JointKind::ALL.iter().copied().filter(|kind| keep(*kind)) {
        any.push(Condition::Mode(ModeIs { group: mode.clone(), choice: key_of(kind)? }));
    }
    Ok(Condition::Any(any))
}

/// The words of one end of a reopened joint, the tag of the end in each: the bar and the box show both ends at once.
struct EndWords {
    axis: Key,
    auto: Key,
    point: Key,
    turn: Key,
    x: Key,
    y: Key,
    z: Key,
}

/// The words of an end.
fn end_words(end: JointEnd) -> EndWords {
    match end {
        JointEnd::First => EndWords {
            axis: key!("j-axis-pick-a"),
            auto: key!("j-axis-auto-a"),
            point: key!("j-point-a"),
            turn: key!("j-turn-a"),
            x: key!("j-offset-x-a"),
            y: key!("j-offset-y-a"),
            z: key!("j-offset-z-a"),
        },
        JointEnd::Second => EndWords {
            axis: key!("j-axis-pick-b"),
            auto: key!("j-axis-auto-b"),
            point: key!("j-point-b"),
            turn: key!("j-turn-b"),
            x: key!("j-offset-x-b"),
            y: key!("j-offset-y-b"),
            z: key!("j-offset-z-b"),
        },
    }
}

/// A switch, off on a fresh take.
fn switch(key: &SwitchKey, word: Key, shown: Shown) -> SwitchSpec {
    SwitchSpec { look: SwitchLook::Tick, key: key.clone(), word: builtin(word), default: Lit::Off, shown, hint: None }
}

/// The lock of a freedom: closed while its value is set and held, open while free, each face with its words under the
/// pointer, as the released lock of a freedom.
fn lock(key: &SwitchKey, word: Key, shown: Shown) -> SwitchSpec {
    let faces = HeldFaces {
        on: HeldFace { glyph: ItemGlyph::Lock, tip: builtin(key!("j-value-set")) },
        off: HeldFace { glyph: ItemGlyph::LockOpen, tip: builtin(key!("j-value-free")) },
    };
    SwitchSpec { look: SwitchLook::Held(faces), ..switch(key, word, shown) }
}

/// The parts of the joint's spec that are not its head: modes, switches, presses, slots, fields.
pub(super) struct Parts {
    /// The modes.
    pub(super) modes: Vec<ModeGroup>,
    /// The switches.
    pub(super) switches: Vec<SwitchSpec>,
    /// The presses.
    pub(super) presses: Vec<PressSpec>,
    /// The slots.
    pub(super) slots: Vec<SlotSpec>,
    /// The fields.
    pub(super) fields: Vec<FieldSpec>,
}

/// The group of the joint's kinds, a list by the head of the bar, opening on rigid.
fn kind_group(keys: &Keys, kinds: Vec<ModeChoice>) -> Result<ModeGroup, KitFault> {
    Ok(ModeGroup {
        place: GroupPlace::Row,
        key: keys.kind.clone(),
        caption: Some(builtin(key!("j-kind"))),
        choices: kinds,
        default: key_of(JointKind::Rigid)?,
        shown: Shown::Always,
    })
}

/// The axis a slider travels along, beside the kind while the kind is a slider: Z, the normal of the first connector,
/// unless X or Y is chosen.
fn slide_group(keys: &Keys) -> Result<ModeGroup, KitFault> {
    Ok(ModeGroup {
        place: GroupPlace::Row,
        key: keys.slide.clone(),
        caption: Some(builtin(key!("j-slide"))),
        choices: choices::<Axis3>()?,
        default: key_of(qymcad_doc::slide_default())?,
        shown: Shown::When(kinds_where(&keys.kind, |kind| kind == JointKind::Slider)?),
    })
}

/// The switches of the bar of the joint before the locks of its freedoms: the side of a rigid one between two faces,
/// the anchors by origins of a new one, the hold as it stands, taken again, and the drive from the root - each with
/// the released words under the pointer where the released bar had them.
fn bar_switches(keys: &Keys) -> Result<Vec<SwitchSpec>, KitFault> {
    let rigid = kinds_where(&keys.kind, |kind| kind == JointKind::Rigid)?;
    Ok(vec![
        // the released box of a rigid joint between two faces (`popup.rs`: `j-flip-side`, `j-coplanar-hint`); a joint
        // held as it stands has no side to take
        SwitchSpec {
            hint: Some(builtin(key!("j-coplanar-hint"))),
            ..switch(
                &keys.side,
                key!("j-flip-side"),
                Shown::When(Condition::All(vec![
                    editing(),
                    rigid,
                    when_fact(&keys.faces),
                    Condition::Not(Box::new(when_on(&keys.as_built))),
                ])),
            )
        },
        // how the anchors are taken and the hold of a new joint, on its bar until both ends are picked: then the box
        // holds the hold at its foot, as the released bar of a joint picked showed its ends and no more
        SwitchSpec {
            hint: Some(builtin(key!("j-origin-hint"))),
            ..switch(&keys.origin, key!("j-origin"), Shown::When(picking(keys)))
        },
        SwitchSpec {
            hint: Some(builtin(key!("jt-as-built-hint"))),
            ..switch(&keys.as_built, key!("j-as-built"), Shown::When(picking(keys)))
        },
        switch(
            &keys.global,
            key!("j-drive-from-root"),
            Shown::When(Condition::All(vec![editing(), when_fact(&keys.nested)])),
        ),
    ])
}

/// The parts of the joint's spec, in the order of the bar: the kind and where the new connectors stand; the roles,
/// the flip, the hold, its taking again and the drive from the root; each slot's lock, then each slot's limits; each
/// end's axis, point and quarter turn.
///
/// # Errors
///
/// A code of the kinds' table that is no code.
pub(super) fn parts(keys: &Keys, kinds: Vec<ModeChoice>) -> Result<Parts, KitFault> {
    let mut modes = vec![
        kind_group(keys, kinds)?,
        slide_group(keys)?,
        points(
            &keys.point,
            key!("j-anchor"),
            // on the bar until both ends are picked; then each end shows where it stands in its section of the box
            Shown::When(Condition::All(vec![
                making(),
                Condition::Any(vec![when_fact(&keys.end_a.fresh), when_fact(&keys.end_b.fresh)]),
                picking(keys),
            ])),
        )?,
    ];
    let mut switches = bar_switches(keys)?;
    let mut fields = Vec::new();
    let mut limits = Vec::new();
    for one in &keys.slots {
        let words = slot_words(one.slot);
        let moved = kinds_where(&keys.kind, |kind| slot_takes(kind, one.slot, SlotRole::Drive))?;
        let bounded = kinds_where(&keys.kind, |kind| slot_takes(kind, one.slot, SlotRole::LimitMin))?;
        let moved = Condition::All(vec![moved, begun(keys)]);
        switches.push(lock(&one.lock, words.lock, Shown::When(moved.clone())));
        // its value, while nobody typed it, is where the solve left the slot ([`super::change::plate`])
        // the one value of the box a formula reads by name: its driver and name beside it
        fields.push(FieldSpec {
            default: FieldDefault::Derived,
            naming: Naming::Nameable(NameReach::Number),
            ..box_number(
                &one.drive,
                words.drive,
                OpField::Joint { slot: one.slot, role: SlotRole::Drive },
                // shown always, a free freedom reading where the solve left the part, as released (`popup.rs`)
                Shown::When(moved),
            )
        });
        limits.push(switch(&one.min_on, key!("j-min"), Shown::When(bounded.clone())));
        limits.push(switch(&one.max_on, key!("j-max"), Shown::When(bounded.clone())));
        fields.push(box_number(
            &one.min,
            key!("j-min"),
            OpField::Joint { slot: one.slot, role: SlotRole::LimitMin },
            Shown::When(Condition::All(vec![bounded.clone(), when_on(&one.min_on)])),
        ));
        fields.push(box_number(
            &one.max,
            key!("j-max"),
            OpField::Joint { slot: one.slot, role: SlotRole::LimitMax },
            Shown::When(Condition::All(vec![bounded, when_on(&one.max_on)])),
        ));
    }
    switches.extend(limits);
    let mut presses = Vec::new();
    let mut slots =
        vec![anchor(&keys.first, key!("jt-pick-anchor-a")), anchor(&keys.second, key!("j-pick-other-part"))];
    for end in keys.ends() {
        let words = end_words(end.end);
        modes.push(points(
            &end.point,
            words.point,
            Shown::When(Condition::All(vec![begun(keys), when_fact(&end.extent)])),
        )?);
        switches.push(switch(
            &end.auto,
            words.auto,
            Shown::When(Condition::All(vec![begun(keys), when_fact(&end.along)])),
        ));
        presses.push(roll_press(&end.roll, Shown::When(begun(keys))));
        switches.push(aim(end, begun(keys)));
        slots.extend(axis_slots(end, words.axis, begun(keys)));
        for one in end.numbers() {
            let shown = Condition::Any(vec![begun(keys), when_fact(&end.fresh)]);
            fields.push(box_number(one.key, one.caption, OpField::Connector(one.field), Shown::When(shown)));
        }
    }
    presses.extend(turn_presses(keys));
    presses.extend(play_presses(keys)?);
    presses.extend(hold_presses(keys));
    Ok(Parts { modes, switches, presses, slots, fields })
}

/// The released toggle "Pick axis" of an end (`popup.rs`: `conn_axis`), lit while the next click goes to its axis.
fn aim(end: &EndKeys, begun: Condition) -> SwitchSpec {
    SwitchSpec {
        hint: Some(builtin(key!("j-axis-pick-hint"))),
        look: SwitchLook::Pressed(ItemGlyph::Aim),
        ..switch(&end.aim, key!("j-axis-pick"), Shown::When(begun))
    }
}

/// The slots of an end of a reopened joint besides its anchor: its secondary axis, an edge or a face picked; and the
/// end as reopened, a connector never shown, so never filled by a pick nor by what was selected before.
fn axis_slots(end: &EndKeys, ask: Key, begun: Condition) -> [SlotSpec; 2] {
    let never = Condition::All(vec![editing(), Condition::Not(Box::new(editing()))]);
    [
        slot(SlotDraft {
            key: end.axis.clone(),
            ask,
            kinds: vec![WantKind::Face, WantKind::Edge],
            rows: Vec::new(),
            takes: ONE,
            need: Need::Optional,
            shown: Shown::When(begun),
        }),
        SlotSpec {
            before: qymcad_tool::TakesBefore::Never,
            ..slot(SlotDraft {
                key: end.was.clone(),
                ask,
                kinds: Vec::new(),
                rows: vec![RowKind::Connector],
                takes: ONE,
                need: Need::Optional,
                shown: Shown::When(never),
            })
        },
    ]
}

/// Whether a new joint still waits for an end: made, and not begun.
fn picking(keys: &Keys) -> Condition {
    Condition::All(vec![making(), Condition::Not(Box::new(begun(keys)))])
}

/// Whether a joint is begun: both anchors picked, or the joint reopened. A freedom's lock and value are offered only
/// then: the bar of a joint not begun holds what chooses the anchors, as the released program's did.
fn begun(keys: &Keys) -> Condition {
    Condition::Any(vec![
        editing(),
        Condition::All(vec![Condition::Filled(keys.first.clone()), Condition::Filled(keys.second.clone())]),
    ])
}

/// The swap of roles and the flip of the axis of a reopened joint: buttons of a glyph and words, with the released
/// words under the pointer (`bars.rs`: `ph::SWAP`, `ph::ARROWS_DOWN_UP`).
fn turn_presses(keys: &Keys) -> [PressSpec; 2] {
    [&keys.swap, &keys.flip].map(|turned| PressSpec {
        key: turned.press.clone(),
        word: builtin(turned.word),
        face: qymcad_tool::PressFace::IconWords(qymcad_tool::IconRef::Glyph(turned.glyph)),
        shown: Shown::When(begun(keys)),
        hint: Some(builtin(turned.hint)),
    })
}

/// The presses of the hold of a reopened joint, in the released words of its foot (`popup.rs`: "Hold as it stands",
/// else "Recapture" and "Line the mate connectors up").
fn hold_presses(keys: &Keys) -> Vec<PressSpec> {
    // by the hold the bar holds now, so the foot turns over at a press as the released foot did at its write
    let built = when_on(&keys.as_built);
    let lined = Condition::Not(Box::new(built.clone()));
    // the released hint of the press of the hold, on "Hold as it stands" and on "Recapture" alike, none on the line up
    // (`popup.rs`)
    let press = |key: &PressKey, word: Key, when: Condition| PressSpec {
        key: key.clone(),
        word: builtin(word),
        face: qymcad_tool::PressFace::Words,
        shown: Shown::When(Condition::All(vec![begun(keys), when])),
        hint: Some(builtin(key!("j-as-built-hint"))),
    };
    let holds = &keys.holds;
    vec![
        press(&holds.hold, key!("j-as-built"), lined),
        press(&holds.again, key!("j-as-built-again"), built.clone()),
        PressSpec { hint: None, ..press(&holds.line_up, key!("j-as-built-off"), built) },
    ]
}

/// The buttons of the play: each play of a slot, shown on a joint edited - a new one from its second click, which makes
/// it, as well as one reopened - of a kind its words fit, while nothing plays, as the released foot of a joint offered
/// it beside "Hold as it stands"; a freedom with no range says so at the press. The stop, shown while one plays.
/// Reported behaviour: a new joint offered no run until it was applied and reopened.
fn play_presses(keys: &Keys) -> Result<Vec<PressSpec>, KitFault> {
    let mut presses = Vec::new();
    for play in &keys.plays {
        let kinds = kinds_where(&keys.kind, |kind| Moves::of(kind, play.slot) == Some(play.moves))?;
        let still = Condition::Not(Box::new(when_fact(&keys.playing)));
        presses.push(PressSpec {
            key: play.press.clone(),
            word: builtin(play.moves.word()),
            face: qymcad_tool::PressFace::IconWords(qymcad_tool::IconRef::Glyph(ItemGlyph::Play)),
            shown: Shown::When(Condition::All(vec![editing(), kinds, still])),
            hint: Some(builtin(key!("j-anim-hint"))),
        });
    }
    presses.push(PressSpec {
        key: keys.stop.clone(),
        word: builtin(key!("j-anim-stop")),
        face: qymcad_tool::PressFace::Words,
        shown: Shown::When(when_fact(&keys.playing)),
        hint: None,
    });
    Ok(presses)
}

/// An anchor slot: a face, an edge or a vertex of a part, the origin of a component by its row, or a connector made
/// before.
fn anchor(key: &SlotKey, ask: Key) -> SlotSpec {
    slot(SlotDraft {
        key: key.clone(),
        ask,
        kinds: vec![WantKind::Face, WantKind::Edge, WantKind::Corner],
        rows: vec![RowKind::Component, RowKind::Connector],
        takes: ONE,
        need: Need::Required,
        shown: Shown::Always,
    })
}

/// A field in a row of the box, under no tag: the tick before it says what it is.
fn field(key: &FieldKey) -> BoxCell {
    BoxCell::Field(BoxField { key: key.clone(), tag: None, reference: None })
}

/// One part's section of the box of a joint: the end it holds, the tag it is called by and the anchor slot whose pick
/// stands on the part.
struct PartSection<'k> {
    end: &'k EndKeys,
    tag: Key,
    slot: &'k SlotKey,
}

/// THE BOX OF A JOINT as the released box laid it: at the top the value of each freedom with its lock, and the drive
/// from the root; a section for each part under "Part A: <its name>" - where its anchor stands, its axis (the quarter
/// turn, the derived axis again), its turn, its offset along X, Y and Z on one row; the limits of the freedoms in a
/// section of their own, folded as the box opens; at the foot the play of a freedom or its stop, and the arrangement
/// taken again as it stands. "Hold as it stands" stays on the bar: a new joint has no box before its anchors are
/// picked, and the switch is set before them. What a joint of a kind does not show (a lock of a slot it does not move)
/// is left out by its own condition.
pub(super) fn layout(keys: &Keys) -> BoxLayout {
    let switch = |key: &SwitchKey| BoxOption::Switch(key.clone());
    let mut top: Vec<BoxRow> = keys.slots.iter().map(|one| BoxRow::of(&one.drive).option(switch(&one.lock))).collect();
    top.push(BoxRow::bare().option(switch(&keys.global)));
    let mut sections = vec![BoxSection::plain(top)];
    let parts = [
        PartSection { end: &keys.end_a, tag: key!("j-tag-a"), slot: &keys.first },
        PartSection { end: &keys.end_b, tag: key!("j-tag-b"), slot: &keys.second },
    ];
    for part in parts {
        let end = part.end;
        // "Pick axis" first, then the quarter turn, as the released box laid the row of an axis
        let rows = EndRows {
            point: &end.point,
            before_roll: vec![&end.aim],
            roll: &end.roll,
            after_roll: vec![&end.auto],
            turn: &end.turn,
            shift: [&end.x, &end.y, &end.z],
        };
        let title = SectionTitle {
            word: builtin(key!("box-part-of")),
            number: None,
            part: Some(TitlePart { tag: builtin(part.tag), slot: part.slot.clone() }),
        };
        sections.push(BoxSection { title: Some(title), opens: Opens::Open, rows: end_rows(&rows) });
    }
    let limits = keys
        .slots
        .iter()
        .map(|one| {
            // captioned by what the slot is for the kind on its switch of the lower limit ([`super::Joint::derive`])
            let mut row = BoxRow::bare().option(switch(&one.min_on));
            row.cells.push(field(&one.min));
            row = row.option(switch(&one.max_on));
            row.cells.push(field(&one.max));
            row
        })
        .collect();
    sections.push(BoxSection::titled(builtin(key!("box-limits")), Opens::Folded, limits));
    let mut foot: Vec<BoxOption> = keys.plays.iter().map(|play| BoxOption::Press(play.press.clone())).collect();
    foot.push(BoxOption::Press(keys.stop.clone()));
    for press in [&keys.holds.hold, &keys.holds.again, &keys.holds.line_up] {
        foot.push(BoxOption::Press(press.clone()));
    }
    BoxLayout { sections, foot }
}

impl EndKeys {
    /// The fields of its numbers, each with the number of the connector it writes and its caption.
    pub(super) fn numbers(&self) -> Vec<EndNumber<'_>> {
        let words = end_words(self.end);
        vec![
            EndNumber { key: &self.turn, field: ConnectorField::Turn, caption: words.turn },
            EndNumber { key: &self.x, field: ConnectorField::Offset(Axis3::X), caption: words.x },
            EndNumber { key: &self.y, field: ConnectorField::Offset(Axis3::Y), caption: words.y },
            EndNumber { key: &self.z, field: ConnectorField::Offset(Axis3::Z), caption: words.z },
        ]
    }
}
