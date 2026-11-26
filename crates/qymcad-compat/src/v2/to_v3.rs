//! The step itself: a schema-2 document read into the records of schema 3.
//!
//! [`Ctx`] carries what every part of the step reads: the old document, the ids it hands out for records schema 2 did
//! not keep (constraints, notes, the points of a frame that was never made), the body each old body id became, the
//! translation of the old table of names, the formulas of `feat_dims` and which of them found a place, and the count
//! of what was left out. The parts are one module each, in the order they run in [`convert`]: the bodies the timeline
//! keeps first, since a sketch on a face, a datum on an edge and a connector on a vertex name them.

mod apart;
mod assembly;
mod constraint;
mod contour;
mod copies;
mod datum;
mod feature;
mod finish;
mod free;
mod held;
mod holders;
mod order;
mod sketch;
mod timeline;
mod topo;
mod values;

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, U64Deserializer};

use qymcad_doc::{AutoName, DocumentFile, Id, Name, NameKind, Producer, Value};
use qymcad_value::Formula;

use super::FROM;
use super::old::DocumentFile as OldDocument;
use crate::kept::KeptNames;
use crate::note::{LeftOut, LeftWhat};
use crate::refusal::UpgradeRefusal;

use timeline::BodyAt;
use topo::Names;

/// What the step made: the document of schema 3, what found no place in it, and the names of what the bundle kept.
pub(crate) struct V3 {
    /// The document.
    pub(crate) file: DocumentFile,
    /// What was left out, each kind once.
    pub(crate) left_out: Vec<LeftOut>,
    /// The names the faces and bodies the bundle kept beside the document are shown under.
    pub(crate) kept: KeptNames,
}

/// A formula of `feat_dims`: the record it is kept under and the key of its number.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DimSpot {
    /// The record.
    pub(crate) owner: u64,
    /// The key.
    pub(crate) key: String,
}

/// What every part of the step reads and writes.
pub(crate) struct Ctx<'a> {
    /// The old document.
    pub(crate) old: &'a OldDocument,
    /// The next id handed out for a record schema 2 did not keep.
    next: u64,
    /// What was left out, by kind.
    left: BTreeMap<LeftWhat, u32>,
    /// The formulas of `feat_dims` that found a place.
    used: BTreeSet<DimSpot>,
    /// The body each old body id became: the node that makes it and its slot. Only the bodies of the nodes kept.
    pub(crate) bodies: BTreeMap<u64, BodyAt>,
    /// The translation of the old table of names.
    pub(crate) names: Names,
    /// The root assembly.
    pub(crate) root: u64,
    /// The name each parameter of schema 2 takes, in its order: a name a formula cannot read renamed to the nearest
    /// one it can (`None` where none can be made); the formulas reading it are written with that name.
    pub(crate) param_names: Vec<Option<qymcad_value::Ident>>,
}

/// The id of kind `T` an old record number stands for. The ids of schema 2 are kept as they are: a face is named after
/// the ids of the node and the curve that made it in both schemas.
pub(crate) fn id<T>(raw: u64) -> Result<Id<T>, UpgradeRefusal> {
    let reader: U64Deserializer<ValueError> = raw.into_deserializer();
    Id::<T>::deserialize(reader).map_err(|_| UpgradeRefusal::Broken { schema: FROM, record: raw })
}

/// The refusal of an old record `record` that names a record of the wrong kind or none.
pub(crate) fn broken(record: u64) -> UpgradeRefusal {
    UpgradeRefusal::Broken { schema: FROM, record }
}

