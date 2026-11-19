//! The walks of the datums, the parameters, the embedded sources and the free contours. A datum's definition (the plane it is offset
//! from, the points an axis runs through, the face or edge it stands on) is its input: when it is gone the datum
//! stays with its definition and its rebuild is red.

use super::{
    AxisRec, FreeContourRec, ParamRec, PlaneRec, PointRec, SourceRec, Walk, Walker, walk_body, walk_input, walk_own,
};

use super::topo::topo;
use crate::records::{AxisDef, OffsetBase, PlaneDef, PlaneOffset, PlaneTilt, PointDef};

impl Walk for ParamRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ParamRec { id, name: _, value: _, comment: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for SourceRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let SourceRec { id, file_name: _, extension: _, bytes: _, side: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for FreeContourRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        // its curves name nothing; whether they join is the audit's check of the free contours
        let FreeContourRec { id, edges: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for PlaneRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let PlaneRec { id, name: _, def, turn: _ } = self;
        walk_own(w, id);
        match def {
            PlaneDef::Manual { origin: _, normal: _ } => {}
            PlaneDef::Offset(offset) => {
                let PlaneOffset { from, offset: _, tilt } = offset.as_mut();
                let PlaneTilt { about_x: _, about_y: _ } = tilt;
                match from {
                    OffsetBase::World(_) => {}
                    OffsetBase::Face(face) => topo(w, face),
                    OffsetBase::Plane(plane) => walk_input(w, plane),
                    OffsetBase::GoneBody(body) => walk_body(w, body),
                }
            }
        }
    }
}

impl Walk for PointRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let PointRec { id, name: _, def } = self;
        walk_own(w, id);
        match def {
            PointDef::Manual { at: _ } => {}
            PointDef::AtVertex { vertex } => topo(w, vertex),
        }
    }
}

impl Walk for AxisRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let AxisRec { id, name: _, def } = self;
        walk_own(w, id);
        match def {
            AxisDef::Manual { origin: _, direction: _ } => {}
            AxisDef::TwoPoints { from, to } => {
                walk_input(w, from);
                walk_input(w, to);
            }
            AxisDef::FromEdge { edge: geometry } | AxisDef::FromFace { face: geometry } => topo(w, geometry),
            AxisDef::GoneBody { body } => walk_body(w, body),
        }
    }
}
