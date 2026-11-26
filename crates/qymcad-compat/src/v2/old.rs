//! The document of schema 2 as its own serde types, copied from the build that wrote it: the shapes as the file holds
//! them and nothing more. What the file holds that is derived - the meshes of the bodies (the bundle keeps them beside
//! the text), the exact edges of the contours, the errors of the last rebuild, the readings of joints - is not used:
//! the rebuild makes it again.

pub(crate) mod assembly;
pub(crate) mod feature;
pub(crate) mod names;
pub(crate) mod shape;
pub(crate) mod sketch;

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use assembly::{Component, ExternalRef, Joint, MateConnector, MateConstraint, MateRelation};
use feature::{DatumAxis, DatumPoint, FeatureNode, WorkPlane};
use names::{ElemSnapshot, NameTable};
use shape::{Rgb3, positional};
use sketch::{Point2, Sketch};

/// The units of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum Units {
    #[default]
    Mm,
    Inch,
}

/// The properties of a document; `created` is an ISO-8601 time in UTC, empty when never saved; `saved_by` names the
/// build that wrote the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct DocMeta {
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) author: String,
    #[serde(default)]
    pub(crate) version: String,
    #[serde(default)]
    pub(crate) comment: String,
    #[serde(default)]
    pub(crate) created: String,
    #[serde(default)]
    pub(crate) saved_by: String,
}

/// A contour of the document: whether it closes, and its polyline, read only to find which text a loop of letters
/// belongs to and which curves an open chain runs along. Its exact edges and the curve each was cut from are derived
/// and not used, but they are read by their shapes: left to be skipped as fields the type does not name, the parser
/// looks ahead through every bracket to guess what each one holds (measured on a sample of 26 335 contours in a
/// release build: not read in 200 s; with the two fields typed, the whole document of 57 MB in 0.7 s).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Contour {
    #[serde(default)]
    pub(crate) points: Vec<Point2>,
    pub(crate) closed: bool,
    #[serde(default)]
    edges: Vec<ContourEdge>,
    #[serde(default)]
    edge_src: Vec<u64>,
}

/// An exact edge of a stored contour as schema 2 wrote it, read only by its shape (see [`Contour`]): every kind the
/// released builds wrote, the cubic Bezier piece of a spline before the spline became one B-spline included.
#[derive(Clone, Debug, PartialEq, Deserialize)]
enum ContourEdge {
    Line { a: Point2, b: Point2 },
    Arc { a: Point2, b: Point2, center: Point2, ccw: bool },
    Circle { center: Point2, r: f64 },
    Oval { centre: Point2, major: Point2, minor: Point2, from: f64, sweep: f64 },
    Cubic { a: Point2, c1: Point2, c2: Point2, b: Point2 },
    Spline(ContourSpline),
}

/// A spline edge of a stored contour: a clamped cubic B-spline by its knots and poles.
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct ContourSpline {
    knots: Vec<f64>,
    poles: Vec<Point2>,
}

/// A body of the document. Its mesh and faces live in the bundle beside the text and are derived; its name, whether
/// it is shown, are the person's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Body {
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default = "yes")]
    pub(crate) visible: bool,
}

/// What a file written before a switch was kept reads for it.
fn yes() -> bool {
    true
}

/// A global parameter: its name, its formula, and the number it came to.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Param {
    pub(crate) name: String,
    pub(crate) expr: String,
    pub(crate) value: f64,
}

/// What a named value names.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum DimTarget {
    Sketch { sketch: u64, refs: Vec<u64> },
    Feature { node: u64, key: String },
}

/// A name given to a value of a sketch or of a node.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct NamedDim {
    pub(crate) name: String,
    pub(crate) target: DimTarget,
}

/// The embedded original of an import; its bytes lie under `sources/<id>.<ext>`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct SourceFile {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) ext: String,
}

positional!(
    /// The colour of one face, by its descriptor.
    FaceColour { face: u32, colour: Rgb3 }
);

positional!(
    /// The colours of the triangles of a mesh: the distinct colours and, per triangle, the place of its colour.
    TriColours { palette: Vec<Rgb3>, places: Vec<u8> }
);

