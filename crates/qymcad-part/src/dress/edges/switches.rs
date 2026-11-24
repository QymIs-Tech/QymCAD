//! THE SWITCHES A ROUNDING AND A BEVEL SHARE: "Along tangent edges" and "Keep surface", their specs and how each reads
//! to and from the record. The one job owned here: these two switches of a blend.

use qymcad_doc::{BlendOverflow, EdgeReach};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{Lit, SwitchKey};

use super::super::kit;

/// The switch of a rounding and a bevel that takes the edges tangent to an edge picked along with it.
pub(in crate::dress) const TANGENT: &str = "tangent";

/// THE SWITCH "ALONG TANGENT EDGES", ticked as a fresh take opens: ticked, the chain of edges tangent to an edge
/// picked is blended; unticked, the edges picked only, the blend stopping where its neighbour is tangent and not
/// picked.
pub(in crate::dress) fn along_tangent(key: &SwitchKey) -> qymcad_tool::SwitchSpec {
    let mut spec = kit::switch(key, key!("cmd-along-tangent"));
    spec.hint = Some(builtin(key!("cmd-along-tangent-hint")));
    spec.default = Lit::On;
    spec
}

/// The switch "Keep surface" of a blend.
pub(in crate::dress) const KEEP_SURFACE: &str = "keep-surface";

/// THE SWITCH "KEEP SURFACE", unticked as a fresh take opens: unticked, a blend whose contact runs off its face past an
/// edge rolls along its edges if the whole blend builds so, else keeps to the surface; ticked, it keeps to
/// the surface of its face past the edge and is cut by the face it runs into - a lip narrower than the blend, a step it
/// runs over.
pub(in crate::dress) fn keep_surface(key: &SwitchKey) -> qymcad_tool::SwitchSpec {
    let mut spec = kit::switch(key, key!("cmd-keep-surface"));
    spec.hint = Some(builtin(key!("cmd-keep-surface-hint")));
    spec.default = Lit::Off;
    spec
}

/// What a blend does where its contact runs off its face, by the switch "Keep surface".
pub(in crate::dress) fn overflow_of(lit: Lit) -> BlendOverflow {
    match lit {
        Lit::On => BlendOverflow::KeepSurface,
        Lit::Off => BlendOverflow::Auto,
    }
}

/// The switch "Keep surface" of a blend reopened.
pub(in crate::dress) fn surface_kept(overflow: BlendOverflow) -> Lit {
    match overflow {
        BlendOverflow::KeepSurface => Lit::On,
        BlendOverflow::KeepEdge | BlendOverflow::Auto => Lit::Off,
    }
}

/// How far a blend reaches, by the switch "Along tangent edges".
pub(in crate::dress) fn reach_of(lit: Lit) -> EdgeReach {
    match lit {
        Lit::On => EdgeReach::TangentChain,
        Lit::Off => EdgeReach::PickedOnly,
    }
}

/// The switch "Along tangent edges" of a blend reopened.
pub(in crate::dress) fn lit_of(reach: EdgeReach) -> Lit {
    match reach {
        EdgeReach::TangentChain => Lit::On,
        EdgeReach::PickedOnly => Lit::Off,
    }
}
