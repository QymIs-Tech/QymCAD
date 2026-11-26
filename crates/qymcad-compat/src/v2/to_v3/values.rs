//! The parts of the document beside the records: the parameters, the names given to values, the colours files gave,
//! the embedded originals, the properties and the settings, and the counts of what the bodies of schema 2 held that
//! schema 3 keeps nowhere.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{
    ArrayDirection, ArrayStep, AutoName, Axis2, Axis3, BodyMarks, Colours, CompPatternField, CompPatternValue,
    ConnectorField, ConnectorValue, CreatedAt, DatumNumber, DatumValue, DimensionValue, DocMeta, DocSettings,
    FaceColour, FeatureField, FeatureKind, FeatureValue, Id, JointSlot, JointValue, Name, NameGiven, NameKind, Node,
    ParamRec, PatternField, PatternNumber, SketchItem, SketchItemValue, SlotRole, SourceEntry, SourceRec,
    TriangleColours, Units, ValueKey, Visibility,
};
use qymcad_math::Rgb;
use qymcad_value::Ident;

use super::super::old::sketch::EntityKind as OldEntity;
use super::super::old::sketch::Sketch as OldSketch;
use super::super::old::{
    DimTarget, DocMeta as OldMeta, DocumentFile as OldDocument, Param, Units as OldUnits, Warning as OldWarning,
};
use super::sketch::Sketches;
use super::timeline::Built;
use super::{Ctx, id};
use crate::kept::KeptWarning;
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// THE NAME EACH PARAMETER TAKES, in the order of the old document: a name a formula cannot read (`a+a`, `2w`, the
/// name of a constant) or taken twice is renamed, as the released program kept such a parameter and let it be
/// renamed - the nearest readable name, told apart from the names taken before it by a number (`a_a`, `a_a_2`);
/// `None` where no readable name can be made.
pub(crate) fn param_names(old: &OldDocument) -> Vec<Option<Ident>> {
    let mut taken: Vec<Ident> = Vec::new();
    old.parameters
        .iter()
        .map(|param| {
            let base = Ident::readable(&param.name);
            let apart = qymcad_doc::apart::apart_by(
                base.as_str(),
                &|name: &str| taken.iter().any(|t| t.as_str() == name),
                &|k| format!("{}_{k}", base.as_str()),
            );
            let name = Ident::new(&apart).ok();
            taken.extend(name.clone());
            name
        })
        .collect()
}

/// `text` with every place a parameter of `params` is named by the name it took in `names` (same order): the longest
/// name first, each place once, only where the name stands whole - not inside a longer name - as the released
/// program renamed a parameter in its formulas. A name taken as it was changes nothing.
pub(crate) fn renamed_in(text: &str, params: &[Param], names: &[Option<Ident>]) -> String {
    let mut renames: Vec<Renamed<'_>> = (0..params.len())
        .filter_map(|k| {
            let from = params.get(k)?.name.as_str();
            let to = names.get(k)?.as_ref()?.as_str();
            (from != to).then_some(Renamed { from, to })
        })
        .collect();
    renames.sort_by_key(|r| core::cmp::Reverse(r.from.len()));
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let before_ok = text[..at].chars().next_back().is_none_or(|c| !word(c));
        let found = renames.iter().find(|r| {
            rest.starts_with(r.from) && before_ok && rest[r.from.len()..].chars().next().is_none_or(|c| !word(c))
        });
        if let Some(r) = found {
            out.push_str(r.to);
            at += r.from.len();
        } else if let Some(c) = rest.chars().next() {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}

/// A parameter of schema 2 renamed: its old name and the name it took.
struct Renamed<'a> {
    from: &'a str,
    to: &'a str,
}

