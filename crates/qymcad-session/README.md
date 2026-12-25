# qymcad-session

Layer: 6 session

## Owns
The one owner of an open document and every door that changes or reads it. `Session` holds the document with its
history, the selection, the active context (the assembly or part worked in), the sketch scope, the view, the derived
data the rebuild follows the head with, the kernel session, the job runner, the clipboard, the notice board and the
files service. Every change is an `OpRequest` run as one named undo step, or refused with nothing changed; a drag, a
value tried while typed or a joint being edited is a gesture that lands as one step at its end. The crate runs the
rebuild after each change and once per frame (`Session::tick`), stops it or starts it from nothing on request, answers
questions to the kernel without waiting, and runs the kernel trials and sketch solves a tool previews and checks with,
so a tool's check before Apply reads the same facts as the run. The files service makes a new document (a part, an
assembly, the first-start sample, a template), opens, saves and saves as, writes the autosave and offers recovery of
another run's work, asks about unsaved work before leaving or quitting, asks once what to do with sketches a step left
without their support, imports every format by its extension (asking
for the units or the plane when the file does not say, and showing the model landed while the person chooses),
exports bodies to an exact or a mesh file and a sketch's curves to a drawing, and saves a component into the library
or puts a library part into an assembly. It also says what the window is titled by, where a file chooser opens and
whether the document is still a blank slate. `SessionView` is the read side the window, the tools and the harness
read.

