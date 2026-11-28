// THE WAY A BLEND RUNS OFF A FACE, LEFT TO ITSELF: rolled along its edges where that builds, else the contours the
// roll named kept to their surface and the rest rolled, else the whole blend kept to its surface. The one job owned
// here: that choice (`blend`), and the count of the contours a shape holds laid on their surface; each try is
// `blend_once`'s, in `blend.cpp`.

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
    // surface, the other is rolled along its edge (a plate with two bitten lips: 71.227654 mm^3 taken, between 70.183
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
    if (qym_is_ok(kept)) return kept;
    std::copy(said.begin(), said.end(), faults);
    job.overflow = QymOverflow::Auto;
    return rolled;
}

}  // namespace qym_blend

// HOW MANY CONTOURS OF A BLEND WERE LAID ON THEIR SURFACE past an edge, kept with the shape: read by the product to say
// the rounding kept its surface, and added to when a body is made of another that held some.
extern "C" QymStatus qym_contours_laid_on_surface(const QymShape* shape, uint32_t* out) noexcept {
    return qym_guarded("blend/laid-on-surface", [&]() -> QymStatus {
        const QymStatus need = qym_need("blend/laid-on-surface", {{"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "blend/laid-on-surface");
        *out = shape->contours_laid_on_surface;
        return qym_ok();
    });
}

extern "C" QymStatus qym_add_contours_laid_on_surface(QymShape* shape, uint32_t more) noexcept {
    return qym_guarded("blend/laid-on-surface", [&]() -> QymStatus {
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "blend/laid-on-surface");
        shape->contours_laid_on_surface += more;
        return qym_ok();
    });
}