/// THE PARAMETERS: every one whose name a formula can read, once, under the name [`param_names`] gave it.
pub(crate) fn params(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<ParamRec>, ParamRec>, UpgradeRefusal> {
    let mut out = BTreeMap::new();
    for index in 0..cx.old.parameters.len() {
        let Some(param) = cx.old.parameters.get(index) else { continue };
        let Some(name) = cx.param_names.get(index).cloned().flatten() else {
            cx.left(LeftWhat::ParamName);
            continue;
        };
        let value = cx.typed(&param.expr, param.value);
        let made = ParamRec { id: cx.fresh()?, name, value, comment: String::new() };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// THE NAMES GIVEN TO VALUES, each to the value of schema 3 its target is, in the order schema 2 listed them (the order
/// they were named in, which the table of parameters lists); a name taken by a parameter or already given is told
/// apart by a number, a name whose target is gone is counted left out.
pub(crate) fn names(
    cx: &mut Ctx<'_>,
    sketches: &Sketches,
    built: &Built,
    taken_by: &BTreeMap<Id<ParamRec>, ParamRec>,
) -> Result<Vec<NameGiven>, UpgradeRefusal> {
    let mut out: Vec<NameGiven> = Vec::new();
    // the names the parameters were given, renamed as [`params`] renamed them
    let params: Vec<&str> = taken_by.values().map(|p| p.name.as_str()).collect();
    for named in &cx.old.named_dims {
        let Ok(wanted) = Ident::new(&named.name) else {
            cx.left(LeftWhat::ValueName);
            continue;
        };
        // a name a parameter or a value named before took is told apart, numbered as `w_2`: schema 3 keeps every
        // name once, and the released program marked the second of two the same ambiguous
        let taken = |name: &str| params.contains(&name) || out.iter().any(|given| given.name.as_str() == name);
        let apart = qymcad_doc::apart::apart_by(wanted.as_str(), &taken, &|k| format!("{}_{k}", wanted.as_str()));
        let Ok(name) = Ident::new(&apart) else {
            cx.left(LeftWhat::ValueName);
            continue;
        };
        let key = match &named.target {
            DimTarget::Sketch { sketch, refs } => {
                let mut refs = refs.clone();
                refs.sort_unstable();
                match sketches.dimensions.iter().find(|d| d.sketch == *sketch && d.key == refs) {
                    Some(d) => {
                        Some(ValueKey::Dimension(DimensionValue { sketch: id(*sketch)?, constraint: d.constraint }))
                    }
                    None => None,
                }
            }
            DimTarget::Feature { node, key } => feature_key(cx, built, *node, key)?,
        };
        match key {
            Some(key) => out.push(NameGiven { name, key }),
            None => cx.left(LeftWhat::ValueName),
        }
    }
    Ok(out)
}

/// An axis of the world by the letter schema 2 named it with.
fn axis_of(letter: &str) -> Option<Axis3> {
    match letter {
        "x" => Some(Axis3::X),
        "y" => Some(Axis3::Y),
        "z" => Some(Axis3::Z),
        _ => None,
    }
}

/// The value of schema 3 number `key` of old record `owner` is, by the kind of the record.
fn feature_key(cx: &Ctx<'_>, built: &Built, owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    let old = cx.old;
    if let Some(node) = built.timeline.nodes.get(&id::<Node>(owner)?) {
        return Ok(node_key(node, key));
    }
    if old.planes.iter().any(|p| p.id == owner) {
        return plane_key(owner, key);
    }
    if old.datum_points.iter().any(|p| p.id == owner) {
        return datum_point_key(owner, key);
    }
    if old.datum_axes.iter().any(|a| a.id == owner) {
        return datum_axis_key(owner, key);
    }
    if old.joints.iter().any(|j| j.id == owner) {
        return joint_key(owner, key);
    }
    if old.connectors.iter().any(|c| c.id == owner) {
        return connector_key(owner, key);
    }
    if old.relations.iter().any(|r| r.id == owner) {
        return relation_key(owner, key);
    }
    sketch_key(&old.sketches, owner, key)
}

/// The value of schema 3 a number of an old plane is.
fn plane_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    let field = match key {
        "dist" => DatumNumber::Offset,
        "tilt_x" => DatumNumber::TiltX,
        "tilt_y" => DatumNumber::TiltY,
        "turn" => DatumNumber::Turn,
        _ => return Ok(None),
    };
    Ok(Some(ValueKey::Datum(DatumValue::Plane { datum: id(owner)?, field })))
}

/// The value of schema 3 a number of an old datum point is.
fn datum_point_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    Ok(match axis_of(key) {
        Some(axis) => Some(ValueKey::Datum(DatumValue::Point { datum: id(owner)?, field: DatumNumber::At(axis) })),
        None => None,
    })
}

/// The value of schema 3 a number of an old datum axis is.
fn datum_axis_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    let field = match key {
        "ox" => Some(DatumNumber::At(Axis3::X)),
        "oy" => Some(DatumNumber::At(Axis3::Y)),
        "oz" => Some(DatumNumber::At(Axis3::Z)),
        "dx" => Some(DatumNumber::Direction(Axis3::X)),
        "dy" => Some(DatumNumber::Direction(Axis3::Y)),
        "dz" => Some(DatumNumber::Direction(Axis3::Z)),
        _ => None,
    };
    Ok(match field {
        Some(field) => Some(ValueKey::Datum(DatumValue::Axis { datum: id(owner)?, field })),
        None => None,
    })
}

