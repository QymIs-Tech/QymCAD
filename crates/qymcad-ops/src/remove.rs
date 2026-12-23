//! The one delete policy of every record, and the removal of a set of records from a draft.
//!
//! A delete takes the records asked for and what is part of them: a record that holds a structural reference to a
//! removed record means nothing without it (the nodes of a part, the joints of a connector, the children of an
//! assembly) and goes along; a record that holds a place for another in the order of building (the node of a sketch, a
//! datum, a pattern of components) goes with it, and so does what a record laid (the copies of a pattern, the curves
//! of a projection or an offset, the connectors made for a joint). What only READS a removed record (an input of
//! building: a prism's contours, a fillet's body, a sketch's datum plane) stays, and its rebuild is red with the named
//! cause, unless the cascade is asked for: then it goes too, with everything that depends on it in turn.
//!
//! Every name of a removed value is taken off the names of the document in the same edit, so no name is left naming a
//! value that is gone; a formula reading it turns faulty, visible in the evaluation's faults.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, ComponentRec, ConnectorLife, DependencyIndex, DocView, Edit, Id, NameLinks, RefRole, RefSet, Refusal,
    SketchItem, SketchRec, StoreEdit, ValueKey, held_by,
};

use crate::Cascade;

/// Every record a delete of `roots` takes, by the one policy (see the module documentation). The roots are in it.
///
/// Who refers to whom and which node holds a place for which record are read once for the whole delete ([`Gathered`]),
/// so the cascade walks the document once and then looks each record up, however many records it takes.
pub(crate) fn deletion(view: DocView<'_>, roots: &[AnyId], cascade: Cascade) -> BTreeSet<AnyId> {
    // contours alone take nothing of their sketch with them ([`waits`]): only what reads them from outside is asked
    let contours_alone = cascade == Cascade::Alone && roots.iter().all(|root| matches!(root, AnyId::Contour(_)));
    let gathered = if contours_alone { Gathered::outside_sketches(view) } else { Gathered::of(view) };
    gathered.deletion(roots, cascade)
}

/// WHETHER `user`, REACHED THROUGH THE CURVES IT IS CUT FROM, IS A CONTOUR LEFT TO THE PASS OF ITS SKETCH: while the
/// sketch stays, the pass of the contours that follows every change of its curves decides it - emptied to wait for its
/// region or chain where a node still reads it, so the one drawn again in its place takes its id, else removed.
/// Reported behaviour: the one line a sweep ran along deleted took the contour of the path with it, and the sweep never
/// ran along the line of 50 drawn in its place.
fn waits(view: DocView<'_>, user: AnyId, doomed: &BTreeSet<AnyId>) -> bool {
    matches!(user, AnyId::Contour(_)) && view.sketch_of(user).is_some_and(|s| !doomed.contains(&AnyId::Sketch(s)))
}

/// Removes every record of `doomed` from the draft, and takes the names of their values off.
///
/// # Errors
///
/// The refusal of the component tree when the root is among them.
pub(crate) fn remove_all(edit: &mut Edit<'_>, doomed: &BTreeSet<AnyId>) -> Result<(), Refusal> {
    let names: Vec<_> = edit
        .view()
        .names()
        .all()
        .filter(|named| holders(named.key).iter().any(|h| doomed.contains(h)))
        .map(|named| named.name.clone())
        .collect();
    crate::sketch::rows_let_go(edit, doomed);
    let mut components = remove_records(edit, doomed);
    remove_components(edit, &mut components)?;
    forget_colours(edit, &components);
    forget_body_marks(edit, doomed);
    let held = edit.names();
    for name in &names {
        held.take(name);
    }
    Ok(())
}

/// Every record of `doomed` but the components removed; the components, for the tree to let out.
fn remove_records(edit: &mut Edit<'_>, doomed: &BTreeSet<AnyId>) -> Vec<Id<ComponentRec>> {
    let mut components = Vec::new();
    for id in doomed {
        match *id {
            AnyId::Param(i) => drop(edit.params().remove(i)),
            AnyId::Sketch(i) => drop(edit.sketches().remove(i)),
            AnyId::Node(i) => drop(edit.timeline().remove(i)),
            AnyId::Plane(i) => drop(edit.planes().remove(i)),
            AnyId::Point(i) => drop(edit.points().remove(i)),
            AnyId::Axis(i) => drop(edit.axes().remove(i)),
            AnyId::Component(i) => components.push(i),
            AnyId::Connector(i) => drop(edit.connectors().remove(i)),
            AnyId::Joint(i) => drop(edit.joints().remove(i)),
            AnyId::Mate(i) => drop(edit.mates().remove(i)),
            AnyId::Relation(i) => drop(edit.relations().remove(i)),
            AnyId::CompPattern(i) => drop(edit.comp_patterns().remove(i)),
            AnyId::ExternalRef(i) => drop(edit.external_refs().remove(i)),
            AnyId::Source(i) => drop(edit.sources().remove(i)),
            AnyId::FreeContour(i) => drop(edit.free_contours().remove(i)),
            AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_) => remove_item(edit, *id),
        }
    }
    components
}

