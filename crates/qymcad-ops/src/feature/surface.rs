//! The behaviour of the kinds that work on surfaces and on the faces of a body as a surface: copy, offset, replace,
//! patch, stitch, trim, and the splits of faces and bodies by a plane.
//!
//! Spans kept from the tool rows: an offset of a surface up to [`LONGEST`] either way (zero copies in place); a split
//! plane shifted up to [`LONGEST`] either way; a stitch gap from 1e-6 to 10 mm.

use std::collections::BTreeSet;

use qymcad_doc::{
    BodyRef, FaceCopyFeature, FeatureField, OffsetSurfaceFeature, PatchFeature, Refusal, SplitBodyFeature,
    SplitFaceFeature, StitchFeature, SurfaceReplaceFeature, TrimFeature,
};
use qymcad_kernel_port::{Intent, PieceCount};
use qymcad_phrase::{Phrase, key};

use super::table::{LONGEST, Number, Read, Span, Takes, listed, offset, size};
use super::{FeatureBehaviour, Trial};

/// The widest gap a stitch sews shut.
const GAP: Span = Span { min: 1e-6, max: 10.0 };

/// What a field of an offset surface takes: an offset either way, zero a copy in place.
pub(super) fn offset_surface_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::OffsetDistance).then_some(offset(Span::both_ways(LONGEST)))
}

/// What a field of a stitch takes.
pub(super) fn stitch_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::StitchTolerance).then_some(size(GAP))
}

/// What a field of a split of faces or of a body takes: the shift of the plane either way.
pub(super) fn split_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::SplitOffset).then_some(offset(Span::both_ways(LONGEST)))
}

impl FeatureBehaviour for FaceCopyFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for OffsetSurfaceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(offset_surface_takes, FeatureField::OffsetDistance, key!("f-distance"), &self.offset)]
    }

    /// A curved face moved in past its radius turns inside out: the body's to say.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for SurfaceReplaceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    /// The sheet put in place of the faces is another body than the one whose faces it replaces.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        (self.surface == self.source).then(|| read.refuse(Phrase::new(key!("feature-same-body-twice"))))
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for PatchFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for StitchFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(stitch_takes, FeatureField::StitchTolerance, key!("f-stitch-tol"), &self.tolerance)]
    }

    /// A stitch sews two sheets at least, each once.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        let distinct: BTreeSet<BodyRef> = self.sheets.iter().copied().collect();
        if distinct.len() < self.sheets.len() {
            return Some(read.refuse(Phrase::new(key!("feature-same-body-twice"))));
        }
        (self.sheets.len() < 2).then(|| read.refuse(Phrase::new(key!("stitch-needs-two-sheets"))))
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for TrimFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    /// A sheet is cut by another body.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        (self.tool == self.sheet).then(|| read.refuse(Phrase::new(key!("feature-same-body-twice"))))
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for SplitFaceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(split_takes, FeatureField::SplitOffset, key!("f-offset"), &self.offset)]
    }

    /// A plane that crosses no face is the body's to say.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for SplitBodyFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(split_takes, FeatureField::SplitOffset, key!("f-offset"), &self.offset)]
    }

    /// A split leaves at least two pieces: a plane that leaves one has split nothing.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        (self.pieces < PieceCount::of(2)).then(|| read.refuse(Phrase::new(key!("split-body-needs-two-pieces"))))
    }

    /// A plane that misses the body, and how many pieces it leaves, is the body's to say.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    /// How many pieces a plane leaves depends on the shape of the body (two of a block, three of a U across its
    /// arms), so the node declares the count the person saw when it was applied, and the kernel door refuses a result
    /// of another count: a plane that misses the body, or misses an arm after an edit above it.
    fn intent(&self) -> Option<Intent> {
        Some(Intent::SplitsInto { pieces: self.pieces })
    }
}