/// The value of schema 3 a number of an old joint is.
fn joint_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    let (slot, role) = match key {
        "angle" => (JointSlot::First, SlotRole::Drive),
        "offset" => (JointSlot::Second, SlotRole::Drive),
        "offset2" => (JointSlot::Third, SlotRole::Drive),
        "min0" => (JointSlot::First, SlotRole::LimitMin),
        "min1" => (JointSlot::Second, SlotRole::LimitMin),
        "min2" => (JointSlot::Third, SlotRole::LimitMin),
        "max0" => (JointSlot::First, SlotRole::LimitMax),
        "max1" => (JointSlot::Second, SlotRole::LimitMax),
        "max2" => (JointSlot::Third, SlotRole::LimitMax),
        _ => return Ok(None),
    };
    Ok(Some(ValueKey::Joint(JointValue { joint: id(owner)?, slot, role })))
}

/// The value of schema 3 a number of an old connector is.
fn connector_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    let field = if key == "turn" { Some(ConnectorField::Turn) } else { axis_of(key).map(ConnectorField::Offset) };
    Ok(match field {
        Some(field) => Some(ValueKey::Connector(ConnectorValue { connector: id(owner)?, field })),
        None => None,
    })
}

/// The value of schema 3 a number of an old relation is: its ratio.
fn relation_key(owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    Ok((key == "ratio").then(|| id(owner)).transpose()?.map(ValueKey::Relation))
}

/// The value of schema 3 a number of an item of an old sketch is: a pattern, a text, the centre of a polygon or of
/// an ellipse.
fn sketch_key(sketches: &[OldSketch], owner: u64, key: &str) -> Result<Option<ValueKey>, UpgradeRefusal> {
    for sketch in sketches {
        let item = if sketch.patterns.iter().any(|p| p.id == owner) {
            let field = match key {
                "count" => PatternField::Count,
                "count2" => PatternField::SecondCount,
                "dx" => PatternField::Step(Axis2::X),
                "dy" => PatternField::Step(Axis2::Y),
                "dx2" => PatternField::SecondStep(Axis2::X),
                "dy2" => PatternField::SecondStep(Axis2::Y),
                "angle" => PatternField::TotalAngle,
                _ => return Ok(None),
            };
            Some(SketchItem::Pattern(PatternNumber { pattern: id(owner)?, field }))
        } else if sketch.texts.iter().any(|t| t.id == owner) {
            (key == "height").then(|| id(owner)).transpose()?.map(SketchItem::TextHeight)
        } else if sketch.points.iter().any(|p| p.id == owner) {
            centre_item(sketch, owner, key)?
        } else {
            continue;
        };
        return Ok(match item {
            Some(item) => Some(ValueKey::SketchItem(SketchItemValue { sketch: id(sketch.id)?, item })),
            None => None,
        });
    }
    Ok(None)
}

