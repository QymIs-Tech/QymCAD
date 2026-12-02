//! The import of a model file and its rescale: the one job of turning a read tree into parts and subassemblies.
//!
//! The file's tree comes in as its author built it: a node that carries a solid and nothing else is a part holding an
//! import node of that solid; a node with nodes in it is a subassembly (a solid of its own becomes a part inside it);
//! a group with nothing in it does not come in; a repeat of a product met before (the same solid of the file) is a
//! part repeating the first part that brought that solid in ([`InstanceFeature`]), the file holding the product once
//! and the document too, so an edit of the first is seen in every repeat. Several nodes at the top stand in a
//! subassembly named after the file, a single one stands alone. Every component stands where the file places it in
//! its parent, the bodies in their own coordinates, so a part can be moved and mated. The pieces of a mesh file come
//! in the same way, a part per piece. Every component that comes in is told apart by name from the ones already here
//! (`names`); the colours the file gives single faces stay on the import node by the place of each face
//! ([`ImportFeature::face_colours`]), for the rebuild to map onto the faces' names.
//!
//! The factor a file is taken at scales the assembly about the file's zero, not each part about its own: the factor
//! is the scale value of every import node, and the shifts of the placements the import made are taken by it too, the
//! repeats included. Measured on sample files: a cube came in at 1 mm and a cow at 10 mm, and an IGES bearing and a
//! hammer that both say "millimetres" at 0.1 mm and 38.9 m - so the factor is asked, and changed later by a rescale.
//! The factor is judged by the spec the import kind declares for its scale field: zero and a negative factor are
//! refused.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, DocView, Edit, FeatureCode, FeatureField, FeatureKind, FeatureValue, Grounding,
    Id, ImportFeature, InputSlot, InstanceFeature, MeshPieceFeature, Name, Node, NodePlace, NodeState, Refusal,
    RefusalPlace, SourceItem, SourceRec, TriangleColours, Value, ValueInput, ValueKey, ValueRefusal, Visibility,
    evaluate, set_value,
};
use qymcad_kernel_port::{ExactTree, ImportNode};
use qymcad_math::{Placement, Rgb, tol};
use qymcad_phrase::{Phrase, key};

use super::{assembly_target, source_gone};
use crate::operation::said;
use crate::{
    Applied, ImportScale, Imported, LandImport, MeshPieceRead, MeshTree, RescaleImport, SourceFile, Specs, field_spec,
    kind_field_spec,
};

/// The field a refusal of the factor of an import is shown at.
const SCALE_SLOT: InputSlot = InputSlot { code: qymcad_value::code!("import-scale") };

/// Why an import may not land: the assembly it goes into is gone or is a part, the tree is broken or brings nothing
/// in, or the factor is not taken by the scale field of the kind of node the landing makes (a formula that does not
/// evaluate, zero, a negative number, a number outside the span a file is read at).
pub(super) fn import_refusal(view: DocView<'_>, land: &LandImport) -> Option<Refusal> {
    assembly_target(view, land.into).or_else(|| tree_refusal(&land.imported)).or_else(|| factor_of(view, land).err())
}

/// Why a rescale may not run: the file is gone, no import node reads it, or a node's spec refuses the factor.
pub(super) fn rescale_refusal(view: DocView<'_>, rescale: &RescaleImport) -> Option<Refusal> {
    if let Some(gone) = source_gone(view, rescale.source) {
        return Some(gone);
    }
    let readers = readers(view, rescale.source);
    if readers.is_empty() {
        return Some(said(
            Phrase::new(key!("land-rescale-reads-nothing")),
            RefusalPlace::Record(AnyId::Source(rescale.source)),
        ));
    }
    let input = input_of(&rescale.scale);
    readers.iter().find_map(|r| crate::value_checked(view, &scale_key(r.node), &input, &Specs).err())
}

/// Lands an import: the file embedded, then the tree.
///
/// # Errors
///
/// The refusal of the tree, of the factor by the spec of the import kind's scale field, of the timeline or of the
/// component tree.
pub(super) fn land_import(edit: &mut Edit<'_>, land: &LandImport) -> Result<Applied, Refusal> {
    let factor = factor_of(edit.view().as_view(), land)?;
    let mut taken = qymcad_doc::apart::taken(edit.view().as_view());
    taken.extend(land.shown.iter().cloned());
    let embedded = embed(edit, &land.source)?;
    let source = embedded.source;
    let made: Vec<AnyId> = embedded.made().into_iter().collect();
    let mut landing = Landing {
        source,
        scale: value_of(&land.scale),
        factor,
        stem: stem_of(&land.source),
        pieces: 0,
        unnamed: 0,
        taken,
        landed: BTreeMap::new(),
        made,
    };
    match &land.imported {
        Imported::Exact(tree) => land_exact(edit, &mut landing, tree, land.into)?,
        Imported::Mesh(mesh) => land_mesh(edit, &mut landing, mesh, land.into)?,
    }
    Ok(Applied { made: landing.made, removed: Vec::new() })
}

