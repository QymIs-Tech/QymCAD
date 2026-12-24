//! THE FORMULAS THAT READ A NAME, REWRITTEN WHEN THE NAME MOVES ([`super::rename`]): every record holding a formula
//! that reads the old name, and the formulas the reference dimensions of a sketch keep for when they drive again.

use std::collections::BTreeSet;

use qymcad_value::{Ident, Rename};

use crate::evaluate::walk::{self, by_mut};
use crate::records::{
    AxisRec, CompPatternRec, ConnectorRec, JointRec, Node, ParamRec, PlaneRec, PointRec, RelationRec, SketchRec,
};
use crate::{DatumValue, DimensionValue, Edit, Id, Refusal, SketchItemValue, Value, ValueInput, ValueKey};

/// A record that holds values, as the rename of every formula visits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Holder {
    /// A parameter.
    Param(Id<ParamRec>),
    /// A sketch: its dimensions and items.
    Sketch(Id<SketchRec>),
    /// A timeline node.
    Node(Id<Node>),
    /// A datum plane.
    Plane(Id<PlaneRec>),
    /// A datum point.
    Point(Id<PointRec>),
    /// A datum axis.
    Axis(Id<AxisRec>),
    /// A joint.
    Joint(Id<JointRec>),
    /// A mate connector.
    Connector(Id<ConnectorRec>),
    /// A relation.
    Relation(Id<RelationRec>),
    /// A pattern of components.
    CompPattern(Id<CompPatternRec>),
}

impl Holder {
    fn of(key: &ValueKey) -> Holder {
        match key {
            ValueKey::Param(id) => Holder::Param(*id),
            ValueKey::Dimension(DimensionValue { sketch, .. })
            | ValueKey::SketchItem(SketchItemValue { sketch, .. }) => Holder::Sketch(*sketch),
            ValueKey::Feature(at) => Holder::Node(at.node),
            ValueKey::Datum(DatumValue::Plane { datum, .. }) => Holder::Plane(*datum),
            ValueKey::Datum(DatumValue::Point { datum, .. }) => Holder::Point(*datum),
            ValueKey::Datum(DatumValue::Axis { datum, .. }) => Holder::Axis(*datum),
            ValueKey::Joint(at) => Holder::Joint(at.joint),
            ValueKey::Connector(at) => Holder::Connector(at.connector),
            ValueKey::Relation(id) => Holder::Relation(*id),
            ValueKey::CompPattern(at) => Holder::CompPattern(at.pattern),
        }
    }
}

/// Rewrites every formula of the document that reads `rename.from` to read `rename.to`; how many were rewritten. Only
/// the records holding such a formula are touched.
pub(super) fn rewrite_everywhere(edit: &mut Edit<'_>, rename: &Rename) -> Result<usize, Refusal> {
    let holders: BTreeSet<Holder> = {
        let view = edit.view();
        let mut holders: BTreeSet<Holder> = walk::every(&view)
            .iter()
            .filter(|keyed| reads(keyed.value, &rename.from))
            .map(|keyed| Holder::of(&keyed.key))
            .collect();
        // a formula a reference keeps for when it drives again reads names too
        holders.extend(
            view.sketches()
                .iter()
                .filter(|sketch| kept_formulas(sketch).any(|formula| formula.mentions(&rename.from)))
                .map(|sketch| Holder::Sketch(sketch.id)),
        );
        holders
    };
    let mut count = 0;
    for holder in holders {
        count += rewrite_holder(edit, holder, rename)?;
    }
    Ok(count)
}

/// The formulas the reference dimensions of `sketch` keep for when they drive again ([`crate::Dimension::kept`]).
pub(crate) fn kept_formulas(sketch: &SketchRec) -> impl Iterator<Item = &qymcad_value::Formula> {
    sketch.constraints.iter().filter_map(|c| c.dimension.as_ref()?.kept.as_ref())
}

/// Rewrites the formulas the reference dimensions of `sketch` keep that read `rename.from`; how many.
pub(crate) fn rewrite_kept(sketch: &mut SketchRec, rename: &Rename) -> usize {
    let mut count = 0;
    for constraint in sketch.constraints.map_mut().values_mut() {
        if let Some(kept) = constraint.dimension.as_mut().and_then(|d| d.kept.as_mut())
            && kept.mentions(&rename.from)
        {
            *kept = kept.renamed(rename);
            count += 1;
        }
    }
    count
}

/// Rewrites the formulas of one record.
fn rewrite_holder(edit: &mut Edit<'_>, holder: Holder, rename: &Rename) -> Result<usize, Refusal> {
    let mut count = 0;
    let mut each = |value: &mut Value| count += rewrite(value, rename);
    match holder {
        Holder::Param(id) => {
            if let Some(param) = edit.params().get_mut(id) {
                each(&mut param.value);
            }
        }
        Holder::Sketch(id) => {
            if let Some(sketch) = edit.sketches().get_mut(id) {
                by_mut::sketch_values(sketch, &mut |_, value| each(value));
                count += rewrite_kept(sketch, rename);
            }
        }
        Holder::Node(id) => {
            let kind = edit.view().node(id).map(|node| node.kind.clone());
            if let Some(mut kind) = kind {
                by_mut::feature_values(&mut kind, &mut |_, value| each(value));
                edit.timeline().replace_kind(id, kind)?;
            }
        }
        Holder::Plane(id) => {
            if let Some(plane) = edit.planes().get_mut(id) {
                by_mut::plane_values(plane, &mut |_, value| each(value));
            }
        }
        Holder::Point(id) => {
            if let Some(point) = edit.points().get_mut(id) {
                by_mut::point_values(point, &mut |_, value| each(value));
            }
        }
        Holder::Axis(id) => {
            if let Some(axis) = edit.axes().get_mut(id) {
                by_mut::axis_values(axis, &mut |_, value| each(value));
            }
        }
        Holder::Joint(id) => {
            if let Some(joint) = edit.joints().get_mut(id) {
                by_mut::joint_values(joint, &mut |_, _, value| each(value));
            }
        }
        Holder::Connector(id) => {
            if let Some(connector) = edit.connectors().get_mut(id) {
                by_mut::connector_values(connector, &mut |_, value| each(value));
            }
        }
        Holder::Relation(id) => {
            if let Some(relation) = edit.relations().get_mut(id) {
                each(&mut relation.ratio);
            }
        }
        Holder::CompPattern(id) => {
            if let Some(pattern) = edit.comp_patterns().get_mut(id) {
                by_mut::comp_pattern_values(pattern, &mut |_, value| each(value));
            }
        }
    }
    Ok(count)
}

/// Whether a stored value is a formula reading `name`.
fn reads(value: &Value, name: &Ident) -> bool {
    match value.input() {
        ValueInput::Formula(formula) => formula.mentions(name),
        ValueInput::Literal(_) => false,
    }
}

/// Rewrites one value if it reads `rename.from`; 1 when it did, 0 when it did not read the name.
pub(crate) fn rewrite(value: &mut Value, rename: &Rename) -> usize {
    let renamed = match value.input() {
        ValueInput::Formula(formula) if formula.mentions(&rename.from) => formula.renamed(rename),
        ValueInput::Formula(_) | ValueInput::Literal(_) => return 0,
    };
    value.set(ValueInput::Formula(renamed));
    1
}