/// A number held under the centre of a polygon or of an ellipse.
fn centre_item(
    sketch: &super::super::old::sketch::Sketch,
    centre: u64,
    key: &str,
) -> Result<Option<SketchItem>, UpgradeRefusal> {
    let polygon = sketch.figures.iter().find(|f| {
        f.curves.iter().any(|c| {
            sketch
                .entities
                .iter()
                .any(|e| e.id == *c && matches!(e.kind, OldEntity::Circle { center, .. } if center == centre))
        })
    });
    if let Some(polygon) = polygon {
        let figure = id(polygon.id)?;
        return Ok(match key {
            "sides" => Some(SketchItem::PolygonSides(figure)),
            "turn" => Some(SketchItem::PolygonTurn(figure)),
            _ => None,
        });
    }
    let ellipse = sketch.entities.iter().find(|e| matches!(e.kind, OldEntity::Ellipse { c, .. } if c == centre));
    let Some(ellipse) = ellipse else { return Ok(None) };
    let entity = id(ellipse.id)?;
    Ok(match key {
        "w" => Some(SketchItem::EllipseWidth(entity)),
        "h" => Some(SketchItem::EllipseHeight(entity)),
        "turn" => Some(SketchItem::EllipseTurn(entity)),
        _ => None,
    })
}

/// The value of schema 3 number `key` of a node is.
fn node_key(node: &Node, key: &str) -> Option<ValueKey> {
    let field = node_field(&node.kind, key)?;
    match field {
        Field::Feature(field) => Some(ValueKey::Feature(FeatureValue { node: node.id, field })),
        Field::Pattern(field) => {
            if let FeatureKind::CompPattern(pattern) = node.kind {
                Some(ValueKey::CompPattern(CompPatternValue { pattern, field }))
            } else {
                None
            }
        }
    }
}

/// A number of a node: of the node itself, or of the pattern of components it holds.
enum Field {
    Feature(FeatureField),
    Pattern(CompPatternField),
}

/// The step of a linear array along `direction` and `axis`.
fn step(direction: ArrayDirection, axis: Axis3) -> Field {
    Field::Feature(FeatureField::Step(ArrayStep { direction, axis }))
}

/// The field of schema 3 the key `key` of schema 2 names on a node of `kind`.
fn node_field(kind: &FeatureKind, key: &str) -> Option<Field> {
    use FeatureField as F;
    let f = |field: FeatureField| Some(Field::Feature(field));
    match (kind, key) {
        (FeatureKind::Prism(_), "height") | (FeatureKind::PushFace(_), "dist") => f(F::Distance),
        (FeatureKind::Prism(_), "down") => f(F::SecondDistance),
        (FeatureKind::Revolve(_) | FeatureKind::Draft(_) | FeatureKind::CircularArray(_), "angle") => f(F::Angle),
        (FeatureKind::Primitive(_), "dx") => f(F::Width),
        (FeatureKind::Primitive(_), "dy") => f(F::Depth),
        (FeatureKind::Primitive(_), "dz" | "h") => f(F::Height),
        (FeatureKind::Primitive(_), "r" | "r1" | "major") | (FeatureKind::Fillet(_), "radius") => f(F::Radius),
        (FeatureKind::Primitive(_), "r2" | "minor") => f(F::SecondRadius),
        (FeatureKind::Primitive(_), "n") => f(F::Sides),
        (FeatureKind::Chamfer(_), "dist") => f(F::ChamferDistance),
        (FeatureKind::Chamfer(_), "d2") => f(F::ChamferSecond),
        (FeatureKind::Shell(_) | FeatureKind::Thicken(_), "thickness") => f(F::Thickness),
        (FeatureKind::OffsetSurface(_), "dist") => f(F::OffsetDistance),
        (FeatureKind::Stitch(_), "tol") => f(F::StitchTolerance),
        (FeatureKind::SplitFace(_) | FeatureKind::SplitBody(_), "offset") => f(F::SplitOffset),
        (FeatureKind::CircularArray(_), "count") => f(F::Count(ArrayDirection::First)),
        (FeatureKind::LinearArray(_), _) => linear_field(key),
        (FeatureKind::Hole(_), _) => hole_field(key),
        (FeatureKind::Thread(_) | FeatureKind::Auger(_), _) => helix_field(key),
        (FeatureKind::Move(_), "dx") => f(F::Move(Axis3::X)),
        (FeatureKind::Move(_), "dy") => f(F::Move(Axis3::Y)),
        (FeatureKind::Move(_), "dz") => f(F::Move(Axis3::Z)),
        (FeatureKind::MeshRecognised(_), "tol") => f(F::RecogniseTolerance),
        (FeatureKind::MeshRecognised(_), "sharp") => f(F::SharpAngle),
        (FeatureKind::MeshRecognised(_) | FeatureKind::MeshSolid(_), "simplify") => f(F::Simplify),
        (FeatureKind::Import(_) | FeatureKind::MeshPiece(_), "scale") => f(F::Scale),
        (FeatureKind::CompPattern(_), _) => comp_pattern_field(key),
        _ => None,
    }
}

