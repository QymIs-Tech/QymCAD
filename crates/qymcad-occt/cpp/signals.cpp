// THE PROCESS: the handlers that turn a fault inside OCCT into an exception, the pool of threads OCCT draws from,
// OCCT's messenger kept off standard output, the locks on what OCCT shares across the process, and the check that the
// kernel this bridge runs on refuses in words. This file owns the only process state of the bridge besides OCCT's own:
// the handlers set once, the outcome of the first `qym_process_init`, and the locks of `qym_alone`.

#include "common.hpp"

#include <Message.hxx>
#include <Message_Messenger.hxx>
#include <Message_PrinterOStream.hxx>
#include <OSD.hxx>
#include <OSD_ThreadPool.hxx>
#include <Standard_ProgramError.hxx>
#include <Standard_Version.hxx>

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <mutex>
#include <thread>

#if __has_include(<malloc.h>)
#include <malloc.h>
#endif

#ifdef _WIN32
#include <windows.h>
#else
#include <csignal>
#include <signal.h>
#endif

namespace {

/// The signals a person sends - an interrupt, a hang-up, a quit, a termination: they stop the program and are no
/// failure of an operation, so they keep the handlers they had before OCCT's were set.
#ifndef _WIN32
constexpr int QYM_PERSON_SIGNALS[] = {SIGINT, SIGHUP, SIGQUIT, SIGTERM};
constexpr size_t QYM_PERSON_SIGNAL_COUNT = sizeof(QYM_PERSON_SIGNALS) / sizeof(QYM_PERSON_SIGNALS[0]);
#endif

/// Once for the process: a fault, a bad float and an illegal instruction jump to the nearest `OCC_CATCH_SIGNALS`.
bool qym_set_process_handlers() noexcept {
#ifndef _WIN32
    struct sigaction before[QYM_PERSON_SIGNAL_COUNT];
    for (size_t i = 0; i < QYM_PERSON_SIGNAL_COUNT; ++i) sigaction(QYM_PERSON_SIGNALS[i], nullptr, &before[i]);
#endif
    OSD::SetSignal(OSD_SignalMode_Set, false);
#ifndef _WIN32
    for (size_t i = 0; i < QYM_PERSON_SIGNAL_COUNT; ++i) sigaction(QYM_PERSON_SIGNALS[i], &before[i], nullptr);
#endif
    return true;
}

/// Whether a fault would reach OCCT's handler on this system: a fault raised with no handler of OCCT's in place ends
/// the process, and the self-test is there to refuse in words, never to end it.
bool qym_fault_handler_set() noexcept {
#ifdef _WIN32
    // `/EHa`: a structured exception reaches `catch (...)` even where no translator turned it into a failure
    return true;
#else
    struct sigaction now;
    if (sigaction(SIGSEGV, nullptr, &now) != 0) return false;
    if ((now.sa_flags & SA_SIGINFO) != 0) return now.sa_sigaction != nullptr;
    return now.sa_handler != SIG_DFL && now.sa_handler != SIG_IGN;
#endif
}

/// A fault provoked on purpose inside the guard: what a reading of memory the kernel does not own looks like to it.
void qym_provoke_fault() {
#ifdef _WIN32
    RaiseException(EXCEPTION_ACCESS_VIOLATION, 0, 0, nullptr);
#else
    std::raise(SIGSEGV);
#endif
}

/// Whether a status is the `KernelFault` a guard writes for a failure it caught.
bool qym_came_back_typed(const QymStatus& status) noexcept {
    return status.reason == QymReason::KernelFault && status.detail.len > 0;
}

/// THE CHECK OF THE BUILD: one known `Standard_Failure` thrown by a check compiled into OCCT itself
/// (`gp_Trsf::SetValues` with axes spanning no volume, in TKMath; a check written in a header would be compiled with
/// this bridge's flags and prove nothing of OCCT's), and one fault converted into an exception. Both must come back
/// through the guard as typed reasons. An OCCT built with its checks taken out returns from the first with nothing
/// said, and a build without converted signals ends the process on the second; either way the kernel would fail
/// silently on a real body.
QymStatus qym_self_test() noexcept {
    const QymStatus failure = qym_guarded("process/self-test/failure", []() -> QymStatus {
        gp_Trsf none;
        none.SetValues(0.0, 0.0, 0.0, 0.0,  //
                       0.0, 0.0, 0.0, 0.0,  //
                       0.0, 0.0, 0.0, 0.0);
        return qym_ok();
    });
    if (!qym_came_back_typed(failure))
        return qym_fault("process/self-test",
                         "a check of OCCT passed a transformation of no volume without a word: OCCT was built with its "
                         "exceptions disabled");
    if (!qym_fault_handler_set())
        return qym_fault("process/self-test", "no handler of OCCT stands for a fault: signals are not converted");
    const QymStatus signal = qym_guarded("process/self-test/signal", []() -> QymStatus {
        qym_provoke_fault();
        return qym_ok();
    });
    if (!qym_came_back_typed(signal))
        return qym_fault("process/self-test", "a fault raised inside the guard did not come back as a failure");
    return qym_ok();
}

/// NOTHING TO STANDARD OUTPUT: OCCT's default messenger prints to it (the writer of STEP prints its statistics of every
/// transfer), and the program speaks to the person in its own words or not at all. What OCCT has to say of a failure
/// comes back as the words of the exception the guard catches.
void qym_silence_messenger() { Message::DefaultMessenger()->RemovePrinters(STANDARD_TYPE(Message_PrinterOStream)); }

/// The threads of the processor, as the system tells; zero where it does not.
int qym_cores() { return static_cast<int>(std::thread::hardware_concurrency()); }

/// The pool every parallel pass of OCCT draws from (the tessellation, the booleans): `asked` threads, or all but one
/// when zero, which leaves a machine usable while a heavy rebuild runs. Sized again whenever a call asks another size:
/// the program's budget follows the setting of how many cores the kernel may take, and the pool follows the budget.
/// A pool another thread computes on keeps its size (`Init` throws `Standard_ProgramError` then, and the next call
/// asks again).
void qym_size_pool(uint32_t asked) {
    static std::mutex sizing;
    const std::lock_guard<std::mutex> alone(sizing);
    const int all_but_one = std::max(1, qym_cores() - 1);
    const int want = asked > 0 ? static_cast<int>(std::min<uint32_t>(asked, 1U << 16)) : all_but_one;
    const occ::handle<OSD_ThreadPool>& pool = OSD_ThreadPool::DefaultPool();
    if (pool->NbThreads() == want) return;
    try {
        pool->Init(want);
    } catch (const Standard_ProgramError&) {
        // in use by another thread's call: the size it has serves that call, and the next call asks again
    }
}

}  // namespace

