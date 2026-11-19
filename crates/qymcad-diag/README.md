# qymcad-diag

Layer: 4 resources

## Owns
What the program leaves behind when it goes wrong, and how it starts more safely after. `Lifecycle` is the one owner of
the start and the end of the process: it begins the run's journal, installs the panic hook, hears the signals that
end the process (a shutdown is a clean end, not a crash) and, at the next start, writes the report of a run that
stopped without a word. The crate keeps the run journal on disk, one typed event a line, and tells which runs of the
program are still alive by the lock each run holds. `CrashReport` is the one builder of a crash report, for a panic, a
failed start, a lost device and a silent death, with the home folder masked; the reports not shown yet are listed and
marked seen. Every report carries the same block of facts about the build (version, commit, clean tree, release tag)
and the machine (system, window, language, the last kernel refusals), in English. After a run that died drawing, the
graphics ladder picks a safer step for the next start, and the graphics plan ranks the adapters the system offered and
picks adapter, backend and samples. The crate also builds the "Report a problem" text, the prefilled address of the
issue form and the folder of files that travel with it, and lists the ways to support the author.

## Doors
Start and end of the process:
- `Lifecycle::start`, `Started`, `PreviousRun` - start the process: report the runs that stopped without a word, begin this run's journal, install the panic hook, hear the signals; gives this run's id, the lifecycle, what the run before left and what could not be done
- `Lifecycle::note` - tell the lifecycle what the run does: the event goes into the journal, the trail and the block
- `Lifecycle::window`, `Lifecycle::language`, `Lifecycle::kernel_refused`, `WindowSize` - the canvas, the interface language and a kernel refusal, kept for the next report
- `Lifecycle::block` - the diagnostic block as things stand, for the About window and the problem report
- `Lifecycle::report` - write a report now: a start that failed, a device lost
- `Lifecycle::end_asked`, `EndAsked` - whether a signal asked the process to end
- `Lifecycle::end`, `EndedBy` - end the process; the journal says how, and the next start writes no report for it

Run journal:
- `Journal`, `Journal::begin`, `Journal::note`, `Journal::path`, `Journal::written`, `JOURNAL_LIMIT` - the journal of a run, opened for appending, its file and its size; started over with its head events past the limit
- `Journal::previous`, `Journal::read` - the events of the run before, or of a journal file, oldest first
- `Journal::folder_in`, `Journal::path_of` - the folder of the journals of a home and the journal of one run
- `JournalEvent`, `JournalEvent::step`, `JournalEvent::ending`, `JournalEvent::drew_with`, `JournalEvent::line` - one event of a run (start, adapter, graphics, step, frames, device lost, surface failure, operation, document, panic, failed start, end), what it holds, and its line of English
- `OperationName` - the name of an operation as its catalogue key spells it, for the journal and the trail
- `FrameMeter`, `FrameMeter::tick`, `DREW_A_WHILE_FRAMES` - count the frames drawn; the event of the first frame and of ten seconds of drawing
- `SurfaceTally`, `SurfaceTally::seen` - count failed frames per kind; the event of the first and of every hundredth

Which runs are alive:
- `RunJournals`, `RunJournals::of`, `RunJournals::life`, `RunLife` - whether a run of a home is still going, told by the lock it holds; the source of which autosaves are another run's work
- `ProcessMark`, `ProcessMark::of_this_process` - the process of a run, named in the first line of its journal

Crash reports:
- `CrashReport::write`, `CrashCause`, `ReportFacts` - write a report into the crash folder of a home, for a panic, a failed start, a lost device or a silent death
- `CrashReport::compose`, `ReportText` - the text of a report, one shape for every cause
- `CrashReport::unseen`, `CrashReport::newest`, `CrashReport::mark_seen` - the reports not shown yet, the newest one shown or not, and marking one shown (renamed, never deleted)
- `Trail`, `Trail::push`, `Trail::steps`, `TRAIL_LENGTH` - the last operations opened, oldest first
- `DocumentPaths` - where the open document and its autosave live, for a report
- `HomeMask`, `HomeMask::of_this_user`, `HomeMask::new`, `HomeMask::mask` - the home folder replaced by `~` in a text

Build and machine:
- `BuildStamp`, `BuildStamp::of_this_build`, `CommitStamp`, `Tree` - the stamp of this binary: version, commit, its date, whether the tree was clean, the release tag
- `BuildStamp::head`, `BuildStamp::line`, `BuildStamp::tree`, `BuildStamp::report_head` - the build in one word, the line a person copies, the clean tree, the first line of a report
- `DiagnosticBlock`, `DiagnosticBlock::new`, `DiagnosticBlock::note_refusal`, `DiagnosticBlock::text`, `REFUSALS_KEPT` - the facts a report carries about the build and the machine, and the last kernel refusals
- `OsLine`, `OsLine::of_this_machine`, `OsLine::new`, `OsLine::as_str` - the operating system as its own people write it

Graphics:
- `GraphicsLadder::after`, `GraphicsLadder::why`, `GraphicsLadder::avoided`, `StepWhy` - the graphics step a start draws at, from the events of the run before, why, and the backend to keep away from
- `Lifecycle::take_step`, `Lifecycle::back_to_normal` - take the step into the journal; draw as usual from the next start
- `plan_graphics`, `GraphicsAsk`, `GraphicsPlan`, `PlannedAdapter` - the plan of adapter, backend and samples from the offers, the wanted adapter, the step and the settings, the samples clamped to what the device probed
- `GraphicsPlan::told` - the catalogue keys of what the person is told about the plan
- `ranked`, `AdapterOffer`, `DeviceKind`, `Draws` - the adapters offered, best first, in the order the GPU crate self-tests them

Report a problem:
- `ProblemDraft`, `Attachment` - what the person typed and what is to travel with it (picture of the window, environment, last crash, document)
- `report_text` - the whole report as text: what the person said, then the block if ticked
- `issue_url`, `IssueUrl`, `UrlBudget`, `ISSUES_NEW` - the prefilled address of the issue form, the body cut by whole characters to fit the budget
- `collect_report`, `ReportSources`, `ReportFolder` - gather the report and its attachments into a folder of the home, and say what could not be gathered

Support:
- `support_ways`, `SupportWay`, `SupportWay::picture` - the ways to support the author, baked into the binary, each with its QR picture

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- hold a process static except the panic hook, which holds the lifecycle's shared state
- put a path of the person's home into a report: paths are masked
- count a signalled shutdown as a crash
- start threads outside `qymcad-threads`