/// A number of a linear array.
fn linear_field(key: &str) -> Option<Field> {
    let (direction, rest) = match key.as_bytes().last() {
        Some(b'2') => (ArrayDirection::Second, &key[..key.len() - 1]),
        Some(b'3') => (ArrayDirection::Third, &key[..key.len() - 1]),
        _ => (ArrayDirection::First, key),
    };
    match rest {
        "dx" => Some(step(direction, Axis3::X)),
        "dy" => Some(step(direction, Axis3::Y)),
        "dz" => Some(step(direction, Axis3::Z)),
        "count" => Some(Field::Feature(FeatureField::Count(direction))),
        _ => None,
    }
}

/// A number of a hole.
fn hole_field(key: &str) -> Option<Field> {
    let field = match key {
        "diameter" => FeatureField::Diameter,
        "depth" => FeatureField::HoleDepth,
        "dia2" => FeatureField::SecondDiameter,
        "depth2" => FeatureField::SecondDepth,
        "off_u" => FeatureField::ShiftU,
        "off_v" => FeatureField::ShiftV,
        _ => return None,
    };
    Some(Field::Feature(field))
}

/// A number of a thread or an auger.
fn helix_field(key: &str) -> Option<Field> {
    let field = match key {
        "length" => FeatureField::Length,
        "lead_in" => FeatureField::LeadIn,
        "lead_out" => FeatureField::LeadOut,
        "nominal" => FeatureField::Nominal,
        "pitch" => FeatureField::Pitch,
        "fit" => FeatureField::Fit,
        "crest_r" => FeatureField::CrestRadius,
        "root_r" => FeatureField::RootRadius,
        "angle" => FeatureField::ProfileAngle,
        "depth" => FeatureField::ThreadDepth,
        "starts" => FeatureField::Starts,
        "outer" => FeatureField::OuterDiameter,
        "thickness" => FeatureField::FlightThickness,
        "edge_r" => FeatureField::EdgeRadius,
        _ => return None,
    };
    Some(Field::Feature(field))
}

/// A number of a pattern of components.
fn comp_pattern_field(key: &str) -> Option<Field> {
    let field = match key {
        "count" => CompPatternField::Count(ArrayDirection::First),
        "count2" => CompPatternField::Count(ArrayDirection::Second),
        "count3" => CompPatternField::Count(ArrayDirection::Third),
        "cstep" => CompPatternField::Step(ArrayDirection::First),
        "cstep2" => CompPatternField::Step(ArrayDirection::Second),
        "cstep3" => CompPatternField::Step(ArrayDirection::Third),
        "cangle" => CompPatternField::Angle,
        _ => return None,
    };
    Some(Field::Pattern(field))
}

/// A colour of schema 3.
fn rgb(colour: &super::super::old::shape::Rgb3) -> Rgb {
    Rgb { r: colour.r, g: colour.g, b: colour.b }
}

