//! The walks of the records of an assembly. The tree (a component's parent), the owners of connectors and surfaces,
//! the connectors of joints and mates, the joints of relations and the members of a pattern of components are
//! structure; the geometry an anchor stands on and the datum axis a pattern turns about are inputs.

use super::{
    CompPatternRec, ComponentRec, ConnectorRec, ExternalRefRec, JointRec, MateRec, RelationRec, Walk, Walker,
    walk_body, walk_input, walk_own, walk_part,
};

use super::feature::axis_on_body;
use super::topo::topo;
use crate::records::{
    CompPatternAxis, CompPatternLayout, CompRow, CompRows, ConnectorAnchor, ExternalSource, JointHold, JointSlots,
    MateKind, RelationSlot, SecondaryAxis, SlotLimits, SlotRec, TangentMate, TangentSurface, WidthMate,
};

impl Walk for ComponentRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ComponentRec {
            id,
            name: _,
            kind: _,
            parent,
            order: _,
            placement: _,
            visibility: _,
            grounding: _,
            context_hidden,
        } = self;
        walk_own(w, id);
        if let Some(parent) = parent {
            walk_part(w, parent);
        }
        context_hidden.walk_each(|component| walk_part(w, component));
    }
}

impl Walk for ConnectorRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ConnectorRec {
            id,
            name: _,
            life: _,
            owner,
            anchor: on,
            point: _,
            facing: _,
            offset: _,
            turn: _,
            secondary,
        } = self;
        walk_own(w, id);
        walk_part(w, owner);
        anchor(w, on);
        match secondary {
            SecondaryAxis::Derived => {}
            SecondaryAxis::Along(along) => anchor(w, along),
        }
    }
}

/// Walks the geometry a connector frame stands on.
fn anchor(w: &mut dyn Walker, on: &mut ConnectorAnchor) {
    match on {
        ConnectorAnchor::Origin | ConnectorAnchor::BasePlane(_) => {}
        ConnectorAnchor::FaceCentre { body: of, face: geometry }
        | ConnectorAnchor::EdgeMiddle { body: of, edge: geometry }
        | ConnectorAnchor::Vertex { body: of, edge: geometry, end: _ } => {
            walk_body(w, of);
            topo(w, geometry);
        }
    }
}

impl Walk for JointRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let JointRec { id, name: _, kind: _, first, second, slots, side: _, scope: _, hold, slide: _ } = self;
        walk_own(w, id);
        walk_part(w, first);
        walk_part(w, second);
        // The slots and the hold are numbers and choices: no reference. Destructured so a reference added to them
        // has to be walked here.
        let JointSlots { first: one, second: two, third: three } = slots;
        for slot in [one, two, three] {
            let SlotRec { drive: _, limits } = slot;
            let SlotLimits { min: _, max: _ } = limits;
        }
        let (JointHold::Align | JointHold::AsBuilt { relative: _ }) = hold;
    }
}

impl Walk for MateRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let MateRec { id, name: _, kind } = self;
        walk_own(w, id);
        match kind {
            MateKind::Group { members } => {
                for member in members {
                    walk_part(w, member);
                }
            }
            MateKind::Width(WidthMate { first_wall, second_wall, tab }) => {
                walk_part(w, first_wall);
                walk_part(w, second_wall);
                walk_part(w, tab);
            }
            MateKind::Tangent(TangentMate { first, second }) => {
                for surface in [first, second] {
                    let TangentSurface { owner, surface: on } = surface;
                    walk_part(w, owner);
                    anchor(w, on);
                }
            }
        }
    }
}

impl Walk for RelationRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let RelationRec { id, name: _, kind: _, first, second, ratio: _, sense: _, phase: _ } = self;
        walk_own(w, id);
        for slot in [first, second] {
            let RelationSlot { joint, slot: _ } = slot;
            walk_part(w, joint);
        }
    }
}

impl Walk for CompPatternRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let CompPatternRec { id, name: _, parent, source, layout, copies, made: _ } = self;
        walk_own(w, id);
        walk_part(w, parent);
        walk_part(w, source);
        match layout {
            CompPatternLayout::Linear(rows) => {
                let CompRows { first, second, third } = rows.as_mut();
                for row in [first, second, third] {
                    let CompRow { direction: _, step: _, count: _, along } = row;
                    if let Some(along) = along {
                        walk_axis(w, along);
                    }
                }
            }
            CompPatternLayout::Circular { axis, angle: _, count: _ } => walk_axis(w, axis),
        }
        for copy in copies {
            walk_part(w, copy);
        }
    }
}

/// Walks the references of a line a pattern of components turns about or runs along.
fn walk_axis(w: &mut dyn Walker, axis: &mut CompPatternAxis) {
    match axis {
        CompPatternAxis::Fixed { origin: _, direction: _ } => {}
        CompPatternAxis::Datum(datum) => walk_input(w, datum),
        CompPatternAxis::Body(on) => axis_on_body(w, on),
        CompPatternAxis::Line(line) => walk_input(w, line),
    }
}

impl Walk for ExternalRefRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ExternalRefRec { id, consumer, source } = self;
        walk_own(w, id);
        walk_part(w, consumer);
        match source {
            ExternalSource::Face { body: of, face: read }
            | ExternalSource::Edge { body: of, edge: read }
            | ExternalSource::Vertex { body: of, vertex: read } => {
                walk_body(w, of);
                topo(w, read);
            }
            ExternalSource::Body { body } => walk_body(w, body),
            ExternalSource::Sketch { sketch } => walk_input(w, sketch),
        }
    }
}