/// Sets the factor of every import node reading the file, and takes the shifts of the components the import made by
/// the change of the factor.
///
/// # Errors
///
/// The refusal of the value door for a node.
pub(super) fn rescale(edit: &mut Edit<'_>, rescale: &RescaleImport) -> Result<Applied, Refusal> {
    let readers = readers(edit.view().as_view(), rescale.source);
    let input = input_of(&rescale.scale);
    let mut ratios: BTreeMap<Id<ComponentRec>, f64> = BTreeMap::new();
    for reader in &readers {
        let key = scale_key(reader.node);
        let before = edit.base().evaluation.number(&key).ok();
        let set = set_value(edit, key, &input, &Specs)?;
        if let Some(before) = before.filter(|b| b.abs() > tol::VALUE) {
            ratios.entry(reader.part).or_insert(set.number / before);
        }
    }
    let repeats = repeats_of(edit.view().as_view(), &ratios);
    ratios.extend(repeats.into_iter().map(|r| (r.component, r.ratio)));
    let moved = import_group(edit.view().as_view(), &ratios);
    for change in moved {
        let placement = edit.view().component(change.component).map(|c| c.placement);
        if let Some(placement) = placement {
            edit.components().set_placement(change.component, scaled(placement, change.ratio))?;
        }
    }
    Ok(Applied::in_place())
}

/// The original a landing reads: embedded by it, or one the document keeps already.
#[derive(Clone, Copy, Debug)]
pub(super) struct Embedded {
    pub(super) source: Id<SourceRec>,
    pub(super) made: Made,
}

/// Whether a landing embedded its original or found it kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Made {
    /// Embedded by this landing: a record it made.
    New,
    /// Kept by the document already.
    Kept,
}

impl Embedded {
    /// The record the landing made, when it embedded the original.
    pub(super) fn made(self) -> Option<AnyId> {
        (self.made == Made::New).then_some(AnyId::Source(self.source))
    }
}

/// Embeds a file read from outside: what the landing that reads it writes first, in its own step. The original the
/// document keeps, brought in again from its row, is the same buffer and is not embedded a second time; a file read
/// from outside again is a file of its own, so that rescaling one of its landings leaves the other.
///
/// # Errors
///
/// [`qymcad_doc::IdTaken`] as a refusal, a fault of the id allocator.
pub(super) fn embed(edit: &mut Edit<'_>, file: &SourceFile) -> Result<Embedded, Refusal> {
    if let Some(kept) = edit.view().sources().iter().find(|kept| Arc::ptr_eq(&kept.bytes, &file.bytes)) {
        return Ok(Embedded { source: kept.id, made: Made::Kept });
    }
    let record = SourceRec {
        id: edit.new_id(),
        file_name: file.file_name.clone(),
        extension: file.extension.clone(),
        bytes: file.bytes.clone(),
        side: file.side.clone(),
    };
    Ok(Embedded { source: edit.sources().insert(record)?, made: Made::New })
}

/// An import node reading a file, and the part it belongs to.
#[derive(Clone, Copy, Debug)]
struct Reader {
    node: Id<Node>,
    part: Id<ComponentRec>,
}

/// The import and mesh piece nodes reading `source`, in timeline order.
fn readers(view: DocView<'_>, source: Id<SourceRec>) -> Vec<Reader> {
    view.timeline()
        .in_order()
        .filter(|n| source_read(&n.kind) == Some(source))
        .map(|n| Reader { node: n.id, part: n.part })
        .collect()
}

/// The file an import node reads, for the two kinds that read one.
fn source_read(kind: &FeatureKind) -> Option<Id<SourceRec>> {
    if let FeatureKind::Import(ImportFeature { source, .. }) = kind {
        Some(*source)
    } else if let FeatureKind::MeshPiece(MeshPieceFeature { source, .. }) = kind {
        Some(*source)
    } else {
        None
    }
}