/// THE COLOURS files gave, each by the part the body it was kept under belongs to.
pub(crate) fn colours(cx: &mut Ctx<'_>, _built: &Built) -> Result<Colours, UpgradeRefusal> {
    let old = cx.old;
    let mut colours = Colours::default();
    let part_of = |cx: &Ctx<'_>, body: u64| cx.bodies.get(&body).map(|at| at.part);
    for (body, colour) in &old.part_colors {
        if let Some(part) = part_of(cx, *body) {
            colours.parts.insert(id(part)?, rgb(colour));
        }
    }
    for (body, faces) in &old.face_colors {
        let Some(part) = part_of(cx, *body) else { continue };
        let mut list = Vec::with_capacity(faces.len());
        for face in faces {
            if let Some(name) = cx.names.name(old, face.face) {
                list.push(FaceColour { face: name, colour: rgb(&face.colour) });
            }
        }
        colours.faces.entry(id(part)?).or_default().extend(list);
    }
    for (body, tris) in &old.tri_colors {
        let Some(part) = part_of(cx, *body) else { continue };
        let palette = tris.palette.iter().map(rgb).collect();
        if let Some(made) = TriangleColours::new(palette, tris.places.clone()) {
            colours.triangles.insert(id(part)?, made);
        }
    }
    Ok(colours)
}

/// THE EMBEDDED ORIGINALS, their bytes left for the bundle to put back from `sources/<id>.<ext>`.
pub(crate) fn sources(old: &OldDocument) -> Result<BTreeMap<Id<SourceRec>, SourceEntry>, UpgradeRefusal> {
    let mut out = BTreeMap::new();
    for source in &old.sources {
        let entry = SourceEntry {
            file_name: source.name.clone(),
            extension: source.ext.clone(),
            bytes: Arc::from(Vec::new()),
            side: Vec::new(),
        };
        out.insert(id(source.id)?, entry);
    }
    Ok(out)
}

/// THE PROPERTIES. When the document was started is read from its ISO-8601 time; an empty or unreadable one reads as
/// not recorded.
pub(crate) fn meta(old: &OldMeta) -> DocMeta {
    DocMeta {
        title: old.title.clone(),
        author: old.author.clone(),
        version: old.version.clone(),
        comment: old.comment.clone(),
        created: unix_seconds(&old.created).map(|unix_seconds| CreatedAt { unix_seconds }),
    }
}

/// THE SETTINGS.
pub(crate) fn settings(old: &OldDocument) -> DocSettings {
    DocSettings {
        units: match old.units {
            OldUnits::Mm => Units::Millimetre,
            OldUnits::Inch => Units::Inch,
        },
    }
}

/// Seconds since the epoch of a time written `YYYY-MM-DDTHH:MM:SSZ`: its first nineteen characters, read in UTC (what
/// follows them - the `Z`, a fraction - is not read). `None` for a text that is not such a time or not a date.
fn unix_seconds(text: &str) -> Option<i64> {
    let written = text.trim().get(..19)?;
    chrono::NaiveDateTime::parse_from_str(written, "%Y-%m-%dT%H:%M:%S").ok().map(|at| at.and_utc().timestamp())
}

/// WHAT THE STEP KEEPS OF THE BODIES, by the body each old body became: the released program named a body when it made
/// it ("name-body#9", its turn among every body made by then) and showed that name, translated, ever after; a name the
/// person typed is kept as typed. An old body with no name of its own was shown by its place in the list
/// (`name-body#<place + 1>`), and keeps that number. A body its own tick hid stays hidden.
pub(crate) fn body_marks(cx: &Ctx<'_>) -> BodyMarks {
    let mut names = BTreeMap::new();
    let mut hidden = Vec::new();
    for (place, body) in cx.old.bodies.iter().enumerate() {
        let Some(at) = cx.bodies.get(&body.id).and_then(|at| at.body_ref().ok()) else { continue };
        let _named = names.insert(at, body_name(&body.name, place));
        if !body.visible {
            hidden.push(at);
        }
    }
    let mut marks = BodyMarks::of(names);
    for body in hidden {
        marks.set_visibility(body, Visibility::Hidden);
    }
    marks
}