## Doors
- `Session::settle_from_nothing` - every edit settled from nothing, no sketch keeping its solved parts, problem or regions from run to run: the whole path a check runs beside a session that keeps them
- `Session::new`, `SessionStart`, `NewKind` - start a session holding a new document; what it starts with (home, settings, kernel factory, thread budget, journal, build stamp)
- `Session::run`, `OpOutcome` - the edit door: one `OpRequest` as one named undo step, or a refusal and no change
- `Session::gesture`, `GestureStep` - a drag, a value tried while typed or a joint being edited, as one step when it ends
- `Session::undo`, `Session::redo` - move the history one step, the component worked in put back as it stood with the revision brought back; with a gesture open, drop the gesture
- `Session::take_back` - take back the last step and forget it, with nothing left to redo
- `Session::take_back_made` - the same, only when the last step is the one that made the records named
- `Session::sketch_scope`, `SketchScopeChange`, `SketchScoped` - enter or leave an open sketch; undo walks only its steps while it is open; a new sketch left untouched is taken back, and leaving lets go what was picked inside the sketch
- `Session::navigate`, `ContextChange`, `Navigated`, `NavRefused` - move the active context into or out of a component
- `Session::select` - change the selection (never an undo step)
- `Session::hand_show`, `SessionView::hand_shown` - an item shown or hidden by its tick in the tree, view state of the document (never a step, not saved, gone with the document)
- `Session::view` - change the camera of the document (never an undo step)
- `Session::view_whole` - the document framed whole by the next frame that shows all of it
- `Session::lend_view`, `ViewLoan`, `Lent` - put the 3D view aside and show the flat sheet of a sketch for a tool, and give it back (`ViewLoan::GiveBack`) or let it go as the tool is put down (`ViewLoan::LetGo`: the camera the person moved kept where the tool showed the same kind of view; a loan under a sketch entered handed to the sketch)
- `Session::section_view`, `SectionView` - the view of the CAD put aside as another section of the program (an add-on: the Machining) is entered, and given back as the CAD is worked in again; the frame the section seats its own view in meanwhile (`SectionView::Seated`)
- `Session::tick`, `Tick` - once per frame: jobs land, the rebuild follows the head, waiting trials start, the autosave is written, a turn of the view moves on (`Tick::view` says what the window owes it)
- `Session::stop_rebuild`, `Session::rebuild_everything` - stop the running rebuild once (the edit it was deriving taken back at the press, the trials holding the kernel stopped); build every node again from nothing
- `Session::let_trials_go` - the trials and the counts of surfaces of a tool put down stopped and its asks let go, the kernel free for the next tool
- `Session::ask_kernel` - a question about bodies to the kernel, answered without waiting (not ready, busy, or the answer)
- `Session::threads_changed`, `PoolMove` - move the session onto a pool of another size without building anything again; `Session::solve_threads` - the cores its sketch solves spread over
- `Session::settings_changed` - take changed general settings: undo cap and autosave period follow at once
- `Session::new_event`, `Session::say` - start a new action on the notice board; tell the person something on behalf of the window or the program
- `Session::faults`, `SessionView::faults` - every fault of the document shown and of its rebuild, with its notice, remembered while nothing changes
- `Session::file`, `FileRequest`, `FileOutcome`, `Choice`, `ChosenFile`, `Leaving` - the files door: new, open, save, save as, templates, recovery, import, export, library parts
- `Session::take_chooser` - the file chooser a cleared leaving wants, handed to the window once
- `Session::unsaved`, `UnsavedAnswer`, `UnsavedQuestion`, `Dialog` - the question about unsaved work and the person's answer
- `SeatLostQuestion`, `Session::seats_answered` - the question raised once when a step the person made takes away the support of sketches and datums (`Dialog::SeatLost`; an undo, a redo and an opening raise none), and its answer dropping it
- `Session::close`, `CloseIntent`, `CloseOutcome` - end the program: ask about unsaved work on a quit, then wait for every job within a bound
- `SessionView::rows_key`, `RowsKey` - the key the rows of the document (the tree, the cards) are read for: the revision shown and its derived data, or those a gesture that writes only where components stand began on
- `SessionView::save_waited_for` - the save a leaving (quit, a new document, another file) waits for, what the window shows its card of saving for
- `Session::drop_read`, `lets_go` - a file being read left, the document shown kept, said now: one brought in stops being read at its next step, one opening reads on and what it reads is let go when it lands; which jobs a card may let go
- `ImportRequest` (the file and the names the window shows for the components here, what a part that comes in is numbered against), `ImportFrom`, `PendingLanding::file`, `PendingLanding::question`, `PendingQuestion`, `ScaleQuestion`, `AskWhy`, `SeatAnswer`, `PendingAnswer` - an imported file waiting for its units, factor or plane, and what the question asks
- `Session::try_answer`, `Session::answer` - show a waiting model landed at a unit or factor while the person chooses; land the file as one step, or drop it
- `ModelSize::of`, `Factors::same`, `unit_by_factor` - whether a model's size is taken without asking; whether two factors are one; the unit a typed factor names
- `ImportUnits::from_codes`, `ImportUnits::codes`, `ImportUnits::of`, `Session::import_units_known`, `SessionView::import_units` - the unit last chosen for each format whose files name none, kept between runs
- `ExportAsk`, `MeshDetail`, `MeshDeflection::new`, `MeshPreset`, `MESH_PRESETS`, `ShownNames::of` - an export of bodies to an exact or a mesh file: which bodies, how finely (the four details a mesh file is offered at), named as the tree names them
- the seat of the values the add-ons derive (`DerivedFacts::derived` of the facts): asked by key, computed by a job of the next tick, kept for the life of the document, until another of its name is asked, until another of its name and subject is asked, or until nobody asked for it for ten seconds (`Keeps`, `LastOf`) - a key once asked for the life of the document never let go by a name; the job of a value let go is told to stop by the next tick, one not started yet computes nothing; `SessionView::derived_waits` says one waits to be started, so the window asks for the next frame
- `FilesExportAsk`, `NamedBytes` (`FileRequest::ExportFiles`) - several files a workbench made written into one folder by one such job, each over a file of its name
- `SketchExportAsk`, `SessionView::drawing_curves` - an export of a sketch's curves to a drawing file; the curves it writes
- `SavePartAsk`, `InsertPartAsk` - a component saved into the person's library as a part; a library part put into an assembly
- `Session::clip`, `ClipOutcome`, `SessionView::clipboard` - copy or cut into the clipboard; what it holds. Past its document a cut is a copy, a sketch and its curves come with numbers for formulas, an operation or a formula with no number is let go in words
- `SessionView::copy_shapes`, `SessionView::copies_drawn`, `CopyRefused` - the exact shapes asked as the kernel saves them: of bodies of the latest derived data installed, a body that is a mesh as its mesh, without waiting on the kernel, or from the shapes the bundle saved, a heavy mesh written by a job the request waits for; of the plate a sketch bounds, built by a kernel session of its own: what an add-on keeps of a shape it works on
- `Clip::paste_components`, `Clip::paste_geometry`, `Clip::paste_sketch` - the paste request of what the clipboard holds, for the edit door (a sketch where a `SketchLanding` says)
- `Clip::node` - the node the clipboard holds, its command opened with its values as a new operation by the paste
- `Session::autosave_now` - the work not written autosaved at once by a job, whatever the clock of the autosave says
- `Session::autosave_waited` - the same with its write waited for, where no frame follows
- `beside`, `SessionView::autosave_file` - where the autosave of a document is written
- `AutosaveManifest::of_text`, `RecoveryOffer::file`, `RunsSeen`, `NoRunsSeen` - the work another run left in its autosave and which runs are alive
- `SavedMark`, `Dirty`, `DocFile`, `SessionView::dirty`, `SessionView::file` - whether the document differs from the revision last written, loaded or created; its file and the build that wrote it last (`DocFile::saved_by`)
- `SessionView::replaced` - how many times the document was replaced by another, opened or made new: a reader tells by it that the document it worked in is gone
- `SessionView::newest_step` - the newest step the person made; what a rebuild writes into the head (projections laid, the name of a new body) makes no step: a request that waited for a job tells by it that the document moved on
- `SessionView::title`, `DocTitle`, `DocName` - what the window is titled by
- `SessionView::chooser_start`, `ChooserFor`, `ChooserStart` - the folder and file name a chooser opens with; an export of one component or sketch under the name of its path the interface gives
- `SessionView::slate`, `Slate` - whether the document is still a blank slate
- `Session::read`, `SessionView` - a read of the open document
- `SessionView::state`, `SessionView::head`, `SessionView::doc`, `SessionView::derived` - the revision shown, the committed head, the document shown, the derived data installed
- `SessionView::context`, `SessionView::sketch_scope`, `SessionView::sketch_as_made`, `SessionView::selection`, `SessionView::view` - the active context, the open sketch, whether a sketch stands as it was made (taken back on leaving), the selection, the view state
- `SessionView::carried_sketch` - which part of its sketch the drag, the turn or the scale under way carries as one body, and how far, with nothing written yet: the view draws that part moved by it
- `SessionView::board`, `SessionView::running`, `SessionView::names`, `SessionView::dialogs`, `SessionView::pending` - the notice board, the jobs running, the step names undo and redo reach, the questions waiting, the file waiting to land
- `SessionView::run`, `SessionView::general`, `SessionView::home` - this run, the general settings the session works by, the home of the person's files
- `SessionView::facts`, `Facts` - the facts of the derived data a check and a tool's hooks read (placements, faces, edges, clashes, the free place beside a component)
- `SessionView::facts`, `Facts` (its `DerivedFacts::drawn_shape`) - the drawing of an exact shape an add-on keeps in a side file, from the seat of drawings by its digest and how finely it is asked (`Fineness`: as the view draws it, or within a length of its surface), the same for the view and a tool's hooks: drawn once by a job of the tick on a kernel session of its own, the frame never waiting
- `SessionView::facts`, `Facts` (its `DerivedFacts::body_drawn`) - a body of the CAD drawn as a copy taken of it now would be: its mesh, its edges and the kinds of its faces under the names a copy carries, at the quality the kernel meshes at, read off the last rebuild with no kernel and no wait; a bare mesh by its copy, with the faces found in it, `Waiting` while a job writes or draws it; nothing for a body not built
- `Facts::forget_failed` - the value of an add-on whose job refused it or ended with nothing forgotten, so the next asking starts another job
- `SessionView::trials`, `Trials`, `DEBOUNCE` - the kernel trials and sketch solves a tool reads before Apply (a trial names the faces the node adds; a command that lays no node is refused in words); the pause an ask following another waits, an ask after a quiet starting at the next tick
- `SessionView::trial_starts_next` - whether a trial waits for the next tick, so the window asks for that frame
- `OpDoor` impl for `Session` - the check of a request against the head and its preview by the kernel's trial, for tools
- `ClipDoor` impl for `SessionView` - the clipboard as a tool's paste reads it
- `JournalSink`, `NoJournal` - where the session writes the name of each operation it opens

## Must not
- depend on egui, eframe, wgpu, `qymcad-words`, `qymcad-tool`, a workbench, the shell or `qymcad-occt`: the kernel is reached through `qymcad-kernel-port` only
- start a thread: every thread is a job of the one job runner on the one thread budget
- change the document except through `Session::run` and the gesture doors
- touch the disk outside a job
- keep anything of the previous document after New or Open: the whole per-document host is replaced
