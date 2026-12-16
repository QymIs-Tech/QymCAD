//! THE PLATE A SKETCH BOUNDS: which of its closed contours are the outlines of the material and which are openings in
//! it. The one job owned here: that reading of the nesting of contours, for the build of the plate, its print and its
//! size alike.

use qymcad_doc::{ContourAsked, ContourRec, Id, SketchRec};

/// The contours of a plate, each in the order the sketch holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlateContours {
    /// The outlines of the material: the outermost contours, and one standing in an opening.
    pub outlines: Vec<Id<ContourRec>>,
    /// The openings: the contours directly inside an outline.
    pub openings: Vec<Id<ContourRec>>,
}

impl PlateContours {
    /// Every contour of the plate, the outlines first.
    pub fn all(&self) -> impl Iterator<Item = Id<ContourRec>> + '_ {
        self.outlines.iter().chain(&self.openings).copied()
    }
}

/// THE CONTOURS OF THE PLATE `sketch` BOUNDS: of its contours of curves still usable as regions, one in none or in an
/// even count of the others is an outline, one in an odd count an opening. The letters of a text are no contour of it:
/// a text is cut into a plate, not out of it.
#[must_use]
pub fn plate_contours(sketch: &SketchRec) -> PlateContours {
    let mut plate = PlateContours::default();
    for contour in sketch.usable_contours(ContourAsked::Region).filter(|contour| contour.glyph.is_none()) {
        if depth(sketch, contour).is_multiple_of(2) {
            plate.outlines.push(contour.id);
        } else {
            plate.openings.push(contour.id);
        }
    }
    plate
}

/// How many contours `contour` stands in; counted no farther than the contours the sketch holds.
fn depth(sketch: &SketchRec, contour: &ContourRec) -> usize {
    let over = |one: &&ContourRec| one.parent.and_then(|parent| sketch.contours.get(parent));
    std::iter::successors(Some(contour), over).skip(1).take(sketch.contours.len()).count()
}