/// The parts repeating a part of `ratios` ([`InstanceFeature`]): a repeat of a product of the file stands where the
/// file places it, so its shift is taken by the factor as its original's is.
fn repeats_of(view: DocView<'_>, ratios: &BTreeMap<Id<ComponentRec>, f64>) -> Vec<Rescaled> {
    view.timeline()
        .in_order()
        .filter_map(|n| {
            let FeatureKind::Instance(InstanceFeature { source }) = &n.kind else {
                return None;
            };
            ratios.get(source).map(|ratio| Rescaled { component: n.part, ratio: *ratio })
        })
        .filter(|r| !ratios.contains_key(&r.component))
        .collect()
}

/// The key of the factor of a node.
fn scale_key(node: Id<Node>) -> ValueKey {
    ValueKey::Feature(FeatureValue { node, field: FeatureField::Scale })
}

/// A component whose shift a rescale takes, and by how much.
#[derive(Clone, Copy, Debug)]
struct Rescaled {
    component: Id<ComponentRec>,
    ratio: f64,
}

/// The components an import made, with the change of the factor each takes: the parts that read the file, and every
/// assembly above them that holds nothing but such parts.
fn import_group(view: DocView<'_>, ratios: &BTreeMap<Id<ComponentRec>, f64>) -> Vec<Rescaled> {
    let mut out: Vec<Rescaled> = ratios.iter().map(|(c, r)| Rescaled { component: *c, ratio: *r }).collect();
    let mut seen: BTreeSet<Id<ComponentRec>> = ratios.keys().copied().collect();
    for (part, ratio) in ratios {
        for above in view.components().ancestry(*part).into_iter().skip(1) {
            if above == view.root() || !seen.insert(above) || !holds_only(view, above, ratios) {
                break;
            }
            out.push(Rescaled { component: above, ratio: *ratio });
        }
    }
    out
}

/// Whether every part standing in `assembly`, at any depth, is one of `parts`.
fn holds_only(view: DocView<'_>, assembly: Id<ComponentRec>, parts: &BTreeMap<Id<ComponentRec>, f64>) -> bool {
    let mut wave = vec![assembly];
    let mut met: BTreeSet<Id<ComponentRec>> = BTreeSet::from([assembly]);
    while let Some(at) = wave.pop() {
        for child in view.components().children(at) {
            if !met.insert(child.id) {
                continue;
            }
            match child.kind {
                ComponentKind::Part if !parts.contains_key(&child.id) => return false,
                ComponentKind::Part => {}
                ComponentKind::Assembly => wave.push(child.id),
            }
        }
    }
    true
}

/// A placement with its shift taken by `factor`; the turn stays.
fn scaled(placement: Placement, factor: f64) -> Placement {
    Placement { rotation: placement.rotation, shift: placement.shift * factor }
}

/// The number of the factor an import is taken at, judged by the spec the kind of node it makes declares for its scale
/// field ([`kind_field_spec`]: an exact solid's or a mesh piece's, above zero, within the span a file is read at), so
/// zero and a negative factor are refused at the field before anything lands. A formula reads the names of the
/// document as it stands.
fn factor_of(view: DocView<'_>, land: &LandImport) -> Result<f64, Refusal> {
    let refused = scale_refused;
    let code = match &land.imported {
        Imported::Exact(_) => FeatureCode::Import,
        Imported::Mesh(_) => FeatureCode::MeshPiece,
    };
    let spec = kind_field_spec(code, FeatureField::Scale).unwrap_or_else(|| field_spec(FeatureField::Scale));
    match &land.scale {
        ImportScale::AsFile => Ok(1.0),
        // a number typed reads no name: the document is evaluated only for a formula
        ImportScale::Factor(input @ ValueInput::Literal(_)) => input.judged(&spec, &BTreeMap::new()).map_err(refused),
        ImportScale::Factor(input) => input.judged(&spec, &evaluate(view.doc(), &Specs)).map_err(refused),
    }
}

/// The refusal of the factor at the field it is typed into.
fn scale_refused(cause: ValueRefusal) -> Refusal {
    cause.placed(RefusalPlace::Input(SCALE_SLOT))
}

/// The factor as the value an import node stores: the file as it is is 1.
fn value_of(scale: &ImportScale) -> Value {
    match scale {
        ImportScale::AsFile => Value::literal(1.0),
        ImportScale::Factor(ValueInput::Literal(number)) => Value::literal(*number),
        ImportScale::Factor(ValueInput::Formula(formula)) => Value::formula(formula.clone()),
    }
}

