//! THE MOVE GIZMO: three arrows and three rings at a frame, one per number of a move - a shift along an axis of the
//! frame, a turn about one through its origin - each number a field typed at its handle, each drag of a handle snapped
//! to the steps of the grid and of a turn while the snap of the workbench is on ([`HandleSnap::Stepped`]). The move of
//! a body reopened (Part) and the gizmo of a component (Assembly) are one gizmo, as the old program had one: the same
//! codes `move-x` .. `turn-z`, the same captions, an arrow for a shift and a ring for a turn, 10 mm and a quarter turn
//! as the typical step; a move within a plane takes three of them ([`MoveGizmo::in_plane`]), a thing laid on a table
//! five ([`MoveGizmo::on_table`]). A tool declares only what its numbers move ([`GizmoMoves`]) and where the frame
//! stands ([`GizmoFrame`]). The one job owned here: the table of the six numbers of a move and the fields and handles
//! made from it.

use qymcad_doc::Axis3;
use qymcad_math::{Point3, Rotation3};
use qymcad_ops::PlacementField;
use qymcad_phrase::{Key, MessageKey, key};

use crate::{
    CodeError, Drives, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, HandleKey, HandleKind, HandleLook,
    HandlePlace, HandleSnap, HandleSpec, Naming, Shown, TurnFields,
};

/// A number of the gizmo with its field and its handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GizmoNumber {
    /// Which number: a shift along an axis or a turn about it.
    pub number: PlacementField,
    /// Its field, typed at its handle.
    pub field: FieldKey,
    /// Its handle: an arrow for a shift, a ring for a turn.
    pub handle: HandleKey,
}

/// What the numbers of a tool's gizmo move: the value each field gives the request, whether a field takes a name,
/// when the fields stand and what a field holds before anything is typed.
#[derive(Clone, Debug)]
pub struct GizmoMoves {
    /// The value a number's field gives.
    pub value: fn(PlacementField) -> FieldValue,
    /// Whether a field takes a name.
    pub naming: Naming,
    /// When the fields stand.
    pub shown: Shown,
    /// What a field holds before a number is given: zero for a move counted from where the thing stands, or
    /// [`FieldDefault::Derived`] for the numbers read where it stands - what is typed is where it goes.
    pub default: FieldDefault,
}

/// Where the gizmo stands: its origin and the axes its numbers go along and turn about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GizmoFrame {
    /// The origin, in the world.
    pub at: Point3,
    /// The axes of the frame, as a turn of the world's.
    pub axes: Rotation3,
}

/// The six numbers of a move, with their fields and handles, in the order of the box: the shifts, then the turns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveGizmo {
    numbers: Vec<GizmoNumber>,
}

impl MoveGizmo {
    /// The gizmo's numbers with their keys.
    ///
    /// # Errors
    ///
    /// The [`CodeError`] of a key, which the fixed codes never meet.
    pub fn new() -> Result<MoveGizmo, CodeError> {
        MoveGizmo::of(
            Axis3::ALL.into_iter().map(PlacementField::Shift).chain(Axis3::ALL.into_iter().map(PlacementField::Turn)),
        )
    }

    /// THE GIZMO OF A MOVE WITHIN A PLANE: the shifts along the frame's X and Y and the turn about its Z, the plane's
    /// normal - what moves a sketch on its plane and never off it.
    ///
    /// # Errors
    ///
    /// The [`CodeError`] of a key, which the fixed codes never meet.
    pub fn in_plane() -> Result<MoveGizmo, CodeError> {
        MoveGizmo::of([
            PlacementField::Shift(Axis3::X),
            PlacementField::Shift(Axis3::Y),
            PlacementField::Turn(Axis3::Z),
        ])
    }

    /// THE GIZMO OF A THING LAID ON A TABLE: the shifts along the frame's X and Y and the three turns - a part tipped
    /// over onto another side and turned on the table, never lifted off it, its height kept by its resting there.
    ///
    /// # Errors
    ///
    /// The [`CodeError`] of a key, which the fixed codes never meet.
    pub fn on_table() -> Result<MoveGizmo, CodeError> {
        MoveGizmo::of([
            PlacementField::Shift(Axis3::X),
            PlacementField::Shift(Axis3::Y),
            PlacementField::Turn(Axis3::X),
            PlacementField::Turn(Axis3::Y),
            PlacementField::Turn(Axis3::Z),
        ])
    }

    /// The gizmo of `numbers`, each with the keys of its code.
    fn of(chosen: impl IntoIterator<Item = PlacementField>) -> Result<MoveGizmo, CodeError> {
        let mut numbers = Vec::new();
        for number in chosen {
            let code = placement_code(number);
            numbers.push(GizmoNumber {
                number,
                field: FieldKey::new(code)?,
                handle: HandleKey::new(&format!("{code}-handle"))?,
            });
        }
        Ok(MoveGizmo { numbers })
    }

    /// Every number, in the order of the box.
    #[must_use]
    pub fn numbers(&self) -> &[GizmoNumber] {
        &self.numbers
    }

