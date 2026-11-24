//! Where the handles of a datum tool stand: the offset arrow of a plane along the side its offset goes to, at the
//! plane it will make; the rings of its tilts about the plane's own axes and of its turn about its normal, at the
//! same point; the three arrows of a point, or of the origin of an axis by hand, at that point along the axes of the
//! part where it stands, and the three rings of the axis's direction at its origin about those axes. The one job owned here: the
//! handles are laid from what the tool holds by the rule the rebuild places the plane by ([`qymcad_ops::offset_plane`]),
//! each number read as the document reads it (a formula worked out over its names, [`usual::field_number`]), so a
//! handle stands where Enter puts the datum.

use qymcad_doc::Axis3;
use qymcad_math::{Angle, Placement, Point3};
use qymcad_ops::{OffsetBy, OffsetLaid, offset_plane};
use qymcad_tool::{FieldKey, HandlePlace, ToolRead, ToolState, usual};

use super::{Datum, Hooked, Keys, Xyz};
use crate::common::offset_from;

/// The handles of the datum tool in hand.
pub(super) fn places(tool: &Hooked, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
    let keys = &tool.keys;
    match tool.datum {
        Datum::Plane => plane(keys, state, read),
        Datum::Axis if state.choice(&keys.by) == Some(&keys.manual) => {
            let world = read.worked_world();
            let mut handles = arrows(&keys.at, state, read);
            handles.extend(rings(&keys.dir, world.point(point(&keys.at, state, read))));
            handles
        }
        Datum::Point if state.choice(&keys.by) == Some(&keys.coordinates) => arrows(&keys.at, state, read),
        Datum::Axis | Datum::Point => Vec::new(),
    }
}

/// The number a field stands for: a formula worked out over the document's names; a field that waits or reads no
/// number is placed at zero, where the datum of an empty field would stand.
pub(in crate::profile) fn number(state: &ToolState, field: &FieldKey, read: &ToolRead<'_>) -> f64 {
    usual::field_number(state, field, read).unwrap_or(0.0)
}

/// The point three numbers along X, Y and Z give.
pub(in crate::profile) fn point(numbers: &Xyz, state: &ToolState, read: &ToolRead<'_>) -> Point3 {
    Point3 {
        x: number(state, &numbers.fields.x, read),
        y: number(state, &numbers.fields.y, read),
        z: number(state, &numbers.fields.z, read),
    }
}

/// The three arrows of a point, at the point its coordinates give in the part, where the part stands.
fn arrows(numbers: &Xyz, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
    let world = read.worked_world();
    arrows_at(numbers, world.point(point(numbers, state, read)), world)
}

/// The three arrows of three numbers at `at` (a point of the world), along the axes of the part placed by `world`: at
/// the point they give for a datum, at the point clicked moved by them for a primitive.
pub(in crate::profile) fn arrows_at(numbers: &Xyz, at: Point3, world: Placement) -> Vec<HandlePlace> {
    Axis3::ALL
        .into_iter()
        .map(|axis| HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: numbers.arrow(axis).clone(),
            at,
            dir: world.rotation.apply_unit(axis.unit()),
        })
        .collect()
}

/// The three rings of a direction, at `at` (a point of the world), each about its axis of the part's own frame: the
/// host turns the three numbers about the ring's axis, and the numbers are the part's, so the axis is too (in a part
/// turned in its assembly the rings are drawn about the part's axes as they read at its zero).
fn rings(direction: &Xyz, at: Point3) -> Vec<HandlePlace> {
    Axis3::ALL
        .into_iter()
        .map(|axis| HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: direction.ring(axis).clone(),
            at,
            dir: axis.unit(),
        })
        .collect()
}

/// The offset arrow and the three rings of a plane, at the point of the plane the tool will make: the arrow along the
/// side the offset goes to, the first tilt's ring about the base's X axis, the second's about the Y axis the first
/// left, the turn's about the tilted normal. Nothing before the base is picked, or while its geometry is not built.
fn plane(keys: &Keys, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
    let Some(laid) = laid_plane(keys, state, read) else { return Vec::new() };
    let at = laid.frame.origin;
    vec![
        HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: keys.offset_arrow.clone(),
            at,
            dir: laid.away,
        },
        HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: keys.tilt_x_ring.clone(),
            at,
            dir: laid.base.x,
        },
        HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: keys.tilt_y_ring.clone(),
            at,
            dir: laid.tilted.y,
        },
        HandlePlace {
            item: qymcad_tool::HandleItem::Whole,
            rate: qymcad_tool::HandleRate::AsDragged,
            handle: keys.turn_ring.clone(),
            at,
            dir: laid.tilted.normal(),
        },
    ]
}

/// The plane the tool will make, laid from what it holds by the rule the rebuild places it by; `None` before the base
/// is picked, or while its geometry is not built.
pub(super) fn laid_plane(keys: &Keys, state: &ToolState, read: &ToolRead<'_>) -> Option<OffsetLaid> {
    let from = state.values(&keys.base).first().and_then(|value| offset_from(value, read))?;
    let by = OffsetBy {
        offset: number(state, &keys.offset, read),
        tilt_x: Angle::degrees(number(state, &keys.tilt_x, read)),
        tilt_y: Angle::degrees(number(state, &keys.tilt_y, read)),
        turn: Angle::degrees(number(state, &keys.turn, read)),
    };
    Some(offset_plane(from, by))
}
