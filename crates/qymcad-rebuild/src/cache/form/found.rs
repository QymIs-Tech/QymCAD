//! How a reference was carried onto another name, as the cache keeps it: the step of resolution that found it and the
//! names before and after. The one job owned here: the steps of the resolver written and read back unchanged.

use qymcad_doc::NameId;
use serde::{Deserialize, Serialize};

use crate::FoundBy;

/// A step of resolution.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum CachedFoundBy {
    Absorbed,
    CanonicalEdge,
    SameRecipe,
    Place,
    OtherPiece,
    OnlyFace,
    Neighbours,
}

/// A reference carried onto another name.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CachedFound {
    pub(super) was: NameId,
    pub(super) now: NameId,
    pub(super) by: CachedFoundBy,
}

pub(super) fn found_by(by: FoundBy) -> CachedFoundBy {
    match by {
        FoundBy::Absorbed => CachedFoundBy::Absorbed,
        FoundBy::CanonicalEdge => CachedFoundBy::CanonicalEdge,
        FoundBy::SameRecipe => CachedFoundBy::SameRecipe,
        FoundBy::Place => CachedFoundBy::Place,
        FoundBy::OtherPiece => CachedFoundBy::OtherPiece,
        FoundBy::OnlyFace => CachedFoundBy::OnlyFace,
        FoundBy::Neighbours => CachedFoundBy::Neighbours,
    }
}

pub(super) fn by_of(by: CachedFoundBy) -> FoundBy {
    match by {
        CachedFoundBy::Absorbed => FoundBy::Absorbed,
        CachedFoundBy::CanonicalEdge => FoundBy::CanonicalEdge,
        CachedFoundBy::SameRecipe => FoundBy::SameRecipe,
        CachedFoundBy::Place => FoundBy::Place,
        CachedFoundBy::OtherPiece => FoundBy::OtherPiece,
        CachedFoundBy::OnlyFace => FoundBy::OnlyFace,
        CachedFoundBy::Neighbours => FoundBy::Neighbours,
    }
}
