//! The words the tools of the Assembly say on their plate while in hand, each with its own tone. The one job owned
//! here: a word of a plate is a value of [`Plate`], said through [`Said`], so no tool builds its message by hand.

use qymcad_doc::{JointKind, joint_kind_name};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_tool::{Derived, Editing, ToolState};

/// Words a tool says on its plate while it is in hand, each with its own tone.
#[derive(Clone, Debug)]
pub(crate) enum Plate {
    /// A freedom of the joint stands at a limit set for it: not a failure, the bound the person set.
    AtStop,
    /// The arrangement as it stands is asked for, but where a connector stands is not known yet.
    AsBuiltUnknown,
    /// A joint reopened is to hold the arrangement as it stands: taken for the first time, or taken again.
    AsBuiltSet,
    /// A joint reopened is to line its connectors up again, its record holding the arrangement as it stood.
    AsBuiltCleared,
    /// The secondary axis of an end of a joint reopened is to follow the geometry picked, at Enter.
    AxisSet,
    /// An end of a joint reopened is anchored anew at Enter.
    AnchorReplaced {
        /// The letter of the end, by its key (`j-tag-a`, `j-tag-b`).
        end: Key,
    },
    /// The freedoms a joint of the kind chosen leaves between its two parts.
    Freedoms {
        /// How many.
        count: u8,
    },
    /// The group mate holds fewer than two parts: there is nothing to hold one part to.
    GroupNeedsTwo,
    /// The part grabbed is placed by a joint whose freedoms the drag cannot lead: formulas drive them, or the pointer
    /// has not moved off the point grabbed.
    DragDrives,
    /// The part grabbed is grounded, or nothing of the assembly worked in reaches it: the drag moves nothing.
    DragHeld,
    /// The component clicked is placed by a joint whose every freedom a formula drives, or that leaves none: its
    /// gizmo has no freedom to move.
    GizmoJointHolds,
}