/// The name of schema 3 of an old body's name, the body standing at `place` in the old list.
fn body_name(text: &str, place: usize) -> Name {
    let by_place = qymcad_value::count32(place).saturating_add(1);
    if text.is_empty() {
        return Name::Auto(AutoName { kind: NameKind::Body, ordinal: by_place });
    }
    if let Some(number) = text.strip_prefix("name-body#") {
        let ordinal = number.parse::<u32>().ok().filter(|n| *n > 0).unwrap_or(by_place);
        return Name::Auto(AutoName { kind: NameKind::Body, ordinal });
    }
    Name::Given(text.to_owned())
}

/// THE WARNINGS THE FILE KEPT beside the nodes the step keeps, by the node of schema 3: the released program showed
/// them in yellow from the moment the file opened, before any rebuild.
pub(crate) fn warnings(old: &OldDocument, built: &Built) -> BTreeMap<Id<Node>, KeptWarning> {
    let mut kept = BTreeMap::new();
    for (raw, warning) in &old.node_warnings {
        let Some(node) = kept_node(*raw, built) else { continue };
        let said = match *warning {
            OldWarning::EdgesDropped { asked, dropped } => KeptWarning::EdgesDropped { asked, dropped },
            OldWarning::RefFoundByPlace => KeptWarning::FoundByPlace,
            OldWarning::ImportKeptAsItCame => KeptWarning::KeptAsItCame,
            OldWarning::BuiltSteppedBack => KeptWarning::SteppedBack,
        };
        let _kept = kept.insert(node, said);
    }
    kept
}

/// THE NODES THE RELEASED PROGRAM REFUSED in its last rebuild, among those the step keeps, by the node of schema 3:
/// they open refused, standing on the bodies the file kept.
pub(crate) fn refused(old: &OldDocument, built: &Built) -> BTreeSet<Id<Node>> {
    old.node_errors.iter().filter_map(|raw| kept_node(*raw, built)).collect()
}

/// The node of schema 3 the old node `raw` became: a sketch or a datum shared its id with its node in schema 2; its
/// node of schema 3 has an id of its own and holds the record by the old id.
fn kept_node(raw: u64, built: &Built) -> Option<Id<Node>> {
    let holds = |node: &Node| record_held(&node.kind) == Some(raw);
    let same = id::<Node>(raw).ok().filter(|node| built.timeline.nodes.contains_key(node));
    same.or_else(|| built.timeline.nodes.values().find(|node| holds(node)).map(|node| node.id))
}

/// The old id of the sketch or datum a node holds.
fn record_held(kind: &FeatureKind) -> Option<u64> {
    if let FeatureKind::Sketch(record) = kind {
        return Some(record.raw());
    }
    if let FeatureKind::Plane(record) = kind {
        return Some(record.raw());
    }
    if let FeatureKind::Point(record) = kind {
        return Some(record.raw());
    }
    if let FeatureKind::Axis(record) = kind {
        return Some(record.raw());
    }
    None
}

/// The counts of what the bodies of schema 2 held that schema 3 keeps nowhere: a name given to a body whose node the
/// step did not keep, a body brought in from a mesh with no step that makes it.
pub(crate) fn bodies_left(cx: &mut Ctx<'_>) {
    let old = cx.old;
    for body in &old.bodies {
        let auto = body.name.is_empty() || body.name.starts_with("name-");
        if !auto && !cx.bodies.contains_key(&body.id) {
            cx.left(LeftWhat::BodyName);
        }
    }
    let made = |body: &u64| old.timeline.iter().any(|n| super::timeline::makes(&n.kind, *body));
    for body in &old.imported_bodies {
        if !made(body) {
            cx.left(LeftWhat::BodyWithoutStep);
        }
    }
}

#[cfg(test)]
mod tests;