void qym_signals_here() noexcept {
    // the handlers of the process once (a function-local static is set up once, whatever thread comes first)
    static const bool process = qym_set_process_handlers();
    (void)process;
    // and the translation on this thread: on Windows a fault becomes an exception per thread; elsewhere this keeps the
    // floating-point traps off on the thread, as the process asked
    OSD::SetThreadLocalSignal(OSD_SignalMode_Set, false);
}

std::unique_lock<std::recursive_mutex> qym_alone(QymShared what) {
    static std::recursive_mutex exchange;
    switch (what) {
        case QymShared::Exchange: return std::unique_lock<std::recursive_mutex>(exchange);
    }
    return std::unique_lock<std::recursive_mutex>(exchange);
}

extern "C" {

QymStatus qym_process_init(const QymProcessInit* init) noexcept {
    return qym_guarded("process/init", [&]() -> QymStatus {
        const QymStatus need = qym_need("process/init", {{"null init", init}});
        if (!qym_is_ok(need)) return need;
        // the pool is sized and the build checked by the first call; a later one changes nothing and gives the same
        // answer, so a kernel that failed its check never passes it by being asked again
        static const QymStatus outcome = [&]() noexcept {
            const QymStatus sized = qym_guarded("process/pool", [&]() -> QymStatus {
                qym_silence_messenger();
                qym_size_pool(init->pool_threads);
                return qym_ok();
            });
            if (!qym_is_ok(sized)) return sized;
            return qym_self_test();
        }();
        return outcome;
    });
}

QymStatus qym_pool_fit(uint32_t threads) noexcept {
    return qym_guarded("process/pool", [&]() -> QymStatus {
        qym_size_pool(threads);
        return qym_ok();
    });
}

QymStatus qym_pool_threads(uint32_t* out) noexcept {
    return qym_guarded("process/pool", [&]() -> QymStatus {
        const QymStatus need = qym_need("process/pool", {{"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = static_cast<uint32_t>(OSD_ThreadPool::DefaultPool()->NbThreads());
        return qym_ok();
    });
}

#ifdef M_ARENA_MAX
namespace {

/// The fewest heaps of the process, whatever the processor.
constexpr int QYM_HEAPS_LEAST = 4;
/// The most heaps of the process, whatever the processor.
constexpr int QYM_HEAPS_MOST = 12;

/// The heaps the process may have: one for two threads of the processor, within the bounds above.
int qym_heaps() { return std::clamp(qym_cores() / 2, QYM_HEAPS_LEAST, QYM_HEAPS_MOST); }

}  // namespace
#endif

// THE HEAPS OF THE C LIBRARY BOUNDED FOR THE WHOLE PROCESS, where the GNU one would give eight a core: every thread
// that allocates beside another takes a heap of its own, and the pieces OCCT frees stay scattered over all of them. The
// limit is fixed when the ninth heap is made, so it is set before any thread of the program starts.
// ONE FOR TWO THREADS, not fewer: threads sharing a heap wait for each other at every allocation. An engine of 255
// bodies brought in on 20 threads (the work of all threads, reading and then making the bodies): four heaps 231 s and
// 169 s, ten 192 s and 133 s, twelve 188 s and 133 s; its bodies made alone in 14.4-15.2 s with four, 9.9 s with
// twelve, 10.4 s with no limit, the peak 1.4, 1.6 and 1.8 GB. Measured of four, three full rebuilds at a load of 4-14:
// the filter of the examples, peak 285-305 MB with the heaps as they come (the released program 209-219 MB),
// 158-176 MB with four, the rebuild 4.95-5.77 s of work either way; the case of the
// examples 436-468 MB against 243-250 MB (released 300-371 MB), 3.8-4.1 s against 4.2-4.5 s (released 4.3-5.5 s). Two
// heaps gave 152-195 MB and 4.0-6.0 s. A C library without the setting keeps its own way.
QymStatus qym_process_heaps() noexcept {
    return qym_guarded("process/heaps", []() -> QymStatus {
#ifdef M_ARENA_MAX
        (void)mallopt(M_ARENA_MAX, qym_heaps());
#endif
        return qym_ok();
    });
}

// THE PROCESS LEFT AT ONCE, its streams written out: a call of the kernel may still run on a thread, and the way out of
// `main` takes the statics of OCCT and of the graphics driver down under it.
void qym_process_leave() noexcept {
    (void)std::fflush(nullptr);
    std::_Exit(EXIT_SUCCESS);
}

QymStatus qym_occt_version(QymVersionOut* out) noexcept {
    return qym_guarded("process/version", [&]() -> QymStatus {
        const QymStatus need = qym_need("process/version", {{"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = QymVersionOut{OCC_VERSION_MAJOR, OCC_VERSION_MINOR, OCC_VERSION_MAINTENANCE};
        return qym_ok();
    });
}

}  // extern "C"
