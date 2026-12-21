//! What a scene is made from: the revision of the document and its derived data, and the state of the view that
//! decides what of it is shown (the context worked in, what is being edited, the section, the looks the selection and
//! the tool in hand ask for, the switches of the view, the palette). The one job owned here is "name every input of
//! the scene", so the cache key ([`crate::SceneKey`]) can cover all of them and nothing else.

use std::collections::{BTreeSet, HashMap};

use qymcad_curve2::arrange::{Region, regions};
use qymcad_curve2::{Contour, Curve};
use qymcad_doc::{ContourRec, DocState, EntityRec, Id, ItemRef, LaidCurves, Node, SketchRec, Visibility};
use qymcad_math::{Plane, Point3, tol};
use qymcad_ops::{ClashFacts, ContextPath};
use qymcad_rebuild::Derived;
use qymcad_scheme::Palette;

/// Everything a scene is made from. Built by the viewport each frame from what it holds; [`crate::scene_of`] answers
/// from its cache when none of it changed.
#[derive(Clone, Copy)]
pub struct SceneInput<'a> {
    /// The revision of the document shown: its records and its number, which keys the cache.
    pub doc: &'a DocState,
    /// The derived data of that revision (or of the latest one built): bodies, node states, solved placements, the
    /// planes of sketches and the places of datums.
    pub derived: &'a Derived,
    /// The component worked in, from the root down.
    pub context: &'a ContextPath,
    /// What is being edited: the neighbours of an edited sketch are not drawn, the result of an edited feature gives
    /// way to the body it started from.
    pub editing: Editing,
    /// The section plane, when the view is cut.
    pub section: Option<SectionPlane>,
    /// The looks asked for single items: the selection's highlight and the tool in hand's ghosts and sketches in hand.
    pub tool_looks: &'a [ItemLook],
    /// The switches of the view.
    pub show: ShowRules,
    /// The items the person showed or hid one by one (the tick of a sketch in the tree). The document keeps whether a
    /// component or a body is shown; the tick of a sketch is view state, kept by the window, and comes in here.
    pub hand: &'a [HandShown],
    /// The colour scheme: the colours of bodies, sketches, datums and caps. Its fingerprint keys the cache.
    pub palette: &'a Palette,
    /// The door that reads the stored curves and contours of a sketch as exact curves.
    pub curves: &'a dyn SketchCurves,
    /// The items drawn carried past where they stand: the body or the sketch a gizmo drags, moved as the drag goes with
    /// no rebuild.
    pub carried: &'a [Carried],
    /// What the workbench worked in lays in the view beside the bodies of the CAD: the copies of parts a machining
    /// keeps and the table they stand on.
    pub laid: &'a [crate::LaidBody],
    /// The plate the workbench worked in asks laid beside what it lays.
    pub plate: Option<crate::LaidPlate>,
}

/// A BODY, A SKETCH OR A COPY DRAWN CARRIED by a placement on top of where it stands, in the frame of its part: the
/// body the gizmo of a part drags, the sketch moved on its plane, the copy an add-on lays again, moved rigidly as the
/// hand moves, as a part dragged in an assembly is drawn by its placement - no rebuild runs until the move is applied,
/// and what is built on a sketch carried stands where it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carried {
    /// The body.
    pub item: ItemRef,
    /// The placement it is carried by, in the frame of its part.
    pub by: qymcad_math::Placement,
}

/// THE WORLD `item` IS DRAWN AT, standing at `world`: carried by the first of `carried` that carries it, on top of
/// where it stands; at `world` when none does.
pub(crate) fn carried_world(
    carried: &[Carried],
    item: ItemRef,
    world: qymcad_math::Placement,
) -> qymcad_math::Placement {
    carried.iter().find(|one| one.item == item).map_or(world, |one| one.by.then(world))
}

/// What is being edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Editing {
    /// Nothing: the model as it stands.
    #[default]
    Nothing,
    /// A sketch is open: the bodies of components outside the context are not drawn, they get in the way of the
    /// drawing.
    Sketch(Id<SketchRec>),
    /// A feature is reopened: its result and everything built on it give way to the body it started from, so its
    /// faces and edges can be seen and picked again.
    Feature(Id<Node>),
}

/// The plane a section view cuts along. The side the normal points to is cut away; what lies on the plane or behind
/// it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionPlane {
    /// The plane in the world, already turned and shifted by the section's own handles.
    pub plane: Plane,
}

impl SectionPlane {
    /// The signed depth of a point past the plane: positive on the side cut away.
    #[must_use]
    pub fn depth(&self, p: Point3) -> f64 {
        self.plane.depth(p)
    }

