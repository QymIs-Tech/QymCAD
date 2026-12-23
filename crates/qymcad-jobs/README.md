# qymcad-jobs

Layer: 4 behaviour

## Owns
The one job runner of the program: whatever runs off the window's thread runs here. That is a rebuild, a load, a save,
an autosave, an import, an export, a trial of the command in hand, a recognition preview, the raising of imported
solids into the kernel, an interference check, a long question to the kernel, and the upkeep of the program's folders (the twelve `JobKind`s). A job is a
closure or a `Job` started by `JobRunner::spawn` with a `JobSpec` (its kind, whether it holds the window as a barrier,
the label its card or sign shows, whether it may be stopped). It runs with a `JobWatch`, which carries the stop it
listens to between steps (the kernel port's `Stop`, so it is handed to the kernel unchanged) and the `Progress` it
writes. It lands as a `JobDone` that the owner polls once per frame. The runner lists the running jobs for the window
with their progress, stop state and start time. It asks one job to stop, or refuses with a reason. It waits for one
job within a time limit when there is no later frame to poll at. At the end of the program it stops what may be stopped
and waits for the rest, handing back what landed during the wait so a save that ends then is not lost. A job that
unwinds lands as unfinished instead of taking the program down. The runner runs on the workers of the one thread budget
or, for a headless check, in place when started: one code path, two places to run it. It is generic over the output of
its jobs, so it knows no document, rebuild or file type. A job that ended without an output and a refused stop each
carry their own words and tone.

## Doors
- `JobRunner`, `JobRunner::new`, `RunMode` - a runner with nothing running; jobs run on the workers of the one thread budget (`RunMode::Threads`) or in place when started, for a headless check (`RunMode::Inline`)
- `JobRunner::run_on`, `JobRunner::mode` - change where the jobs started from now on run, after the budget was started or resized, and read where they run
- `JobRunner::spawn`, `JobSpec`, `JobId` - start a job with its kind, presence, label and stoppability; the id it is known by afterwards
- `JobKind`, `JobKind::ALL`, `JobKind::key`, `JobKind::name`, `JobKind::writes_a_file` - the twelve kinds of work done off the window's thread, the list of all of them, each kind's catalogue key and name as a phrase, and whether the closing of the program waits for it: it writes a file of the person
- `Presence`, `Stoppable` - whether a running job holds the window as a modal barrier, holds the panels round a view left live (a loud rebuild), stays quiet or is not shown at all (a rebuild with nothing to build), and whether it may be stopped or is all or nothing
- `Job`, `JobEnd` - the work itself (any `FnOnce(&JobWatch) -> JobEnd<T> + Send` closure is a job) and how it ended by itself: finished with an output, or stopped
- `JobWatch`, `Progress`, `Advance` - what a running job reads and writes: the stop to listen to between steps, and how many of its steps are done out of how many
- `JobRunner::landed`, `Landed`, `JobDone`, `Unfinished` - every job that ended since the last poll, in start order, polled once per frame; finished with its output, or unfinished because it was stopped, unwound (`Unfinished::Panicked`) or never ran
- `JobRunner::running`, `RunningView`, `StopState` - the jobs running now as the window shows them: id, kind, label, presence, stoppability, progress, whether a stop was asked, and when it started
- `JobRunner::stop`, `StopRefused` - ask one job to stop at its next step; refused for an all-or-nothing job or an id not running
- `JobRunner::wait` - wait for one job at most a given time and take its result out, where there is no later frame to poll at
- `JobRunner::wait_all`, `Ending`, `WaitAll` - at the end of the program: stop what may be stopped (or let all finish), wait at most a given time, hand back what landed and what was still running
- `Unfinished`, `StopRefused` - each tells itself to the person through `Said`: a phrase naming the kind of the job, and its tone

## Must not
- own a thread: threads are started only by `qymcad-threads`
- hold a global: the runner is an owned value
- depend on a document, rebuild or file type: the owner names the one enum of outputs
- depend on egui, eframe, wgpu or `qymcad-words`
- depend on a crate of a higher layer