/// The components let out of the tree, children before their parents.
fn remove_components(edit: &mut Edit<'_>, components: &mut [Id<ComponentRec>]) -> Result<(), Refusal> {
    // Children before their parents: the tree lets a component out only when nothing stands in it.
    components.sort_by_key(|c| core::cmp::Reverse(edit.view().components().depth(*c)));
    for component in components.iter() {
        edit.components().remove(*component)?;
    }
    Ok(())
}

/// The colours of the components removed taken off.
fn forget_colours(edit: &mut Edit<'_>, components: &[Id<ComponentRec>]) {
    let coloured = {
        let view = edit.view();
        let colours = view.colours();
        components.iter().any(|c| {
            colours.parts.contains_key(c) || colours.faces.contains_key(c) || colours.triangles.contains_key(c)
        })
    };
    if coloured {
        let colours = edit.colours();
        for component in components {
            colours.parts.remove(component);
            colours.faces.remove(component);
            colours.triangles.remove(component);
        }
    }
}

/// The marks of the bodies of the nodes removed taken off.
fn forget_body_marks(edit: &mut Edit<'_>, doomed: &BTreeSet<AnyId>) {
    let named_bodies = {
        let view = edit.view();
        let kept = view.body_marks();
        doomed.iter().any(|id| matches!(id, AnyId::Node(node) if kept.bodies().any(|body| body.node == *node)))
    };
    if named_bodies {
        let kept = edit.body_marks();
        for id in doomed {
            if let AnyId::Node(node) = id {
                kept.forget_node(*node);
            }
        }
    }
}

/// Removes one item from the sketch that holds it. An item of a sketch that is removed itself is gone with it.
fn remove_item(edit: &mut Edit<'_>, id: AnyId) {
    let Some(sketch) = sketch_holding(edit.view().as_view(), id).map(|s| s.id) else {
        return;
    };
    let mut sketches = edit.sketches();
    let Some(record) = sketches.get_mut(sketch) else {
        return;
    };
    match id {
        AnyId::SketchPoint(i) => drop(StoreEdit::over(&mut record.points).remove(i)),
        AnyId::Entity(i) => {
            drop(StoreEdit::over(&mut record.entities).remove(i));
            // a contour left to the pass of its sketch ([`waits`]) names the curve no more: it holds no reference to
            // a record gone in any step, a check on a scratch copy that is not settled included; cut from no curve
            // any more, it waits
            let naming: Vec<_> = record.contours.iter().filter(|c| c.boundary.contains(&i)).map(|c| c.id).collect();
            let mut contours = StoreEdit::over(&mut record.contours);
            for c in &naming {
                if let Some(contour) = contours.get_mut(*c) {
                    contour.boundary.retain(|e| *e != i);
                }
            }
            let emptied: Vec<_> =
                naming.into_iter().filter(|c| record.contours.get(*c).is_some_and(|c| c.boundary.is_empty())).collect();
            crate::sketch::empty_waiting(record, &emptied);
        }
        AnyId::Text(i) => {
            drop(StoreEdit::over(&mut record.texts).remove(i));
            // a contour of a letter of the text gone names the text no more: it waits
            let letters: Vec<_> =
                record.contours.iter().filter(|c| c.glyph.is_some_and(|g| g.text == i)).map(|c| c.id).collect();
            crate::sketch::empty_waiting(record, &letters);
        }
        AnyId::Constraint(i) => drop(StoreEdit::over(&mut record.constraints).remove(i)),
        AnyId::Figure(i) => drop(StoreEdit::over(&mut record.figures).remove(i)),
        AnyId::Pattern(i) => drop(StoreEdit::over(&mut record.patterns).remove(i)),
        AnyId::Note(i) => drop(StoreEdit::over(&mut record.notes).remove(i)),
        AnyId::Projection(i) => drop(StoreEdit::over(&mut record.projections).remove(i)),
        AnyId::Offset(i) => drop(StoreEdit::over(&mut record.offsets).remove(i)),
        AnyId::Contour(i) => drop(StoreEdit::over(&mut record.contours).remove(i)),
        AnyId::Param(_)
        | AnyId::Sketch(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => {}
    }
}

/// Whether `refs` holds a structural reference to a record of `doomed`.
fn structure_in(refs: &RefSet, doomed: &BTreeSet<AnyId>) -> bool {
    refs.refs().iter().any(|r| r.role == RefRole::Structure && doomed.contains(&r.id))
}

/// What the delete policy reads of a document, gathered once per delete.
pub(crate) struct Gathered<'v> {
    /// The document.
    view: DocView<'v>,
    /// Who refers to whom.
    index: DependencyIndex,
    /// The node every record stands for ([`qymcad_doc::RecordNodes`]).
    placer: qymcad_doc::RecordNodes<'v>,
}