/// The text `document.ron` of a schema-2 bundle.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct DocumentFile {
    #[serde(default)]
    pub(crate) units: Units,
    #[serde(default)]
    pub(crate) meta: DocMeta,
    #[serde(default)]
    pub(crate) next_id: u64,
    #[serde(default)]
    pub(crate) names: NameTable,
    #[serde(default)]
    pub(crate) contours: Vec<Contour>,
    #[serde(default)]
    pub(crate) contour_ids: Vec<u64>,
    #[serde(default)]
    pub(crate) contour_ents: BTreeMap<u64, Vec<u64>>,
    #[serde(default)]
    pub(crate) contour_parent: BTreeMap<u64, u64>,
    #[serde(default)]
    pub(crate) bodies: Vec<Body>,
    #[serde(default)]
    pub(crate) imported_bodies: Vec<u64>,
    #[serde(default)]
    pub(crate) part_colors: BTreeMap<u64, Rgb3>,
    #[serde(default)]
    pub(crate) face_colors: BTreeMap<u64, Vec<FaceColour>>,
    #[serde(default)]
    pub(crate) tri_colors: BTreeMap<u64, TriColours>,
    #[serde(default)]
    pub(crate) planes: Vec<WorkPlane>,
    #[serde(default)]
    pub(crate) sketches: Vec<Sketch>,
    #[serde(default)]
    pub(crate) timeline: Vec<FeatureNode>,
    #[serde(default)]
    pub(crate) components: Vec<Component>,
    #[serde(default)]
    pub(crate) root: u64,
    /// The part or assembly the released program had stepped into when it saved; it opened the file there.
    #[serde(default)]
    pub(crate) active_component: Option<u64>,
    #[serde(default)]
    pub(crate) datum_points: Vec<DatumPoint>,
    #[serde(default)]
    pub(crate) datum_axes: Vec<DatumAxis>,
    #[serde(default)]
    pub(crate) connectors: Vec<MateConnector>,
    #[serde(default)]
    pub(crate) joints: Vec<Joint>,
    #[serde(default)]
    pub(crate) mate_constraints: Vec<MateConstraint>,
    #[serde(default)]
    pub(crate) relations: Vec<MateRelation>,
    #[serde(default)]
    pub(crate) external_refs: Vec<ExternalRef>,
    #[serde(default)]
    pub(crate) named_dims: Vec<NamedDim>,
    #[serde(default)]
    pub(crate) sources: Vec<SourceFile>,
    #[serde(default)]
    pub(crate) parameters: Vec<Param>,
    #[serde(default)]
    pub(crate) feat_dims: BTreeMap<u64, BTreeMap<String, String>>,
    #[serde(default)]
    pub(crate) edge_refs: BTreeMap<u64, Vec<ElemSnapshot>>,
    #[serde(default)]
    pub(crate) face_refs: BTreeMap<u64, Vec<ElemSnapshot>>,
    #[serde(default)]
    pub(crate) rollback: Option<u64>,
    #[serde(default)]
    pub(crate) placed_refs: Vec<u64>,
    #[serde(default)]
    pub(crate) node_warnings: BTreeMap<u64, Warning>,
    /// The nodes the released program refused in its last rebuild; what it said is not read - this build says its
    /// own refusal when it rebuilds them.
    #[serde(default, deserialize_with = "keys_only")]
    pub(crate) node_errors: BTreeSet<u64>,
}

/// The keys of a map read, its values skipped unread: the nodes of `node_errors`, whose words this build does not say.
fn keys_only<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<BTreeSet<u64>, D::Error> {
    reader.deserialize_map(KeysOnly)
}

/// The reader of the keys of a map ([`keys_only`]).
struct KeysOnly;

impl<'de> serde::de::Visitor<'de> for KeysOnly {
    type Value = BTreeSet<u64>;

    fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("a map of nodes")
    }

    fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<BTreeSet<u64>, M::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<u64>()? {
            let _skipped: serde::de::IgnoredAny = map.next_value()?;
            keys.insert(key);
        }
        Ok(keys)
    }
}

/// A warning the released program kept beside a node from its last rebuild. Only these four were ever put there: the
/// blends that dropped edges or stepped back, a reference found by place, an import kept as it came.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) enum Warning {
    EdgesDropped { asked: u32, dropped: u32 },
    RefFoundByPlace,
    ImportKeptAsItCame,
    BuiltSteppedBack,
}
