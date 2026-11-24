//! THE ARROWS OF THE RADII OF A FILLET: an arrow out of the corner of each edge the fillet rounds, along the bisector
//! of its two faces, dragged it moves a radius by the millimetres dragged - the fillet's radius (or its chord) at the
//! middle of the first edge picked; each edge's own radius at its middle while "Radius per edge" is ticked; each
//! point's radius at the point. The one job owned here: these arrows' specs and where they stand.

use qymcad_math::Relative;
use qymcad_tool::{
    Drives, FieldKey, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, Lit, SlotKey, SwitchKey,
    ToolRead, ToolState,
};

use super::count_end::CountEnds;
use super::point_arrow::{PointsRead, points_on};
use crate::common::{PartFault, bare, element_of};

/// The share of an edge an arrow of its radius stands at: its middle.
const MIDDLE: f64 = 0.5;
/// The share the fillet's arrow moves to where a point of its edge stands at the middle: a quarter along.
const QUARTER: f64 = 0.25;
/// How near the middle a point stands for the fillet's arrow to move off it, as a share: a tenth of the edge keeps the
/// two arrows 60 points apart on an edge 600 points long on the screen.
const BESIDE: f64 = 0.1;

/// The keys the arrows of the radii read: the slots of the edges and the points, the switch of a radius per edge, and
/// the fields they drive.
pub(super) struct RadiusKeys<'a> {
    /// The edges picked.
    pub(super) edges: &'a SlotKey,
    /// The points along the edges.
    pub(super) points: &'a SlotKey,
    /// "Radius per edge".
    pub(super) per_edge: &'a SwitchKey,
    /// The fillet's radius.
    pub(super) radius: &'a FieldKey,
    /// The fillet's chord.
    pub(super) chord: &'a FieldKey,
    /// Each edge's own radius.
    pub(super) own: &'a FieldKey,
    /// Each point's share along its edge.
    pub(super) share: &'a FieldKey,
    /// Each point's radius.
    pub(super) at_point: &'a FieldKey,
}

/// The arrows of the radii: their handles and the keys they read.
pub(super) struct RadiusArrows {
    whole: HandleKey,
    chord: HandleKey,
    own: HandleKey,
    point: HandleKey,
    edges: SlotKey,
    points: SlotKey,
    per_edge: SwitchKey,
    radius: FieldKey,
    chord_field: FieldKey,
    own_field: FieldKey,
    share: FieldKey,
    at_point: FieldKey,
}

impl RadiusArrows {
    /// The arrows of the radii the keys `keys` name.
    pub(super) fn new(keys: &RadiusKeys<'_>) -> Result<RadiusArrows, PartFault> {
        Ok(RadiusArrows {
            whole: HandleKey::new("radius-arrow")?,
            chord: HandleKey::new("chord-arrow")?,
            own: HandleKey::new("edge-radius-arrow")?,
            point: HandleKey::new("point-radius-arrow")?,
            edges: keys.edges.clone(),
            points: keys.points.clone(),
            per_edge: keys.per_edge.clone(),
            radius: keys.radius.clone(),
            chord_field: keys.chord.clone(),
            own_field: keys.own.clone(),
            share: keys.share.clone(),
            at_point: keys.at_point.clone(),
        })
    }

    /// The specs of the arrows: the fillet's radius, its chord, each edge's own radius, each point's radius. Each is
    /// laid only while the box shows the field it drives.
    pub(super) fn specs(&self) -> Vec<HandleSpec> {
        vec![
            HandleSpec::of_command(&self.whole, HandleKind::Arrow, Drives::Field(self.radius.clone())),
            HandleSpec::of_command(&self.chord, HandleKind::Arrow, Drives::Field(self.chord_field.clone())),
            HandleSpec::of_command(&self.own, HandleKind::Arrow, Drives::EachItem(self.own_field.clone())),
            HandleSpec::of_command(&self.point, HandleKind::Arrow, Drives::EachItem(self.at_point.clone())),
        ]
    }

    /// Where the arrows stand: out of the corner of each edge (the fillet's radius and chord at the first edge picked,
    /// with no radius per edge, each edge's own with it), and at each point along its edge. The fillet's arrow stands
    /// at the middle of the edge, or a quarter along where a point of the first edge stands there, so the two are both
    /// in reach.
    pub(super) fn places(&self, state: &ToolState, read: &ToolRead<'_>, ends: &CountEnds) -> Vec<HandlePlace> {
        let mut places = Vec::new();
        let points = points_on(PointsRead { state, read, ends }, &self.points, &self.share);
        let out_at = |edge: qymcad_select::SubRef, share: f64| {
            let on = read.facts.edge_at(edge.body(), &bare(edge.name()), Relative::of(share))?;
            let out = read.facts.edge_out(edge.body(), &bare(edge.name()), Relative::of(share))?;
            Some(Out { at: on.at, out })
        };
        let edges: Vec<qymcad_select::SubRef> =
            state.values(&self.edges).iter().filter_map(element_of).map(|element| element.sub).collect();
        if state.lit(&self.per_edge) == Lit::On {
            for (item, edge) in (0_u32..).zip(&edges) {
                if let Some(Out { at, out }) = out_at(*edge, MIDDLE) {
                    places.push(place(&self.own, at, out, HandleItem::Item { at: item }));
                }
            }
        } else if let Some(first) = edges.first() {
            let crowded = points.iter().any(|p| p.edge == *first && (p.share - MIDDLE).abs() < BESIDE);
            if let Some(Out { at, out }) = out_at(*first, if crowded { QUARTER } else { MIDDLE }) {
                places.push(place(&self.whole, at, out, HandleItem::Whole));
                places.push(place(&self.chord, at, out, HandleItem::Whole));
            }
        }
        for point in &points {
            if let Some(Out { at, out }) = out_at(point.edge, point.share) {
                places.push(place(&self.point, at, out, HandleItem::Item { at: point.item }));
            }
        }
        places
    }
}

/// Where an arrow out of a corner stands and the way it points.
#[derive(Clone, Copy)]
struct Out {
    at: qymcad_math::Point3,
    out: qymcad_math::Unit3,
}

/// An arrow `handle` at `at` pointing `out`, a millimetre dragged a millimetre of its radius, standing for `item`.
fn place(handle: &HandleKey, at: qymcad_math::Point3, out: qymcad_math::Unit3, item: HandleItem) -> HandlePlace {
    HandlePlace { handle: handle.clone(), at, dir: out, rate: HandleRate::AsDragged, item }
}