    /// The field of one number.
    #[must_use]
    pub fn field(&self, number: PlacementField) -> Option<&FieldKey> {
        self.numbers.iter().find(|one| one.number == number).map(|one| &one.field)
    }

    /// The fields of the numbers, each typed at its handle and holding `moves.default` before anything is typed.
    #[must_use]
    pub fn fields(&self, moves: &GizmoMoves) -> Vec<FieldSpec> {
        self.numbers
            .iter()
            .map(|one| FieldSpec {
                key: one.field.clone(),
                caption: MessageKey::Builtin(caption(one.number)),
                value: (moves.value)(one.number),
                default: moves.default.clone(),
                // every number in the one box of the gizmo: a field at each arrow and ring stood as six windows over
                // the view. Reported behaviour: moving a part in an assembly opened six boxes scattered over the
                // view.
                anchor: FieldAnchor::InBox,
                naming: moves.naming,
                shown: moves.shown.clone(),
            })
            .collect()
    }

    /// The handles of the numbers, each driving its field, snapped to the steps of the workbench and drawn in the
    /// colour of its axis; they follow what they move as it is dragged. Reported behaviour: the part moved under a
    /// dragged arrow while the arrows and rings stood where the press found them.
    #[must_use]
    pub fn handles(&self) -> Vec<HandleSpec> {
        self.numbers
            .iter()
            .map(|one| HandleSpec {
                key: one.handle.clone(),
                kind: handle_kind(one.number),
                drives: self.drives(one),
                snap: HandleSnap::Stepped,
                look: HandleLook::Axis(axis_of(one.number)),
                held: crate::HandleHeld::Follows,
            })
            .collect()
    }

    /// What the handle of `one` drives: a ring of a gizmo of all three turns turns the whole rotation about its axis
    /// ([`Drives::Turn`]); an arrow, or the ring of a gizmo of one turn, its own field.
    fn drives(&self, one: &GizmoNumber) -> Drives {
        let PlacementField::Turn(about) = one.number else { return Drives::Field(one.field.clone()) };
        let turn = |axis: Axis3| self.field(PlacementField::Turn(axis)).cloned();
        let own = || Drives::Field(one.field.clone());
        let Some(x) = turn(Axis3::X) else { return own() };
        let Some(y) = turn(Axis3::Y) else { return own() };
        let Some(z) = turn(Axis3::Z) else { return own() };
        Drives::Turn(TurnFields { x, y, z, about })
    }

    /// The handles where they stand: at the frame's origin, along and about its axes.
    #[must_use]
    pub fn placed(&self, frame: GizmoFrame) -> Vec<HandlePlace> {
        self.numbers
            .iter()
            .map(|one| HandlePlace {
                item: crate::HandleItem::Whole,
                rate: crate::HandleRate::AsDragged,
                handle: one.handle.clone(),
                at: frame.at,
                dir: frame.axes.apply_unit(axis_of(one.number).unit()),
            })
            .collect()
    }
}

/// The typical step of a number: 10 mm of a shift, a quarter turn.
#[must_use]
pub fn gizmo_typical(number: PlacementField) -> f64 {
    match number {
        PlacementField::Shift(_) => 10.0,
        PlacementField::Turn(_) => 90.0,
    }
}

/// The axis a number goes along or turns about.
fn axis_of(number: PlacementField) -> Axis3 {
    match number {
        PlacementField::Shift(axis) | PlacementField::Turn(axis) => axis,
    }
}

/// THE CODE OF THE FIELD OF A NUMBER of the gizmo, what a request names it by; its handle's is made of it.
#[must_use]
pub fn placement_code(number: PlacementField) -> &'static str {
    match number {
        PlacementField::Shift(Axis3::X) => "move-x",
        PlacementField::Shift(Axis3::Y) => "move-y",
        PlacementField::Shift(Axis3::Z) => "move-z",
        PlacementField::Turn(Axis3::X) => "turn-x",
        PlacementField::Turn(Axis3::Y) => "turn-y",
        PlacementField::Turn(Axis3::Z) => "turn-z",
    }
}

/// The caption of a number's field.
fn caption(number: PlacementField) -> Key {
    match number {
        PlacementField::Shift(Axis3::X) => key!("f-move-x"),
        PlacementField::Shift(Axis3::Y) => key!("f-move-y"),
        PlacementField::Shift(Axis3::Z) => key!("f-move-z"),
        PlacementField::Turn(Axis3::X) => key!("f-turn-x"),
        PlacementField::Turn(Axis3::Y) => key!("f-turn-y"),
        PlacementField::Turn(Axis3::Z) => key!("f-turn-z"),
    }
}

/// The look of a number's handle: an arrow drags a shift, a ring a turn.
fn handle_kind(number: PlacementField) -> HandleKind {
    match number {
        PlacementField::Shift(_) => HandleKind::Arrow,
        PlacementField::Turn(_) => HandleKind::Ring,
    }
}