impl<'a> Ctx<'a> {
    /// The context of a step over `old`.
    fn new(old: &'a OldDocument) -> Ctx<'a> {
        let greatest = greatest_id(old);
        Ctx {
            old,
            next: old.next_id.max(greatest).saturating_add(1),
            left: BTreeMap::new(),
            used: BTreeSet::new(),
            bodies: BTreeMap::new(),
            names: Names::new(old),
            root: old.root,
            param_names: values::param_names(old),
        }
    }

    /// A fresh id for a record schema 2 did not keep.
    pub(crate) fn fresh<T>(&mut self) -> Result<Id<T>, UpgradeRefusal> {
        let raw = self.next;
        self.next = self.next.saturating_add(1);
        id(raw)
    }

    /// Counts one record of kind `what` left out.
    pub(crate) fn left(&mut self, what: LeftWhat) {
        *self.left.entry(what).or_insert(0) += 1;
    }

    /// The formula kept for number `key` of record `owner`, when there is one that is not blank; it counts as placed.
    pub(crate) fn formula_text(&mut self, owner: u64, key: &str) -> Option<String> {
        let text = self.old.feat_dims.get(&owner)?.get(key)?.trim().to_owned();
        if text.is_empty() {
            return None;
        }
        self.used.insert(DimSpot { owner, key: key.to_owned() });
        Some(text)
    }

    /// Number `key` of record `owner` as a value: the formula kept for it where the reader of formulas takes it, the
    /// number `stored` otherwise. A formula the reader refuses is counted left out; the number it came to stays.
    pub(crate) fn value(&mut self, owner: u64, key: &str, stored: f64) -> Value {
        self.formula(owner, key).unwrap_or_else(|| Value::literal(stored))
    }

    /// The formula kept for number `key` of record `owner` as a value, when there is one the reader takes.
    pub(crate) fn formula(&mut self, owner: u64, key: &str) -> Option<Value> {
        let text = self.formula_text(owner, key)?;
        self.parsed(&text)
    }

    /// A formula typed as `text`, when the reader of formulas takes it; counted left out when it does not.
    ///
    /// A formula that reads a name the old document gives nothing (no parameter, no named dimension) is counted left
    /// out and its number kept: the released program matched names letter for letter, failed such a formula and kept
    /// the number the value stood at. Reported behaviour: a dimension typed as `H_okna` beside the parameter `H_Okna`
    /// came up as a formula of an unknown name, and the extrusions of its sketch stood red.
    pub(crate) fn parsed(&mut self, text: &str) -> Option<Value> {
        let text = values::renamed_in(text, &self.old.parameters, &self.param_names);
        if let Ok(formula) = Formula::parse(&text) {
            let known = |name: &str| {
                self.param_names.iter().flatten().any(|p| p.as_str() == name)
                    || self.old.named_dims.iter().any(|d| d.name == name)
            };
            if formula.names().all(|name| known(name.as_str())) {
                return Some(match formula.as_literal() {
                    Some(number) => Value::literal(number),
                    None => Value::formula(formula),
                });
            }
        }
        self.left(LeftWhat::Formula);
        None
    }

    /// Number `key` of record `owner` as a value turned to the other side: its number negated, or its formula
    /// written as `-(...)`, so a formula keeps the names it reads. Schema 3 keeps the side of an extrusion, the way
    /// of a revolve and the side of a plate as the sign of their number, where schema 2 kept a flag beside it.
    pub(crate) fn negated(&mut self, owner: u64, key: &str, stored: f64) -> Value {
        match self.formula_text(owner, key).map(|text| turned(&text)) {
            Some(Some(text)) => self.parsed(&text).unwrap_or_else(|| Value::literal(-stored)),
            Some(None) => {
                self.left(LeftWhat::Formula);
                Value::literal(-stored)
            }
            None => Value::literal(-stored),
        }
    }

    /// A value typed as `text` with `stored` the number it came to: the formula, or the number when the text is blank
    /// or refused.
    pub(crate) fn typed(&mut self, text: &str, stored: f64) -> Value {
        let text = text.trim();
        if text.is_empty() {
            return Value::literal(stored);
        }
        self.parsed(text).unwrap_or_else(|| Value::literal(stored))
    }

    /// What was left out, each kind once in the order of [`LeftWhat`].
    fn left_out(&self) -> Vec<LeftOut> {
        self.left.iter().map(|(what, count)| LeftOut { what: *what, count: *count }).collect()
    }

    /// The formulas of `feat_dims` no part of the step placed, counted left out.
    fn unplaced_formulas(&mut self) {
        let mut unplaced = 0u32;
        for (owner, keys) in &self.old.feat_dims {
            for (key, text) in keys {
                let spot = DimSpot { owner: *owner, key: key.clone() };
                if !text.trim().is_empty() && !self.used.contains(&spot) {
                    unplaced = unplaced.saturating_add(1);
                }
            }
        }
        for _ in 0..unplaced {
            self.left(LeftWhat::FormulaWithoutPlace);
        }
    }

    /// The next id the allocator of the document hands out.
    fn next_id(&self) -> u64 {
        self.next
    }
}

/// The greatest record number the old document holds, so the ids handed out by the step never meet one of them.
fn greatest_id(old: &OldDocument) -> u64 {
    let mut greatest = old.root;
    let mut see = |raw: u64| greatest = greatest.max(raw);
    old.timeline.iter().for_each(|n| see(n.id));
    old.components.iter().for_each(|c| see(c.id));
    old.contour_ids.iter().copied().for_each(&mut see);
    for sketch in &old.sketches {
        see(sketch.id);
        sketch.points.iter().for_each(|p| see(p.id));
        sketch.entities.iter().for_each(|e| see(e.id));
        sketch.texts.iter().for_each(|t| see(t.id));
        sketch.patterns.iter().for_each(|p| see(p.id));
        sketch.figures.iter().for_each(|f| see(f.id));
        sketch.projections.iter().for_each(|p| see(p.id));
        sketch.offsets.iter().for_each(|o| see(o.id));
    }
    old.planes.iter().for_each(|p| see(p.id));
    old.datum_points.iter().for_each(|p| see(p.id));
    old.datum_axes.iter().for_each(|a| see(a.id));
    old.connectors.iter().for_each(|c| see(c.id));
    old.joints.iter().for_each(|j| see(j.id));
    old.mate_constraints.iter().for_each(|m| see(m.id));
    old.relations.iter().for_each(|r| see(r.id));
    old.external_refs.iter().for_each(|r| see(r.id));
    old.sources.iter().for_each(|s| see(s.id));
    old.bodies.iter().for_each(|b| see(b.id));
    greatest
}

/// THE NAME OF A RECORD as schema 2 kept it: a catalogue key the program made (`feat-name-fillet`, `name-body#2`,
/// `name-plane`) becomes a made name of `kind` with the ordinal `ordinal`; anything else is the person's own text.
pub(crate) fn name_of(text: &str, kind: NameKind, ordinal: u32) -> Name {
    let made = text.is_empty()
        || ["feat-name-", "name-", "conn-", "joint-", "constraint-", "relation-"].iter().any(|prefix| {
            text.starts_with(prefix)
                && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '#')
        });
    if made { Name::Auto(AutoName { kind, ordinal: ordinal.max(1) }) } else { Name::Given(text.to_owned()) }
}