/// The factor as what is typed into a node's field.
fn input_of(scale: &ImportScale) -> ValueInput {
    match scale {
        ImportScale::AsFile => ValueInput::Literal(1.0),
        ImportScale::Factor(input) => input.clone(),
    }
}

/// The name of the file without its extension: what an unnamed group or piece of it is called.
fn stem_of(file: &SourceFile) -> String {
    let stem = Path::new(&file.file_name).file_stem().and_then(OsStr::to_str).unwrap_or_default();
    if stem.is_empty() { file.file_name.clone() } else { stem.to_owned() }
}

/// Why the read tree cannot land: it is broken, or it brings nothing in.
fn tree_refusal(imported: &Imported) -> Option<Refusal> {
    match imported {
        Imported::Exact(tree) => ExactPlan::of(tree).err(),
        Imported::Mesh(MeshTree { pieces }) => pieces.is_empty().then(empty),
    }
}

/// The refusal of a file that brings nothing in.
fn empty() -> Refusal {
    said(Phrase::new(key!("land-import-empty")), RefusalPlace::Whole)
}

/// The refusal of a tree whose nodes name a parent or a repeated product it does not hold, or stand inside
/// themselves.
fn broken() -> Refusal {
    said(Phrase::new(key!("land-import-tree-broken")), RefusalPlace::Whole)
}

/// The place `index` names among `count` things, when it names one.
fn place(index: u32, count: usize) -> Option<usize> {
    usize::try_from(index).ok().filter(|i| *i < count)
}

/// The tree of an exact file checked and ordered for landing.
#[derive(Debug)]
struct ExactPlan {
    /// For every node of the file, the nodes standing in it that bring something in, in file order.
    kids: Vec<Vec<usize>>,
    /// The nodes at the top that bring something in, in file order.
    tops: Vec<usize>,
    /// For every node, the solid it brings: its own, or that of the product it repeats.
    solids: Vec<Option<SourceItem>>,
    /// How many solids of the file come in: a repeat brings no solid of its own.
    pieces: usize,
}

impl ExactPlan {
    /// The plan of `tree`, or why it cannot land.
    fn of(tree: &ExactTree) -> Result<ExactPlan, Refusal> {
        let count = tree.nodes.len();
        let parents = tree
            .nodes
            .iter()
            .map(|n| match n.parent {
                None => Ok(None),
                Some(p) => place(p.index, count).map(Some).ok_or_else(broken),
            })
            .collect::<Result<Vec<Option<usize>>, Refusal>>()?;
        for start in 0..count {
            let mut at = parents.get(start).copied().flatten();
            let mut steps = 0_usize;
            while let Some(parent) = at {
                steps += 1;
                if steps > count {
                    return Err(broken());
                }
                at = parents.get(parent).copied().flatten();
            }
        }
        let solids =
            tree.nodes.iter().map(|n| solid_of(tree, n)).collect::<Result<Vec<Option<SourceItem>>, Refusal>>()?;
        let mut carrying: BTreeSet<usize> = BTreeSet::new();
        for (index, solid) in solids.iter().enumerate() {
            if solid.is_none() {
                continue;
            }
            let mut at = Some(index);
            while let Some(node) = at {
                if !carrying.insert(node) {
                    break;
                }
                at = parents.get(node).copied().flatten();
            }
        }
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut tops = Vec::new();
        for node in carrying {
            match parents.get(node).copied().flatten() {
                Some(parent) => {
                    if let Some(list) = kids.get_mut(parent) {
                        list.push(node);
                    }
                }
                None => tops.push(node),
            }
        }
        if tops.is_empty() {
            return Err(empty());
        }
        let pieces = solids.iter().flatten().map(|s| s.index).collect::<BTreeSet<u32>>().len();
        Ok(ExactPlan { kids, tops, solids, pieces })
    }
}

/// The solid a node brings: its own, or that of the product it repeats; refused when the file holds no such solid.
fn solid_of(tree: &ExactTree, node: &ImportNode) -> Result<Option<SourceItem>, Refusal> {
    let solid = match node.repeat_of {
        Some(first) if node.solid.is_none() => {
            place(first.index, tree.nodes.len()).and_then(|i| tree.nodes.get(i)).ok_or_else(broken)?.solid
        }
        Some(_) | None => node.solid,
    };
    match solid {
        Some(s) if place(s.index, tree.solids.len()).is_some() => Ok(Some(SourceItem { index: s.index })),
        Some(_) => Err(said(Phrase::new(key!("land-import-solid-missing")), RefusalPlace::Whole)),
        None => Ok(None),
    }
}