    /// Whether a point lies on the side cut away.
    #[must_use]
    pub fn cuts_away(&self, p: Point3) -> bool {
        self.depth(p) > 0.0
    }
}

/// A look asked for one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemLook {
    /// The item: a body, a node (its body), a component (every body under it), a sketch, a datum.
    pub item: ItemRef,
    /// What is asked.
    pub ask: LookAsk,
}

/// What a look asks of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LookAsk {
    /// Painted as selected or under the pointer.
    Hot,
    /// Drawn see-through, in the blended pass.
    Ghost,
    /// A sketch the tool in hand works on: shown even with the outlines switched off, since what cannot be seen
    /// cannot be picked.
    InHand,
    /// A sketch of a part an add-on lays its copy of: it stands with the copy though the CAD stands aside and whatever
    /// component is worked in, and is hidden by its tick and by the switch of the sketches as in the CAD.
    Beside,
    /// A body that goes into a body of another part: painted in the colour of a clash ([`clash_looks`]).
    Clash,
}

/// The looks the clashes of an assembly ask: every body of a pair that goes into each other, or that the kernel could
/// not measure ("could not measure" is not "clear of each other"), painted in the colour of a clash. Nothing while
/// the clashes are not measured. The one way the answer of [`qymcad_ops::DerivedFacts::clashes`] reaches the colour of
/// a body: the viewport adds these to the looks it asks.
#[must_use]
pub fn clash_looks(clashes: &ClashFacts) -> Vec<ItemLook> {
    let ClashFacts::Measured(pairs) = clashes else { return Vec::new() };
    let mut looks: Vec<ItemLook> = Vec::new();
    for body in pairs.iter().flat_map(|pair| [pair.first, pair.second]) {
        let look = ItemLook { item: ItemRef::Body(body), ask: LookAsk::Clash };
        if !looks.contains(&look) {
            looks.push(look);
        }
    }
    looks
}

/// One item the person showed or hid by its tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HandShown {
    /// The item.
    pub item: ItemRef,
    /// Shown or hidden, as the person ticked it.
    pub visibility: Visibility,
}

/// The switches of the view that decide what is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct ShowRules {
    /// Whether the neighbours of the context are shown.
    pub neighbours: Neighbours,
    /// Whether sketches are drawn in the 3D view.
    pub sketches: Outlines,
    /// Whether the datums of the parts placed in the context are drawn in the 3D view.
    pub datums: Outlines,
    /// When the base planes of the component worked in stand.
    pub base_planes: BasePlaneRule,
    /// Whether a sketch an operation is made of is hidden while the person has not ticked it.
    pub used_sketches: UsedSketches,
    /// Whether the bodies stand behind a sketch open.
    pub sketch_bodies: SketchBodies,
    /// Whether the bodies of the CAD stand at all.
    pub cad: CadBodies,
}

/// Whether the bodies stand behind a sketch open: the switch "Show bodies" of the sketch, so a body in the way of the
/// drawing can be put aside. Reported behaviour: in a sketch the body could not be switched off from view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SketchBodies {
    /// They stand, see-through.
    #[default]
    Shown,
    /// None is drawn.
    Hidden,
}

/// Whether a sketch an operation is made of stands in the 3D view while the person has not ticked it either way: the
/// setting "Hide the sketch after the first operation".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UsedSketches {
    /// Shown, as every sketch.
    #[default]
    Shown,
    /// Hidden, except while it is open, the tool in hand works on it or the operation made of it is reopened.
    Hidden,
}

/// When the base planes stand in the 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BasePlaneRule {
    /// Only in an empty view, where they are what a first sketch is laid on.
    #[default]
    InEmptyView,
    /// Beside the bodies too: the tool in hand takes a plane, and a base plane clear of a body is clicked, as the
    /// released program offered the base planes while a sketch plane was chosen (`draw_sketch_plane_picker`, sized by
    /// the box of what is shown, `plane_pick_half_size`).
    Asked,
}

/// Whether the components beside the context are shown ("in context").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Neighbours {
    /// Not drawn: the context stands alone.
    #[default]
    Hidden,
    /// Drawn as ghosts: the parts of the assembly the context stands in with their sketches, and the datums of the
    /// assemblies above it, so they can be referred to.
    Ghosted,
}

/// Whether a kind of helper geometry (the sketches, the datums) is drawn in the 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Outlines {
    /// Every one shown in the context that its tick does not hide.
    #[default]
    Shown,
    /// Only what is open for editing and what the tool in hand asks for ([`LookAsk::InHand`]).
    OnlyInHand,
}