impl Said for Plate {
    fn phrase(&self) -> Phrase {
        match self {
            Plate::AtStop => Phrase::new(key!("jp-at-limit")),
            Plate::AsBuiltUnknown => Phrase::new(key!("j-as-built-failed")),
            Plate::AsBuiltSet => Phrase::new(key!("j-as-built-ok")),
            Plate::AsBuiltCleared => Phrase::new(key!("j-as-built-cleared")),
            Plate::AxisSet => Phrase::new(key!("j-axis-set")),
            Plate::AnchorReplaced { end } => {
                Phrase::new(key!("jt-anchor-replaced")).with("side", Arg::Phrase(Box::new(Phrase::new(*end))))
            }
            Plate::Freedoms { count } => {
                let state = if *count == 0 { key!("jp-defined") } else { key!("jp-underdefined") };
                Phrase::new(key!("dof-line"))
                    .with("n", Arg::count(*count))
                    .with("state", Arg::Phrase(Box::new(Phrase::new(state))))
            }
            Plate::GroupNeedsTwo => Phrase::new(key!("j-group-need-two")),
            Plate::DragDrives => Phrase::new(key!("asm-drag-drives-joint")),
            Plate::DragHeld => Phrase::new(key!("asm-drag-held")),
            Plate::GizmoJointHolds => Phrase::new(key!("asm-gizmo-joint-holds")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Plate::AtStop
            | Plate::AsBuiltSet
            | Plate::AsBuiltCleared
            | Plate::AnchorReplaced { .. }
            | Plate::AxisSet
            | Plate::Freedoms { .. } => Tone::Info,
            Plate::GroupNeedsTwo | Plate::DragDrives | Plate::DragHeld | Plate::GizmoJointHolds => Tone::Refusal,
            Plate::AsBuiltUnknown => Tone::Error,
        }
    }
}

/// What a tool of the Assembly says once on the status line while it gathers its picks, in the released words of its
/// take and of each pick, and what a joint reopened says of the kind chosen on its bar.
#[derive(Clone, Debug)]
pub(crate) enum Asked {
    /// The joint taken by its button: its kind, then a place on each part (`start_joint_pick`).
    Joint {
        /// The kind it is taken with.
        kind: JointKind,
    },
    /// The joint taken by the key J, a rigid one (`assembly_hotkey`).
    RigidJoint,
    /// The joint holding its first anchor, waiting for the second (`joint_pick_anchor_click`).
    AnchorAPicked,
    /// The joint holding both anchors, its values in the box.
    BothPicked,
    /// The relation taken, no joint picked (`start_relation_pick_armed`).
    Relation,
    /// The connector taken, no anchor picked (`start_conn_pick_armed`).
    Connector,
    /// The group taken, no part picked (`start_group_pick_armed`).
    Group,
    /// The width taken, nothing picked (`start_width_pick_armed`).
    Width,
    /// The tangent taken, no face picked (`start_tangent_pick_armed`).
    Tangent,
    /// The tangent holding its first face (`tangent_pick_click`).
    TangentSecond,
    /// A joint reopened, its kind chosen other than the record's (`change_joint_kind`).
    KindSet {
        /// The kind chosen.
        kind: JointKind,
    },
    /// The relation holding this many of the joints it needs (`relation_pick_click`).
    RelationPicks {
        /// The joints held.
        held: u32,
        /// The joints its kind needs: one for a screw, two for the others.
        need: u32,
    },
}

impl Said for Asked {
    fn phrase(&self) -> Phrase {
        match self {
            Asked::Joint { kind } => Phrase::new(key!("jt-pick-a-then-b"))
                .with("kind", Arg::Phrase(Box::new(joint_kind_name(*kind))))
                .with("what", Arg::Phrase(Box::new(Phrase::new(key!("j-place-lower"))))),
            Asked::RigidJoint => Phrase::new(key!("g-rigid-joint-hint")),
            Asked::AnchorAPicked => Phrase::new(key!("j-anchor-a-picked")),
            Asked::BothPicked => Phrase::new(key!("j-anchors-picked")),
            Asked::Relation => Phrase::new(key!("j-relation-pick")),
            Asked::Connector => Phrase::new(key!("j-conn-pick")),
            Asked::Group => Phrase::new(key!("j-group-pick")),
            Asked::Width => Phrase::new(key!("j-width-pick")),
            Asked::Tangent => Phrase::new(key!("j-tangent-pick")),
            Asked::TangentSecond => Phrase::new(key!("j-tangent-second")),
            Asked::KindSet { kind } => {
                Phrase::new(key!("g-joint-kind-set")).with("kind", Arg::Phrase(Box::new(joint_kind_name(*kind))))
            }
            Asked::RelationPicks { held, need } => {
                Phrase::new(key!("j-relation-picked")).with("n", Arg::count(*held)).with("need", Arg::count(*need))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Asked::Joint { .. }
            | Asked::RigidJoint
            | Asked::AnchorAPicked
            | Asked::BothPicked
            | Asked::KindSet { .. }
            | Asked::Relation
            | Asked::RelationPicks { .. }
            | Asked::Connector
            | Asked::Group
            | Asked::Width
            | Asked::Tangent
            | Asked::TangentSecond => Tone::Info,
        }
    }
}

/// `derived` with the words a new tool says once on the status line while its picks stand as `asked` names them, as
/// the released take and picks said them; `None` or a record reopened says nothing more here (a joint reopened says
/// its kind chosen by its own derive).
pub(crate) fn said_asked(derived: Derived, state: &ToolState, asked: Option<Asked>) -> Derived {
    match (state.editing, asked) {
        (Editing::New, Some(asked)) => Derived { said_once: Some(Notice::of(&asked)), ..derived },
        (_, _) => derived,
    }
}

/// What a new step of a tool of the Assembly came to, said once on the status line when it is applied, in the
/// released words of each (`joint_pick_anchor_click`, `group_pick_confirm`, `width_pick_confirm`, `tangent_finish`,
/// `relation_pick_confirm`, `joint_pick_ground_click`).
#[derive(Clone, Debug)]
pub(crate) enum Done {
    /// A joint made.
    Joint,
    /// A connector made on its own.
    Connector,
    /// A group mate made of this many parts.
    Group {
        /// The parts held.
        parts: u32,
    },
    /// A width mate made.
    Width,
    /// A tangent mate made.
    Tangent,
    /// A relation made.
    Relation,
    /// The part named grounded.
    Grounded {
        /// Its name.
        part: Arg,
    },
    /// The part named let go.
    Freed {
        /// Its name.
        part: Arg,
    },
}

impl Said for Done {
    fn phrase(&self) -> Phrase {
        match self {
            Done::Joint => Phrase::new(key!("j-created")),
            Done::Connector => Phrase::new(key!("j-conn-made-ok")),
            Done::Group { parts } => Phrase::new(key!("j-group-made-n")).with("n", Arg::count(*parts)),
            Done::Width => Phrase::new(key!("j-width-made-ok")),
            Done::Tangent => Phrase::new(key!("j-tangent-made-ok")),
            Done::Relation => Phrase::new(key!("j-relation-made-ok")),
            Done::Grounded { part } => Phrase::new(key!("jt-grounded")).with("name", part.clone()),
            Done::Freed { part } => Phrase::new(key!("jt-released")).with("name", part.clone()),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Done::Joint
            | Done::Connector
            | Done::Group { .. }
            | Done::Width
            | Done::Tangent
            | Done::Relation
            | Done::Grounded { .. }
            | Done::Freed { .. } => Tone::Info,
        }
    }
}

/// `derived` with the words of what a new step comes to, said once when it is applied; a record reopened says nothing
/// more, as the released edits of a joint, a mate or a connector said nothing of their own when closed.
pub(crate) fn said_done(derived: Derived, state: &ToolState, done: &Done) -> Derived {
    match state.editing {
        Editing::New => Derived { said_done: Some(Notice::of(done)), ..derived },
        Editing::Node(_)
        | Editing::Joint(_)
        | Editing::Relation(_)
        | Editing::SketchItem(_)
        | Editing::CompPattern(_)
        | Editing::Connector(_)
        | Editing::Param(_)
        | Editing::Mate(_)
        | Editing::AddOn(_) => derived,
    }
}

/// What a recipe works out when it says these words and hides nothing beyond the spec.
pub(crate) fn saying(plates: &[Plate]) -> Derived {
    Derived { says: plates.iter().map(|plate| Notice::of(plate)).collect(), ..Derived::default() }
}

/// THE SORT OF ANCHOR INFERRED UNDER THE CURSOR, as the released bars of the joint and of the anchor said it ("Anchor:
/// inferred under the cursor"): a face gives its centre, an edge its middle.
pub(crate) fn anchor_inferred() -> Phrase {
    Phrase::new(key!("j-anchor-is")).with("how", Arg::Phrase(Box::new(Phrase::new(key!("j-anchor-inferred")))))
}

/// What a recipe works out when nothing is hidden beyond the spec and nothing is said on the plate.
pub(crate) fn nothing_derived() -> Derived {
    Derived::default()
}