/// What every component and node of one import shares while it lands.
struct Landing {
    source: Id<SourceRec>,
    scale: Value,
    factor: f64,
    stem: String,
    /// How many solids or pieces the file brings.
    pieces: usize,
    /// How many unnamed ones have been named after the file so far.
    unnamed: usize,
    /// The typed names a new component is told apart from: those of the document and those given so far.
    taken: BTreeSet<String>,
    /// The part each solid of the file came in as, by the solid's place in the file: a repeat of it is that part once
    /// more.
    landed: BTreeMap<u32, Id<ComponentRec>>,
    made: Vec<AnyId>,
}

impl Landing {
    /// The name of a solid or piece: the file's, or the file name, numbered when the file brings more than one; told
    /// apart from the names already here.
    fn piece_name(&mut self, own: Option<&String>) -> Name {
        let wanted = if let Some(own) = own.filter(|o| !o.trim().is_empty()) {
            own.clone()
        } else {
            self.unnamed += 1;
            if self.pieces > 1 { format!("{} {}", self.stem, self.unnamed) } else { self.stem.clone() }
        };
        Name::Given(qymcad_doc::apart::apart(&wanted, &mut self.taken))
    }

    /// The name of a group: the file's, or the file name; told apart from the names already here.
    fn group_name(&mut self, own: Option<&String>) -> Name {
        let wanted = own.filter(|o| !o.trim().is_empty()).cloned().unwrap_or_else(|| self.stem.clone());
        Name::Given(qymcad_doc::apart::apart(&wanted, &mut self.taken))
    }
}

/// The name of a repeat of a product: the file's for it, else the name of the part it repeats. Not told apart: being
/// a repeat is what tells it from its original.
fn repeat_name(view: DocView<'_>, own: Option<&String>, first: Id<ComponentRec>) -> Name {
    match own.filter(|o| !o.trim().is_empty()) {
        Some(own) => Name::Given(own.clone()),
        None => view.component(first).map_or_else(|| Name::Given(String::new()), |c| c.name.clone()),
    }
}

/// A component to make.
struct NewComponent {
    name: Name,
    kind: ComponentKind,
    parent: Id<ComponentRec>,
    placement: Placement,
}

/// A part to make with its import node.
struct NewPiece {
    name: Name,
    parent: Id<ComponentRec>,
    placement: Placement,
    kind: FeatureKind,
    colour: Option<Rgb>,
    triangles: Option<TriangleColours>,
}

/// Where one node of the file lands.
#[derive(Clone, Copy)]
struct NodeAt {
    node: usize,
    parent: Id<ComponentRec>,
}

/// The tree of a file with its plan.
struct ExactWalk<'t> {
    tree: &'t ExactTree,
    plan: &'t ExactPlan,
}

/// Lands the tree of an exact file into `into`.
fn land_exact(
    edit: &mut Edit<'_>,
    landing: &mut Landing,
    tree: &ExactTree,
    into: Id<ComponentRec>,
) -> Result<(), Refusal> {
    let plan = ExactPlan::of(tree)?;
    landing.pieces = plan.pieces;
    let walk = ExactWalk { tree, plan: &plan };
    let parent = if plan.tops.len() == 1 {
        into
    } else {
        let name = landing.group_name(None);
        component(
            edit,
            landing,
            NewComponent { name, kind: ComponentKind::Assembly, parent: into, placement: Placement::IDENTITY },
        )?
    };
    for top in &plan.tops {
        land_exact_node(edit, landing, &walk, NodeAt { node: *top, parent })?;
    }
    Ok(())
}

/// Lands one node of an exact file and what stands in it.
fn land_exact_node(
    edit: &mut Edit<'_>,
    landing: &mut Landing,
    walk: &ExactWalk<'_>,
    at: NodeAt,
) -> Result<(), Refusal> {
    let Some(node) = walk.tree.nodes.get(at.node) else {
        return Ok(());
    };
    let solid = walk.plan.solids.get(at.node).copied().flatten();
    let kids = walk.plan.kids.get(at.node).map_or(&[][..], Vec::as_slice);
    let placement = scaled(node.place, landing.factor);
    if kids.is_empty() {
        if let Some(solid) = solid {
            solid_part(edit, landing, &SolidAt { node, solid, parent: at.parent, placement })?;
        }
        return Ok(());
    }
    let name = landing.group_name(node.name.as_ref());
    let group =
        component(edit, landing, NewComponent { name, kind: ComponentKind::Assembly, parent: at.parent, placement })?;
    if let Some(solid) = solid {
        solid_part(edit, landing, &SolidAt { node, solid, parent: group, placement: Placement::IDENTITY })?;
    }
    for kid in kids {
        land_exact_node(edit, landing, walk, NodeAt { node: *kid, parent: group })?;
    }
    Ok(())
}

