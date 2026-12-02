// EDGES ROUNDED ALONE, EACH ON ITS OWN: `qym_fillet_alone`, and the glance at one edge's rounding it starts with
// (`takes_alone`). Built with the job and the door of `blend_job.hpp`, as `qym_build_fillet` builds a blend.

#include "blend_job.hpp"

#include <OSD_Parallel.hxx>

namespace qym_blend {

/// Whether the faces `made` lists are each sound.
bool sound(const QymShapeList& made) {
    for (QymShapeList::Iterator it(made); it.More(); it.Next())
        // each piece of a blend tried alone, small: one thread
        if (!qym_sound(it.Value(), QymParallel::OneThread)) return false;
    return true;
}

/// WHETHER THE ONE EDGE OF `job` TAKES ITS ROUNDING ALONE on `body` at a glance: built by the kernel, and every face
/// the rounding made or changed sound. A glance that takes is left to the checks of the body that lands, which round
/// the edges again whole; one that refuses is tried again as `qym_build_fillet` tries it, with the seam at an end of
/// the edge moved and a broken face healed. The check of the whole body, the names and the box of the result were 70 ms
/// of the 90 ms a try took on a plate of 45 holes, where a face is checked in well under one. A job left to choose is
/// looked at rolled, the half of Auto `blend` tries first.
bool takes_alone(const QymShape& body, const BlendJob& job) {
    const BlendEdges found = edges_named(body, job.names);
    if (found.edges.empty()) return false;
    BRepFilletAPI_MakeFillet mk(body.shape);
    propagate(mk, job, found);
    if (add_fillet_edges(mk, body, job, found, faces_of_edges(body.shape)) == 0) return false;
    qym_lay_section(mk, job.section, job.rho);
    occ::handle<QymProgress> progress = new QymProgress(job.cx->stop);
    mk.Build(progress->Start());
    qym_count_blend(*job.cx, mk);
    if (mk.IsStopped()) throw QymStopped();
    if (!mk.IsDone() || !made_a_face(mk, found)) return false;
    for (const AskedEdge& one : found.edges)
        if (!sound(mk.Generated(one.edge))) return false;
    for (TopExp_Explorer ex(body.shape, TopAbs_FACE); ex.More(); ex.Next())
        if (!sound(mk.Modified(ex.Current()))) return false;
    return true;
}

}  // namespace qym_blend

using namespace qym_blend;

// EDGES ROUNDED ALONE, EACH ON ITS OWN: `qym_fillet_alone`. A fillet whose edges do not take together is told edge by
// edge - which edge takes the radius alone and which refuses it - and each try is the fillet of that one edge built
// by the kernel with the faces it made or changed checked (`takes_alone`); only whether it took comes back (1 took, 0
// refused). On the pool the tries run side by side, the builds of the kernel too: blends built at once on bodies of
// their own come out as built one after another, 0 apart in 1680 runs of seven jobs (2.1 to 2.8 times faster). Every
// try works on its own copy of the body, made here before the tries start: two threads reading one shape's caches
// would race. An edge along a seam is blended on
// the body as handed with its seam moved (`blend`), which no copy carries, so a list holding one is tried one after
// another on the body as handed, built, checked and judged as `qym_build_fillet` builds it.
extern "C" QymStatus qym_fillet_alone(const QymContext* cx, const QymAloneAsk* ask, uint32_t* took) noexcept {
    return qym_guarded("fillet/alone", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("fillet/alone", {{"null context", cx}, {"null request", ask}, {"null output", took}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "fillet/alone");
        if (!qym_slice_ok(ask->tries))
            return qym_fault("fillet/alone", "a list of tries with items behind a null pointer");
        if (!chain_known(ask->chain)) return qym_fault("fillet/alone", "a reach along tangent edges of no known form");
        if (!overflow_known(ask->overflow))
            return qym_fault("fillet/alone", "a way of running off a face of no known form");
        if (!qym_section_known(ask->section, ask->rho))
            return qym_fault("fillet/alone",
                             "a curve across a rounding of no known form, or a conic's shoulder past (0, 1)");
        std::vector<QymAloneTry> tries;
        for (const QymAloneTry& one : qym_items(ask->tries)) tries.push_back(one);
        std::vector<QymName> names;
        for (const QymAloneTry& one : tries) names.push_back(one.edge);
        const QymShape& handed = *ask->source;
        const bool seam = qym_along_a_seam(handed, edges_of(edges_named(handed, names))) != QymOnSeam::None;
        const bool side_by_side = cx->parallel == QymParallel::Pool && !seam && tries.size() > 1;
        // a try on a thread of the pool runs on that thread alone: the pool is shared out over the tries
        QymContext lane = *cx;
        if (side_by_side) lane.parallel = QymParallel::OneThread;
        std::vector<QymShape> copies;
        if (side_by_side) copies.reserve(tries.size());
        // the glances one after another read one copy, as the tries side by side read a copy each
        const QymShape glance = !side_by_side && !seam ? qym_own_copy(*cx, handed) : QymShape{};
        if (side_by_side)
            for (size_t i = 0; i < tries.size(); ++i) copies.push_back(qym_own_copy(*cx, handed));
        const auto try_one = [&](int i) {
            const size_t at = static_cast<size_t>(i);
            QymFilletRadius radius{};
            radius.tag = QymFilletRadiusTag::Constant;
            radius.constant.radius = tries[at].radius;
            BlendJob job{&lane, BlendForm::Fillet, &radius, nullptr, {tries[at].edge}, tries[at].radius,
                         QymEdgeScope::TheseEdges, "fillet", {}, ask->chain, 0.0, ask->section, ask->rho, {}, {}};
            job.overflow = ask->overflow;
            const QymShape& body = side_by_side ? copies[at] : handed;
            if (!seam) {
                bool takes = false;
                const QymStatus status = qym_guarded("fillet/alone", [&]() -> QymStatus {
                    if (!(tries[at].radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
                    takes = takes_alone(side_by_side ? copies[at] : glance, job);
                    return qym_ok();
                });
                if (qym_is_ok(status) && takes) {
                    took[at] = 1U;
                    return;
                }
            }
            QymShape* made = nullptr;
            const QymStatus status = qym_guarded("fillet/alone", [&]() -> QymStatus {
                if (!(tries[at].radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
                std::vector<QymEdgeFault> faults(job.names.size(), QymEdgeFault::Clear);
                return blend(lane, body, job, &made, faults.data());
            });
            delete made;
            took[at] = qym_is_ok(status) ? 1U : 0U;
        };
        if (side_by_side) {
            OSD_Parallel::For(0, static_cast<int>(tries.size()), try_one);
        } else {
            for (int i = 0; i < static_cast<int>(tries.size()); ++i) try_one(i);
        }
        return qym_ok();
    });
}
