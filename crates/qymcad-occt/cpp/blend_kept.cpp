// THE CHECK THAT A BLEND STANDS WITHIN THE BODY IT BLENDS: `qym_kept_in`, which every result of a fillet or a chamfer
// (`blend.cpp`) passes before it lands, and the entry `qym_blend_kept_in` that asks it of two held bodies.

#include "build.hpp"

#include <gp_Pnt.hxx>

#include <algorithm>
#include <cmath>
#include <string>

namespace {

/// A box of `shape` by `method` through the question of boxes; false where it holds nothing or was not measured.
bool box_of(const QymContext& cx, const QymShape& shape, QymBoxMethod method, QymBoundsOut& box) {
    const QymBoundsAsk ask{&shape, method};
    return qym_is_ok(qym_ask_bounds(&cx, &ask, &box)) && box.state == QymBoxState::Spanned;
}

/// How far `b` stands past `a` on any side.
double past(const QymBoundsOut& a, const QymBoundsOut& b) {
    return std::max({a.min.x - b.min.x, a.min.y - b.min.y, a.min.z - b.min.z, b.max.x - a.max.x, b.max.y - a.max.y,
                     b.max.z - a.max.z, 0.0});
}

/// The length of the diagonal of `a`.
double diagonal(const QymBoundsOut& a) {
    return gp_Pnt(a.min.x, a.min.y, a.min.z).Distance(gp_Pnt(a.max.x, a.max.y, a.max.z));
}

}  // namespace

/// A BLEND OF EDGES STAYS IN ITS BODY. A fillet or a chamfer takes material off a convex edge and puts it into a
/// concave corner: either way the result stands inside the box of the body it was made from - give or take `reach`,
/// the size of the blend - and its volume stays above zero and within that box. OCCT answers some limiting cases with
/// a body that does neither and that its check calls sound: a rounding of R1.99999996 on the arc of an R10 rounding
/// ending in the corners of two chamfers that ate their faces came back 3.6e6 mm^3, reaching 590 mm out of a block of
/// 48,916 mm^3.
///
/// The two boxes are read off the poles first, which stand round the geometry by millimetres, both the same way: the
/// box of the poles of every sound fillet of a propeller stood past it, so a result whose poles stand within a
/// twentieth of the size of the body past its poles is taken. Past that, the exact box of the source whole and of the
/// faces the blend made or trimmed - the faces it kept stand where they stood. The bodies refused stand hundreds of
/// millimetres past.
QymStatus qym_kept_in(const QymContext& cx, const QymShape& source, const QymShape& made, double reach) {
    QymBoundsOut a{};
    QymBoundsOut b{};
    const auto limit = [&](const QymBoundsOut& box) { return std::abs(reach) + 1e-3 * std::max(diagonal(box), 1.0); };
    const bool within = box_of(cx, source, QymBoxMethod::Poles, a) && box_of(cx, made, QymBoxMethod::Poles, b) &&
                        past(a, b) <= limit(a) + 0.05 * diagonal(a);
    if (!within && box_of(cx, source, QymBoxMethod::Exact, a)) {
        const double beyond = box_of(cx, made, QymBoxMethod::NewFaces, b) ? past(a, b) : 0.0;
        if (beyond > limit(a)) {
            QymReasonFacts facts = qym_facts();
            facts.blend_past_body.beyond = beyond;
            return qym_refuse_with(QymReason::BlendPastBody, facts, "blend/check",
                                   ("the kernel gave a body standing " + std::to_string(beyond) +
                                    " mm past the body it blends")
                                       .c_str());
        }
    }
    // THE BLEND OF A BODY KEEPS A VOLUME: above zero and within the box of the body it was made from
    if (!box_of(cx, source, QymBoxMethod::Loose, a)) return qym_ok();
    const double before = qym_rough_volume(source, cx);
    const double after = qym_rough_volume(made, cx);
    const double room = (a.max.x - a.min.x) * (a.max.y - a.min.y) * (a.max.z - a.min.z);
    if (before > 0.0 && (after <= 0.0 || after > room)) {
        QymReasonFacts facts = qym_facts();
        facts.blend_volume_wrong.before = before;
        facts.blend_volume_wrong.after = after;
        return qym_refuse_with(QymReason::BlendVolumeWrong, facts, "blend/check",
                               "the kernel gave a body of no volume or of more than its box holds");
    }
    return qym_ok();
}

// THE CHECK THAT A BLEND STANDS WITHIN THE BODY IT BLENDS, asked of two held bodies: the check every result of a blend
// passes before it lands (`qym_kept_in`), refused `BlendPastBody` where the result stands further past the body than
// `reach` and the size of the body allow, and `BlendVolumeWrong` where it keeps no volume or more than its box holds.
extern "C" QymStatus qym_blend_kept_in(const QymContext* cx, const QymBlendKeptAsk* ask) noexcept {
    return qym_guarded("blend/check", [&]() -> QymStatus {
        const QymStatus need = qym_need("blend/check", {{"null context", cx}, {"null request", ask}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "blend/check");
        if (!qym_alive(ask->made)) return qym_not_held(QymInput::Asked, "blend/check");
        return qym_kept_in(*cx, *ask->source, *ask->made, ask->reach);
    });
}