/// What of the helper geometry the switches of the workbenches leave drawn where the person stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct HelperOutlines {
    /// The sketches.
    pub sketches: Outlines,
    /// The datums of the parts placed in the context; the context's own datums stand by their ticks alone.
    pub datums: Outlines,
    /// Whether the bodies of the CAD stand at all: an add-on worked in shows what it lays itself instead.
    pub cad: CadBodies,
}

/// Whether the bodies of the CAD - with their sketches, datums and base planes - stand in the view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CadBodies {
    /// They stand.
    #[default]
    Shown,
    /// They stand aside for an add-on worked in.
    Aside,
}

/// The door that reads the stored geometry of a sketch as exact curves: a curve as a line, an arc, a circle, an
/// ellipse or a spline, and a contour as the outline its curves enclose. The program passes [`DocCurves`], which reads
/// through the document's doors ([`SketchRec::curve_as_laid`], [`SketchRec::geometry_curves`] and
/// [`ContourRec::region_in`], the rule [`SketchRec::contour_outline`] lays one contour by); a scene that never
/// draws sketches passes [`NoCurves`].
pub trait SketchCurves {
    /// The exact curve of `entity` as the points of `sketch` stand, or as the rebuild laid it for a curve of a
    /// projection that follows its body; `None` when a point is missing or the curve has no size.
    fn curve(&self, sketch: &SketchRec, entity: &EntityRec) -> Option<Curve>;

    /// The exact outline of each of `closed`, closed contours of curves of `sketch`, as its points stand, in the order
    /// given, each edge tagged with the curve it is cut from; `None` for one whose curves no longer enclose it. The
    /// scene asks only for contours of curves: a contour of a letter it lays itself from its text, by the one text
    /// door. Asked once for all the contours of a sketch, so the curves are arranged once: arranged for each contour,
    /// the sample of the report (973 curves, 26 000 closed contours) held the first frame of its scene for minutes.
    fn outlines(&self, sketch: &SketchRec, closed: &[&ContourRec]) -> Vec<Option<Contour<Id<EntityRec>>>>;
}

/// The program's door to the curves of sketches: the document's own reader of stored curves, with the curves of the
/// projections that follow their body read as `derived` laid them, so the scene draws the curves and the regions the
/// rebuild builds from.
#[derive(Clone, Copy)]
pub struct DocCurves<'a> {
    derived: &'a Derived,
}

impl<'a> DocCurves<'a> {
    /// The door reading the curves laid in `derived`: the derived data the scene is made from.
    #[must_use]
    pub fn new(derived: &'a Derived) -> DocCurves<'a> {
        DocCurves { derived }
    }

    /// The curves laid over the stored points of `sketch`.
    fn laid(self, sketch: &SketchRec) -> LaidCurves<'a> {
        LaidCurves::from(self.derived.sketch(sketch.id).map(|d| &d.projected))
    }
}

impl SketchCurves for DocCurves<'_> {
    fn curve(&self, sketch: &SketchRec, entity: &EntityRec) -> Option<Curve> {
        sketch.curve_as_laid(entity, self.laid(sketch))
    }

    fn outlines(&self, sketch: &SketchRec, closed: &[&ContourRec]) -> Vec<Option<Contour<Id<EntityRec>>>> {
        if closed.is_empty() {
            return Vec::new();
        }
        let arranged = regions(&sketch.geometry_curves(self.laid(sketch)), tol::SKETCH_WELD);
        // the regions by the curves their outer loop is cut from: a contour is matched among the regions of its own
        // curves (`ContourRec::region_in`), not among all of them, each of which it would gather the curves of
        let mut by_curves: HashMap<BTreeSet<Id<EntityRec>>, Vec<Region<Id<EntityRec>>>> = HashMap::new();
        for region in &arranged.list {
            by_curves.entry(region.outer.edges().iter().map(|e| e.tag).collect()).or_default().push(region.clone());
        }
        closed
            .iter()
            .map(|contour| {
                let wanted: BTreeSet<Id<EntityRec>> = contour.boundary.iter().copied().collect();
                let among = by_curves.get(&wanted).map_or(arranged.list.as_slice(), Vec::as_slice);
                contour.region_in(among).map(|region| region.outer.clone())
            })
            .collect()
    }
}

/// A door that reads no curve: sketches are placed and shown with no curves and no contours. For a scene that never
/// draws sketches (a thumbnail, a picture of bodies alone).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCurves;

impl SketchCurves for NoCurves {
    fn curve(&self, _sketch: &SketchRec, _entity: &EntityRec) -> Option<Curve> {
        None
    }

    fn outlines(&self, _sketch: &SketchRec, closed: &[&ContourRec]) -> Vec<Option<Contour<Id<EntityRec>>>> {
        vec![None; closed.len()]
    }
}
