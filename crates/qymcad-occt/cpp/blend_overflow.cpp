// THE WAY A BLEND RUNS OFF A FACE, LEFT TO ITSELF: rolled along its edges where that builds, else the contours the
// roll named kept to their surface and the rest rolled, else the whole blend kept to its surface. The one job owned
// here: that choice (`blend`); each try is `blend_once`'s, in `blend.cpp`.

#include "blend_job.hpp"

#include <algorithm>
#include <vector>

namespace qym_blend {

/// Whether keeping a blend to its surface may build a blend the kernel did not build rolled, by how it came: not
/// what was asked handed (a run-out with no end) nor a tolerance past its ceiling - those are the same kept.
bool came_may_mend(QymBlendCame came) {
    switch (came) {
        case QymBlendCame::NotBuilt:
        case QymBlendCame::NotSound:
        case QymBlendCame::NoStart:
        case QymBlendCame::WalkStopped:
        case QymBlendCame::Twisted:
        case QymBlendCame::Corner:
        case QymBlendCame::Crossing:
        case QymBlendCame::FaceEaten: return true;
        case QymBlendCame::Unasked:
        case QymBlendCame::OverCeiling: return false;
    }
    return false;
}

/// Whether keeping a blend to its surface may build what rolling it along the edge was refused: a size past what the
/// faces hold, a blend not begun, stopped, crossing, eating a face or not sound, a blend past the body. A refusal of
/// what was asked (names lost, a reference or an angle, a seam stuck) or a tolerance past its ceiling is the same kept,
/// and trying it again would only double the work of the refusal.
bool surface_may_mend(const QymStatus& rolled) {
    switch (rolled.reason) {
        case QymReason::FilletRadiusTooBig:
        case QymReason::ChamferTooBig:
        case QymReason::BlendPastBody: return true;
        case QymReason::BlendNotBuilt: return came_may_mend(rolled.facts.blend_not_built.came);
        default: return false;
    }
}

/// THE BLEND OF `job` ON `handed`: as its way of running off a face asks; left to itself (Auto) the whole blend is
/// rolled along its edges if that builds; else the contours of the edges the roll named kept to their surface, the
/// rest rolled; else the whole blend kept to its surface - where a refusal of the roll is one keeping to it may mend.
/// The refusal of the roll is said where none builds.
QymStatus blend(const QymContext& cx, const QymShape& handed, BlendJob& job, QymShape** out, QymEdgeFault* faults) {
    if (job.overflow != QymOverflow::Auto) return blend_once(cx, handed, job, out, faults);
    job.overflow = QymOverflow::KeepEdge;
    const QymStatus rolled = blend_once(cx, handed, job, out, faults);
    if (qym_is_ok(rolled) || !surface_may_mend(rolled)) {
        job.overflow = QymOverflow::Auto;
        return rolled;
    }
    const std::vector<QymEdgeFault> said(faults, faults + job.names.size());
    // the contours the roll named kept to their surface, the others still rolled: one lip of two run off keeps to its
    // surface, the other is rolled along its edge (a plate with two bitten lips: 71.011525 mm^3 taken, between 69.943
    // both rolled and 75.247 both kept)
    for (size_t k = 0; k < said.size(); ++k)
        if (said[k] != QymEdgeFault::Clear) job.kept_on_surface.insert(job.names[k].bits);
    if (!job.kept_on_surface.empty() && job.kept_on_surface.size() < job.names.size()) {
        const QymStatus partly = blend_once(cx, handed, job, out, faults);
        if (qym_is_ok(partly)) {
            job.kept_on_surface.clear();
            job.overflow = QymOverflow::Auto;
            return partly;
        }
    }
    job.kept_on_surface.clear();
    job.overflow = QymOverflow::KeepSurface;
    const QymStatus kept = blend_once(cx, handed, job, out, faults);
    // built kept to the surface and refused for its stop: the stop is what the person mends, not the roll
    if (qym_is_ok(kept) || kept.reason == QymReason::BlendStopAngleVaries) return kept;
    std::copy(said.begin(), said.end(), faults);
    job.overflow = QymOverflow::Auto;
    return rolled;
}

}  // namespace qym_blend