/// Ordinals by kind, in the order records are met.
#[derive(Default)]
pub(crate) struct Ordinals {
    counted: BTreeMap<NameKind, u32>,
}

impl Ordinals {
    /// The next ordinal of `kind`, from 1.
    pub(crate) fn next(&mut self, kind: NameKind) -> u32 {
        let at = self.counted.entry(kind).or_insert(0);
        *at = at.saturating_add(1);
        *at
    }
}

/// WHICH ITEMS OF THE SKETCHES THE STEP SETS APART, found by the part of the step that reads the sketches. The names of
/// the faces a moved curve makes are read in the sketches themselves (the face a sketch lies on, the edges a projection
/// follows), so the moves are known before the step starts; the step hands its fresh ids out in one order, so its own
/// plan moves the items to the same ids.
fn apart_of(old: &OldDocument) -> Result<apart::Apart, UpgradeRefusal> {
    let mut cx = Ctx::new(old);
    let kept = timeline::bodies(&mut cx)?;
    assembly::components(&mut cx)?;
    let sketches = sketch::sketches(&mut cx, &kept)?;
    apart::plan(&mut cx, &sketches.records)
}

/// THE STEP: the old document read into the records of schema 3.
pub(crate) fn convert(old: &OldDocument) -> Result<V3, UpgradeRefusal> {
    let mut cx = Ctx::new(old);
    cx.names.moved(&apart_of(old)?);
    let kept = timeline::bodies(&mut cx)?;
    let components = assembly::components(&mut cx)?;
    let mut sketches = sketch::sketches(&mut cx, &kept)?;
    let apart = apart::plan(&mut cx, &sketches.records)?;
    let planes = datum::planes(&mut cx)?;
    let points = datum::points(&mut cx)?;
    let axes = datum::axes(&mut cx)?;
    let mut built = timeline::nodes(&mut cx, &kept, &sketches)?;
    let joined = assembly::joined(&mut cx, &built.comp_patterns)?;
    let params = values::params(&mut cx)?;
    let mut names = values::names(&mut cx, &sketches, &built, &params)?;
    let colours = values::colours(&mut cx, &built)?;
    let mut readers = apart::Readers { timeline: &mut built.timeline, names: &mut names };
    apart::sketch_items_apart(&apart, &mut sketches.records, &mut readers);
    order::planes_before_sketches(&mut built.timeline, &order::Datums { sketches: &sketches.records, planes: &planes });
    let sources = values::sources(old)?;
    let free_contours = free::free_contours(old)?;
    cx.unplaced_formulas();
    for _ in &old.placed_refs {
        cx.left(LeftWhat::PlacedMark);
    }
    values::bodies_left(&mut cx);
    // the shapes the released kernel kept carry the names current for their own bodies: read as kept, not followed
    // through the merges of later nodes
    let released = topo::every_name(old, &mut cx.names.as_kept()).into_values().collect();
    let kept = KeptNames {
        faces: topo::every_face(old, &mut cx.names),
        edges: topo::every_edge(old, &mut cx.names),
        released,
        bodies: cx.bodies.iter().filter_map(|(raw, at)| Some((*raw, at.body_ref().ok()?))).collect(),
        warnings: values::warnings(old, &built),
        refused: values::refused(old, &built),
    };
    let file = DocumentFile {
        saved_by: Producer { build: old.meta.saved_by.clone() },
        next_id: cx.next_id(),
        meta: values::meta(&old.meta),
        settings: values::settings(old),
        params,
        names,
        sketches: sketches.records,
        timeline: built.timeline,
        planes,
        points,
        axes,
        components,
        connectors: joined.connectors,
        joints: joined.joints,
        mates: joined.mates,
        relations: joined.relations,
        comp_patterns: built.comp_patterns,
        external_refs: joined.external_refs,
        sources,
        free_contours,
        colours,
        body_marks: values::body_marks(&cx),
        sections: BTreeMap::new(),
    };
    Ok(V3 { file, left_out: cx.left_out(), kept })
}

/// The text of a formula of the old file turned to the other side by the one negation door ([`Formula::negated`]): a
/// text that does not parse is given back as it is, for the reader of formulas to refuse; `None` for a formula the
/// door cannot wrap (past the depth of a formula).
pub(crate) fn turned(text: &str) -> Option<String> {
    match Formula::parse(text) {
        Ok(formula) => formula.negated().map(|turned| turned.text().to_owned()),
        Err(_) => Some(text.to_owned()),
    }
}