impl<'v> Gathered<'v> {
    /// What a delete in the document `view` shows reads.
    pub(crate) fn of(view: DocView<'v>) -> Gathered<'v> {
        let placer = qymcad_doc::RecordNodes::of(view);
        Gathered { view, index: DependencyIndex::of(view, NameLinks::IdsOnly), placer }
    }

    /// What a delete of contours alone reads: no item of a sketch reads a contour but one nested in it.
    fn outside_sketches(view: DocView<'v>) -> Gathered<'v> {
        let placer = qymcad_doc::RecordNodes::of(view);
        Gathered { view, index: DependencyIndex::outside_sketches(view), placer }
    }

    /// Every record a delete of `roots` takes ([`deletion`]), for several deletes asked of one document.
    pub(crate) fn deletion(&self, roots: &[AnyId], cascade: Cascade) -> BTreeSet<AnyId> {
        let index = &self.index;
        let mut doomed: BTreeSet<AnyId> = roots.iter().copied().collect();
        let mut wave: Vec<AnyId> = roots.to_vec();
        while let Some(id) = wave.pop() {
            let mut found = Vec::new();
            self.laid_by(id, &mut found);
            for user in index.dependents_of(id) {
                let goes = match cascade {
                    Cascade::WithDependents => true,
                    Cascade::Alone => {
                        index.refs_of(user).is_some_and(|refs| structure_in(refs, &doomed))
                            && !waits(self.view, user, &doomed)
                    }
                };
                if goes {
                    found.push(user);
                }
            }
            for record in found {
                if doomed.insert(record) {
                    wave.push(record);
                }
            }
            if wave.is_empty() {
                wave.extend(self.orphaned_connectors(&doomed).into_iter().filter(|c| doomed.insert(*c)));
                wave.extend(self.orphaned_sources(&doomed).into_iter().filter(|s| doomed.insert(*s)));
                wave.extend(self.orphaned_mirrors(&doomed).into_iter().filter(|m| doomed.insert(*m)));
            }
        }
        doomed
    }

    /// What goes with a record because it holds a place for it or was laid by it: the record a node holds and the
    /// node that holds a record, the copies of a pattern, the curves of a projection and of an offset.
    fn laid_by(&self, id: AnyId, out: &mut Vec<AnyId>) {
        let view = self.view;
        match id {
            AnyId::Node(node) => out.extend(view.node(node).and_then(|n| held_by(&n.kind))),
            AnyId::Sketch(_) | AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_) => {
                out.extend(self.placer.node_of(id).map(AnyId::Node));
            }
            AnyId::CompPattern(pattern) => {
                out.extend(self.placer.node_of(id).map(AnyId::Node));
                if let Some(record) = view.comp_pattern(pattern) {
                    out.extend(record.copies.iter().map(|c| AnyId::Component(*c)));
                }
            }
            AnyId::Pattern(pattern) => {
                let record = sketch_holding(view, id).and_then(|s| s.patterns.get(pattern));
                out.extend(record.into_iter().flat_map(|p| p.copies.iter().map(|e| AnyId::Entity(*e))));
                out.extend(record.into_iter().flat_map(|p| p.point_copies.iter().map(|q| AnyId::SketchPoint(*q))));
                out.extend(record.into_iter().flat_map(|p| p.ties.iter().map(|t| AnyId::Constraint(*t))));
            }
            AnyId::Projection(projection) => {
                if let Some(record) = sketch_holding(view, id).and_then(|s| s.projections.get(projection)) {
                    out.extend(record.points.iter().map(|p| AnyId::SketchPoint(*p)));
                    out.extend(record.curves.iter().map(|c| AnyId::Entity(c.entity)));
                }
            }
            AnyId::Offset(offset) => {
                let record = sketch_holding(view, id).and_then(|s| s.offsets.get(offset));
                out.extend(record.into_iter().flat_map(|o| o.copies.iter().map(|e| AnyId::Entity(*e))));
            }
            AnyId::Param(_)
            | AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Contour(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => {}
        }
    }

    /// The connectors made for one joint or mate whose every joint and mate is going: made for them, they go with them.
    /// The joints and mates of a connector are among its dependents: a joint holds its two connectors, a width mate its
    /// three, as their structure.
    fn orphaned_connectors(&self, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
        self.view
            .connectors()
            .iter()
            .filter(|c| c.life == ConnectorLife::OfJoint && !doomed.contains(&AnyId::Connector(c.id)))
            .filter(|c| {
                let users = self.index.dependents_of(AnyId::Connector(c.id));
                let mut holding =
                    users.iter().filter(|user| matches!(user, AnyId::Joint(_) | AnyId::Mate(_))).peekable();
                holding.peek().is_some() && holding.all(|holder| doomed.contains(holder))
            })
            .map(|c| AnyId::Connector(c.id))
            .collect()
    }

    /// The embedded originals every reader of which is doomed: a file brought in goes with the part it came in as,
    /// as the released program took it (reported behaviour: the part deleted, its source stayed in the tree). One read
    /// by nothing at all (a drawing kept to be brought in again) is not swept.
    fn orphaned_sources(&self, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
        self.view
            .sources()
            .ids()
            .map(AnyId::Source)
            .filter(|source| !doomed.contains(source))
            .filter(|source| {
                let users = self.index.dependents_of(*source);
                !users.is_empty() && users.iter().all(|user| doomed.contains(user))
            })
            .collect()
    }

    /// The mirrors every copy of which is doomed or gone: a mirror reads its copies, so deleting them does not take
    /// it by structure, and a record left with no copy could be neither reopened nor deleted. A mirror whose copies
    /// are being laid again holds none while that runs, and is not swept.
    fn orphaned_mirrors(&self, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
        let mut orphaned = Vec::new();
        // only the sketches this deletion takes something from: a mirror elsewhere is not swept at a distance
        let touched: BTreeSet<Id<SketchRec>> = doomed.iter().filter_map(|id| self.view.sketch_of(*id)).collect();
        for sketch in self.view.sketches().iter().filter(|s| touched.contains(&s.id)) {
            for mirror in sketch.patterns.iter().filter(|p| matches!(p.kind, qymcad_doc::PatternKind::Mirror(_))) {
                let id = AnyId::Pattern(mirror.id);
                let curves_gone =
                    mirror.copies.iter().all(|c| doomed.contains(&AnyId::Entity(*c)) || !sketch.entities.contains(*c));
                let points_gone = mirror
                    .point_copies
                    .iter()
                    .all(|p| doomed.contains(&AnyId::SketchPoint(*p)) || !sketch.points.contains(*p));
                let laid = !(mirror.copies.is_empty() && mirror.point_copies.is_empty());
                if !doomed.contains(&id) && laid && curves_gone && points_gone {
                    orphaned.push(id);
                }
            }
        }
        orphaned
    }
}

/// The sketch that holds an item of a sketch, through the document's one door for it.
fn sketch_holding(view: DocView<'_>, id: AnyId) -> Option<&SketchRec> {
    view.sketch_of(id).and_then(|s| view.sketch(s))
}

/// The records a value lives in: when any of them goes, the value goes and its name is taken off.
fn holders(key: &ValueKey) -> Vec<AnyId> {
    match key {
        ValueKey::Param(id) => vec![AnyId::Param(*id)],
        ValueKey::Dimension(value) => vec![AnyId::Sketch(value.sketch), AnyId::Constraint(value.constraint)],
        ValueKey::Feature(value) => vec![AnyId::Node(value.node)],
        ValueKey::Datum(value) => vec![value.record().id()],
        ValueKey::Joint(value) => vec![AnyId::Joint(value.joint)],
        ValueKey::Connector(value) => vec![AnyId::Connector(value.connector)],
        ValueKey::Relation(id) => vec![AnyId::Relation(*id)],
        ValueKey::SketchItem(value) => {
            let item = match value.item {
                SketchItem::Pattern(number) => AnyId::Pattern(number.pattern),
                SketchItem::TextHeight(id) => AnyId::Text(id),
                SketchItem::PolygonSides(id) | SketchItem::PolygonTurn(id) => AnyId::Figure(id),
                SketchItem::EllipseWidth(id) | SketchItem::EllipseHeight(id) | SketchItem::EllipseTurn(id) => {
                    AnyId::Entity(id)
                }
            };
            vec![AnyId::Sketch(value.sketch), item]
        }
        ValueKey::CompPattern(value) => vec![AnyId::CompPattern(value.pattern)],
    }
}