/// A solid of the file to land as a part: the node that brings it, and where the part stands.
#[derive(Clone, Copy)]
struct SolidAt<'t> {
    node: &'t ImportNode,
    solid: SourceItem,
    parent: Id<ComponentRec>,
    placement: Placement,
}

/// Lands the part a node brings: the first time a solid of the file comes in, a part importing it with the colours the
/// file gives its faces; a repeat of it, a part repeating that first part ([`InstanceFeature`]).
fn solid_part(edit: &mut Edit<'_>, landing: &mut Landing, at: &SolidAt<'_>) -> Result<(), Refusal> {
    let SolidAt { node, solid, parent, placement } = *at;
    let piece = match landing.landed.get(&solid.index).copied() {
        Some(first) => NewPiece {
            name: repeat_name(edit.view().as_view(), node.name.as_ref(), first),
            parent,
            placement,
            kind: FeatureKind::Instance(InstanceFeature { source: first }),
            colour: node.colour,
            triangles: None,
        },
        None => NewPiece {
            name: landing.piece_name(node.name.as_ref()),
            parent,
            placement,
            kind: FeatureKind::Import(ImportFeature {
                source: landing.source,
                solid,
                scale: landing.scale.clone(),
                face_colours: node.face_colours.clone(),
            }),
            colour: node.colour,
            triangles: None,
        },
    };
    let first = matches!(piece.kind, FeatureKind::Import(_));
    let made = part(edit, landing, piece)?;
    if first {
        landing.landed.insert(solid.index, made);
    }
    Ok(())
}

/// Lands the pieces of a mesh file into `into`.
fn land_mesh(
    edit: &mut Edit<'_>,
    landing: &mut Landing,
    mesh: &MeshTree,
    into: Id<ComponentRec>,
) -> Result<(), Refusal> {
    landing.pieces = mesh.pieces.len();
    let parent = if mesh.pieces.len() > 1 {
        let name = landing.group_name(None);
        component(
            edit,
            landing,
            NewComponent { name, kind: ComponentKind::Assembly, parent: into, placement: Placement::IDENTITY },
        )?
    } else {
        into
    };
    for MeshPieceRead { name, place, item, colour, triangles } in &mesh.pieces {
        let piece = NewPiece {
            name: landing.piece_name(name.as_ref()),
            parent,
            placement: scaled(*place, landing.factor),
            kind: FeatureKind::MeshPiece(MeshPieceFeature {
                source: landing.source,
                piece: *item,
                scale: landing.scale.clone(),
            }),
            colour: *colour,
            triangles: triangles.clone(),
        };
        part(edit, landing, piece)?;
    }
    Ok(())
}

/// Makes a part with its import node and the colours the file gave it.
fn part(edit: &mut Edit<'_>, landing: &mut Landing, piece: NewPiece) -> Result<Id<ComponentRec>, Refusal> {
    let NewPiece { name, parent, placement, kind, colour, triangles } = piece;
    let part = component(edit, landing, NewComponent { name, kind: ComponentKind::Part, parent, placement })?;
    let node = Node {
        id: edit.new_id(),
        name: crate::feature::node_name(edit.view().as_view(), &kind),
        kind,
        part,
        state: NodeState::Active,
    };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    landing.made.push(AnyId::Node(node));
    if let Some(colour) = colour {
        edit.colours().parts.insert(part, colour);
    }
    if let Some(triangles) = triangles {
        edit.colours().triangles.insert(part, triangles);
    }
    Ok(part)
}

/// Makes a component last among the components of its parent.
fn component(edit: &mut Edit<'_>, landing: &mut Landing, new: NewComponent) -> Result<Id<ComponentRec>, Refusal> {
    let NewComponent { name, kind, parent, placement } = new;
    let order = edit.view().components().children(parent).map(|c| c.order.saturating_add(1)).max().unwrap_or(0);
    let record = ComponentRec {
        id: edit.new_id(),
        name,
        kind,
        parent: Some(parent),
        order,
        placement,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let id = edit.components().insert(record)?;
    landing.made.push(AnyId::Component(id));
    Ok(id)
}
