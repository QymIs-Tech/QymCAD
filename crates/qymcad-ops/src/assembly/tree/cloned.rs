//! THE PATTERNS OF COMPONENTS INSIDE A SUB-ASSEMBLY MATCHED IN ITS COPY: each pattern of the source, at every depth,
//! held again over the clone of its source in the copy of its assembly, its copies laid by it, and none more. The one
//! job owned here: the patterns a copy of a sub-assembly holds.

use qymcad_doc::{
    AnyId, AxisOnBody, BodyRef, BodySlot, CompPatternAxis, CompPatternLayout, CompPatternRec, CompRow, ComponentRec,
    DocView, Edit, Id, Refusal,
};
use qymcad_phrase::{Phrase, key};

use super::super::at_record;
use super::mirror::{Image, image_of};
use crate::{CompPatternSpec, DerivedFacts};

/// An assembly of a sub-assembly cloned, and its clone.
#[derive(Clone, Copy)]
pub(super) struct AssemblyImage {
    /// The assembly of the source.
    pub(super) source: Id<ComponentRec>,
    /// Its clone.
    pub(super) copy: Id<ComponentRec>,
}

/// What a clone of a sub-assembly made: the clone of every part with a body and of every assembly, at every depth.
#[derive(Default)]
pub(super) struct Cloning {
    /// The parts cloned.
    pub(super) parts: Vec<Image>,
    /// The assemblies cloned, the source itself first.
    pub(super) assemblies: Vec<AssemblyImage>,
}

impl Cloning {
    /// The clone of the assembly `source`.
    fn assembly(&self, source: Id<ComponentRec>) -> Option<Id<ComponentRec>> {
        self.assemblies.iter().find(|one| one.source == source).map(|one| one.copy)
    }

    /// The clone of the component `source`: a part's or an assembly's.
    fn component(&self, source: Id<ComponentRec>) -> Option<Id<ComponentRec>> {
        image_of(&self.parts, source).map(|image| image.part).or_else(|| self.assembly(source))
    }
}

/// What the patterns of the source are read again by: the clones made and the derived geometry their lines are read on.
struct Again<'c> {
    cloning: &'c Cloning,
    facts: &'c dyn DerivedFacts,
}

/// THE PATTERNS INSIDE THE COPY MATCHED TO THE SOURCE'S: every pattern whose assembly is paired has its copy over the
/// clone of its source in the copy of its assembly, as many copies of the same kind ([`crate::assembly::patterns`] lays
/// them), its rows and its axis as they read in the copy: a fixed line as it is, a line on a body of a part paired on
/// the clone's body, any other line (a datum axis, a line of a sketch, an edge of a part not paired) fixed where it
/// stands now in the world, as the rebuild reads a fixed line. A pattern of the copy whose layout differs is written
/// in its place, its copies kept; one the source no longer holds goes. A line that cannot be read now (no derived data
/// yet) leaves the pattern as it is. What was made is answered.
///
/// # Errors
///
/// `clone-pattern-not-laid` at the line of a new pattern that stands nowhere; a refusal of making or taking away a
/// pattern.
pub(super) fn match_patterns(
    edit: &mut Edit<'_>,
    cloning: &Cloning,
    facts: &dyn DerivedFacts,
) -> Result<Vec<AnyId>, Refusal> {
    let mut made = Vec::new();
    let view = edit.view().as_view();
    let sources: Vec<CompPatternRec> =
        view.comp_patterns().iter().filter(|p| cloning.assembly(p.parent).is_some()).cloned().collect();
    let copies_of: Vec<Id<ComponentRec>> = cloning.assemblies.iter().map(|a| a.copy).collect();
    let mut copies: Vec<CompPatternRec> =
        view.comp_patterns().iter().filter(|p| copies_of.contains(&p.parent)).cloned().collect();
    for pattern in sources {
        // a source with no clone (a part with no body of its own) makes no pattern in the copy
        let Some(source) = cloning.component(pattern.source) else { continue };
        let parent = cloning.assembly(pattern.parent);
        let partner = copies
            .iter()
            .position(|c| Some(c.parent) == parent && c.source == source && c.made == pattern.made)
            .map(|at| copies.remove(at));
        let view = edit.view().as_view();
        let again = Again { cloning, facts };
        let layout = layout_again(view, &again, &pattern.layout);
        if let Some(partner) = partner {
            // a line not read now leaves the pattern as it is
            let Ok(layout) = layout else { continue };
            if layout != partner.layout {
                let spec = CompPatternSpec { pattern: Some(partner.id), source, layout, made: pattern.made };
                let _written = super::super::patterns::apply(edit, &spec)?;
            }
        } else {
            let spec = CompPatternSpec { pattern: None, source, layout: layout?, made: pattern.made };
            made.extend(super::super::patterns::apply(edit, &spec)?.made);
        }
    }
    for extra in copies {
        let _gone = super::super::remove_records(edit, AnyId::CompPattern(extra.id), crate::Cascade::Alone)?;
    }
    Ok(made)
}

/// The layout of a pattern as it reads in the clone ([`match_patterns`]).
fn layout_again(
    view: DocView<'_>,
    again: &Again<'_>,
    layout: &CompPatternLayout,
) -> Result<CompPatternLayout, Refusal> {
    Ok(match layout {
        CompPatternLayout::Linear(rows) => {
            let row = |row: &CompRow| -> Result<CompRow, Refusal> {
                let along = match &row.along {
                    Some(line) => Some(line_again(view, again, line)?),
                    None => None,
                };
                Ok(CompRow { along, ..row.clone() })
            };
            CompPatternLayout::Linear(Box::new(rows.try_map(row)?))
        }
        CompPatternLayout::Circular { axis, angle, count } => CompPatternLayout::Circular {
            axis: line_again(view, again, axis)?,
            angle: angle.clone(),
            count: count.clone(),
        },
    })
}

/// A line of a pattern as it reads in the clone ([`match_patterns`]).
fn line_again(view: DocView<'_>, again: &Again<'_>, line: &CompPatternAxis) -> Result<CompPatternAxis, Refusal> {
    if let CompPatternAxis::Fixed { .. } = line {
        return Ok(line.clone());
    }
    if let CompPatternAxis::Body(on) = line
        && let Some(image) =
            qymcad_doc::part_of_body(view, on.body).and_then(|part| image_of(&again.cloning.parts, part))
    {
        let body = BodyRef { node: image.node, slot: BodySlot::OWN };
        return Ok(CompPatternAxis::Body(Box::new(AxisOnBody { body, axis: on.axis.clone() })));
    }
    let nowhere = |at: AnyId| at_record(Phrase::new(key!("clone-pattern-not-laid")), at);
    let seen = crate::seen_pattern_line(view, again.facts, line).map_err(nowhere)?;
    Ok(CompPatternAxis::Fixed { origin: seen.origin, direction: seen.direction })
}
