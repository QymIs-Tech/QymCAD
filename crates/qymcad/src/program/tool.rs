//! THE TOOL IN HAND, wired to the program: the read view its host is handed ([`HostView`]) built from the session,
//! the registry, the settings and the fonts each time it is asked; the commands run through the registry's one door
//! ([`qymcad_tool::Commands::run`]); and every effect the host answers carried out by the owner it names - a preview
//! by the session's operation door, Apply by the session's edit door (a section of an add-on through
//! [`section_request`] first), a view, a selection, words, a copy to the clipboard, a file chosen.

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Duration;

use qymcad_doc::{AnyId, BodyRef, ItemRef, Refusal, RefusalPlace};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{OpDoor, OpRequest, Preview, ShapeCopy, ShapeOf};
use qymcad_phrase::{Phrase, Tone};
use qymcad_pick::{EmptyPlace, Hit};
use qymcad_scene::SectionPlane;
use qymcad_select::{Modifiers, Picked};
use qymcad_session::{CopyRefused, GestureStep, OpOutcome, SketchScopeChange, ViewLoan};
use qymcad_tool::{
    AfterMade, ApplyAnswer, ApplyJob, ApplyOutcome, ApplyRequest, BenchAsk, BenchView, CommandId, FrameTick, Gesture,
    GestureJob, GestureShow, GestureStage, GrabReach, HostEffect, HostView, Lit, Made, MakeAsk, Origin, Pick,
    PointerPlace, PreviewAnswer, RunOutcome, RunView, SectionRequest, Sections, ShapeDoor, TakeRequest, ToolEvent,
    ToolHint, ToolHost, ToolRequest, ViewLeft, ViewRequest, WorkbenchId, section_applied,
};
use qymcad_view::{CameraChange, TURN_TIME};

use super::{Program, World};
use crate::ask::{ChooseFor, CommandAsk, FileAsk};
use crate::panels::tree;

/// What waits for the copies of heavy meshes to be written.
pub(crate) enum CopyWaited {
    /// An Apply of the tool in hand, which stays applying until it is answered.
    Tool(ApplyJob),
    /// A request a workbench asked for with no tool.
    Bench(SectionRequest),
}

/// Whether the person was told that the copies are being written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    /// Not yet: the request is asked for the first time.
    NotYet,
    /// Told as the request was asked first.
    Before,
}

/// A request not carried out yet: the copies it needs are being written, in the words that say so.
struct CopiesWait {
    said: Refusal,
}

/// Why a request on an add-on's section made none of the document.
enum SectionStopped {
    /// The copies it needs are being written.
    Waits(CopiesWait),
    /// It is refused.
    Refused(Refusal),
}

impl Program {
    /// ASK AGAIN every request that waited for the copies of heavy meshes.
    pub(crate) fn retry_copying(&mut self) {
        for waited in std::mem::take(&mut self.hand.copying) {
            match waited {
                CopyWaited::Tool(job) => {
                    let effects = self.apply_job(job, Told::Before);
                    self.carry_out(effects);
                }
                CopyWaited::Bench(section) => self.section_asked(section, Told::Before),
            }
        }
    }

    /// Whether a request of a workbench waits for a copy.
    pub(crate) fn copying_waits(&self) -> bool {
        self.hand.copying.iter().any(|waited| matches!(waited, CopyWaited::Bench(_)))
    }

    /// THE REQUESTS OF A WORKBENCH WAITING FOR A COPY let go: whether there was one.
    pub(crate) fn copying_dropped(&mut self) -> bool {
        let before = self.hand.copying.len();
        self.hand.copying.retain(|waited| matches!(waited, CopyWaited::Tool(_)));
        self.hand.copying.len() < before
    }

    /// The words that the copies are being written, said once.
    fn copies_wait(&mut self, wait: &CopiesWait, told: Told) {
        if told == Told::NotYet {
            self.world.session.say(Notice::of(&wait.said), Source::Document);
        }
    }

    /// AN APPLY of the tool in hand carried out and answered; one that waits for copies is kept and answered later.
    fn apply_job(&mut self, job: ApplyJob, told: Told) -> Vec<HostEffect> {
        let outcome = match super::unlink::held(self, &job.request) {
            Some(held) => Ok(held),
            None => self.apply_request(&job.request),
        };
        self.applied(job, outcome, told)
    }

    /// The tool answered with `outcome` of `job`, or the job kept while its copies are written.
    fn applied(&mut self, job: ApplyJob, outcome: Result<ApplyOutcome, CopiesWait>, told: Told) -> Vec<HostEffect> {
        match outcome {
            Ok(outcome) => {
                let answer = ApplyAnswer { ticket: job.ticket, outcome };
                self.with_host(|tools, view| tools.step(ToolEvent::Applied(answer), view))
            }
            Err(wait) => {
                self.copies_wait(&wait, told);
                self.hand.copying.push(CopyWaited::Tool(job));
                Vec::new()
            }
        }
    }

    /// A request on an add-on's section a workbench asked for, run as one step or kept while its copies are written.
    fn section_asked(&mut self, section: SectionRequest, told: Told) {
        match section_run(&self.world, &section) {
            Ok(request) => self.operation(&request),
            Err(SectionStopped::Refused(refusal)) => self.world.session.say(Notice::of(&refusal), Source::Document),
            Err(SectionStopped::Waits(wait)) => {
                let waits = |waited: &CopyWaited| matches!(waited, CopyWaited::Bench(held) if *held == section);
                // pressed again while it waits, the request is one
                if !self.hand.copying.iter().any(waits) {
                    self.copies_wait(&wait, told);
                    self.hand.copying.push(CopyWaited::Bench(section));
                }
            }
        }
    }

    /// Hand the tool host and a read view of the world to `act`.
    pub(crate) fn with_host<R>(&mut self, act: impl FnOnce(&mut ToolHost, &HostView<'_>) -> R) -> R {
        let held = held_records(&self.hand.tools);
        let tools = &mut self.hand.tools;
        with_views(&self.world, &held, |host, _bench| act(tools, host))
    }

    /// TELL THE TOOL IN HAND an event of its frame and carry out what it answers.
    pub(crate) fn tool_event(&mut self, event: ToolEvent) {
        if let ToolEvent::Hover(pick) = &event {
            self.hand.pointer = Some(*pick);
        }
        if self.second_face_taken(&event) {
            return;
        }
        // a switch of the tool that is a mode of its workbench sets the mode too (construction of the sketch), as the
        // tool holds it once it took the event
        let switched = if let ToolEvent::Switched(set) = &event { Some(set.key.clone()) } else { None };
        let effects = self.with_host(|tools, view| tools.step(event, view));
        self.carry_out(effects);
        if let Some(mode) = switched.and_then(|key| crate::program::keys::workbench_mode(self, &key)) {
            self.answer(crate::Ask::Switch(mode));
        }
    }

    /// A REQUEST OF THE TOOL HOST: take a tool, reopen what a record was made by, put the tool down, press a button.
    pub(crate) fn tool_request(&mut self, request: ToolRequest, origin: Origin) {
        match request {
            ToolRequest::Take(take) => self.take(take),
            ToolRequest::Reopen(target) => {
                let found = self.world.registry.reopen(&target, &self.world.session.read().doc(), origin);
                if let Some(take) = found {
                    self.take(take);
                }
            }
            ToolRequest::PutDown => {
                let effects = self.hand.tools.put_down(qymcad_tool::PutDownWhy::Cancelled);
                self.carry_out(effects);
            }
            ToolRequest::Press(press) => self.tool_event(ToolEvent::Pressed(press)),
            ToolRequest::Choose(choice) => self.tool_event(ToolEvent::Chose(choice)),
        }
    }

    /// TAKE A TOOL into hand; a refusal is said once, by the host's effect that carries it.
    pub(crate) fn take(&mut self, request: TakeRequest) {
        let answer = self.with_host(|tools, view| tools.take(request, view));
        self.carry_out(answer.effects);
    }

    /// RUN A COMMAND of the registry through its one door; a refusal is said.
    pub(crate) fn run_command(&mut self, ask: &CommandAsk) {
        let held = held_records(&self.hand.tools);
        let tools = &mut self.hand.tools;
        let world = &self.world;
        let left = if world.section.is_some() { ViewLeft::Section } else { ViewLeft::Nothing };
        let ran = with_views(world, &held, |host, bench| {
            let run = RunView { host: *host, bench: *bench, acts: &world.registry, left };
            world.registry.commands().run(&ask.command, ask.origin.clone(), tools, &run)
        });
        if let RunOutcome::Refused(refusal) = &ran.outcome {
            self.world.session.say(Notice::of(refusal), Source::Tool);
        }
        self.carry_out(ran.effects);
        self.bench_asks(ran.asks);
    }

    /// CARRY OUT what the tool host answered, and what the tool answers to each answer, until nothing is left.
    pub(crate) fn carry_out(&mut self, effects: Vec<HostEffect>) {
        let mut queue: VecDeque<HostEffect> = effects.into();
        while let Some(effect) = queue.pop_front() {
            let more = self.effect(effect);
            queue.extend(more);
        }
    }

    fn effect(&mut self, effect: HostEffect) -> Vec<HostEffect> {
        match effect {
            HostEffect::Preview(job) => match self.world.session.preview(&job.request) {
                // Only the newest preview is waited for: the host drops the answer to an older ticket, and asking the
                // older requests again every frame kept more asks on the session's desk than it holds (four), each
                // pushed out and asked afresh, so no pause ever passed. Reported behaviour: an arrow of the extrusion
                // dragged in eight steps left the tool "checking" for 7200 frames.
                Preview::Pending => {
                    self.hand.previews.clear();
                    self.hand.previews.push(job);
                    Vec::new()
                }
                preview @ (Preview::Refused(_) | Preview::Body(_) | Preview::Shown | Preview::Nothing) => {
                    let answer = PreviewAnswer { ticket: job.ticket, preview };
                    self.with_host(|tools, view| tools.step(ToolEvent::Previewed(answer), view))
                }
            },
            HostEffect::Apply(job) => self.apply_job(job, Told::NotYet),
            HostEffect::View(request) => {
                self.view_request(request);
                Vec::new()
            }
            HostEffect::Select(change) => {
                let rows = tree::order(&self.world);
                self.world.session.select(change, &rows);
                Vec::new()
            }
            HostEffect::Say(notice) => {
                self.world.session.say(notice, Source::Tool);
                Vec::new()
            }
            HostEffect::SayStep(notice) => {
                self.world.session.say(notice, Source::Step);
                Vec::new()
            }
            // The previews still waiting were the put-down tool's: asking them again would only keep a trial running,
            // and the trials running for them are stopped, so the kernel is free for the next tool.
            HostEffect::PutDown(_) => {
                self.hand.previews.clear();
                self.hand.copying.retain(|waited| matches!(waited, CopyWaited::Bench(_)));
                self.world.session.let_trials_go();
                Vec::new()
            }
            // the step the take made, gone with no step to redo
            HostEffect::TakeBack(made) => {
                let _taken = self.world.session.take_back_made(&made);
                Vec::new()
            }
            HostEffect::Remember(remembered) => {
                crate::registry::keep_applied(&mut self.world, &remembered);
                self.world.tool_settings.kept.insert(remembered.tool.clone(), remembered);
                Vec::new()
            }
            HostEffect::ChooseFile(wanted) => {
                self.choose_for_tool(wanted);
                Vec::new()
            }
            HostEffect::Clip(request) => {
                self.clip(*request);
                Vec::new()
            }
            HostEffect::Gesture(job) => self.gesture(job),
            HostEffect::Reopen(reopening) => {
                self.tool_request(ToolRequest::Reopen(reopening.target), reopening.origin);
                Vec::new()
            }
        }
    }

    /// A STEP OF THE GESTURE a tool lays its draft in: the session's gesture door, the answer handed back to the tool
    /// as the answer of a preview or of an Apply.
    fn gesture(&mut self, job: GestureJob) -> Vec<HostEffect> {
        match job {
            GestureJob::Show(show) => {
                let GestureShow { job, step } = show;
                let step = match step {
                    GestureStage::Begins => GestureStep::Begin(job.request),
                    GestureStage::Moves => GestureStep::Update(job.request),
                };
                let preview = match self.world.session.gesture(step) {
                    OpOutcome::Pending => Preview::Shown,
                    OpOutcome::Refused(refusal) => Preview::Refused(Box::new(qymcad_ops::RefusedPreview::of(refusal))),
                    OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Busy => Preview::Nothing,
                };
                let answer = PreviewAnswer { ticket: job.ticket, preview };
                self.with_host(|tools, view| tools.step(ToolEvent::Previewed(answer), view))
            }
            GestureJob::Finish(job) => {
                let outcome = match super::unlink::held(self, &job.request) {
                    Some(held) => {
                        let _dropped = self.world.session.gesture(GestureStep::Cancel);
                        Ok(held)
                    }
                    None => self.finish_gesture(&job.request),
                };
                self.applied(job, outcome, Told::NotYet)
            }
            GestureJob::Cancel => {
                let _dropped = self.world.session.gesture(GestureStep::Cancel);
                Vec::new()
            }
        }
    }

    /// The draft laid once more over where the gesture began, and the gesture finished: one undo step. A draft the
    /// session refuses drops the gesture, the document as it was.
    fn finish_gesture(&mut self, request: &ApplyRequest) -> Result<ApplyOutcome, CopiesWait> {
        let ApplyRequest::Operation(request) = request else {
            let _dropped = self.world.session.gesture(GestureStep::Cancel);
            return self.apply_request(request);
        };
        if let OpOutcome::Refused(refusal) = self.world.session.gesture(GestureStep::Update(request.clone())) {
            let _dropped = self.world.session.gesture(GestureStep::Cancel);
            return Ok(ApplyOutcome::Refused(refusal));
        }
        Ok(match self.world.session.gesture(GestureStep::Finish) {
            OpOutcome::Done { name, made } => ApplyOutcome::Made(Made { made, step: name }),
            OpOutcome::Unchanged => ApplyOutcome::Unchanged,
            OpOutcome::Refused(refusal) => ApplyOutcome::Refused(refusal),
            OpOutcome::Pending | OpOutcome::Busy => ApplyOutcome::Busy,
        })
    }

    /// APPLY a request of the tool: one step of the session's edit door; a section of an add-on is made a request of
    /// the document by the tool crate's one door first.
    fn apply_request(&mut self, request: &ApplyRequest) -> Result<ApplyOutcome, CopiesWait> {
        let made;
        let request = match request {
            ApplyRequest::Operation(request) => request,
            ApplyRequest::Section(section) => match section_run(&self.world, section) {
                Ok(request) => {
                    made = request;
                    &made
                }
                Err(SectionStopped::Refused(refusal)) => return Ok(ApplyOutcome::Refused(refusal)),
                Err(SectionStopped::Waits(wait)) => return Err(wait),
            },
        };
        Ok(match self.world.session.run(request) {
            OpOutcome::Done { name, made } => {
                // A sketch a tool made is entered at once: the person draws in it next.
                let sketch =
                    made.iter().find_map(|id| if let AnyId::Sketch(sketch) = id { Some(*sketch) } else { None });
                if let Some(sketch) = sketch {
                    self.sketch_scope(SketchScopeChange::Enter(sketch));
                }
                ApplyOutcome::Made(Made { made, step: name })
            }
            OpOutcome::Unchanged => ApplyOutcome::Unchanged,
            OpOutcome::Refused(refusal) => ApplyOutcome::Refused(refusal),
            OpOutcome::Pending | OpOutcome::Busy => ApplyOutcome::Busy,
        })
    }

    /// A VIEW a tool asked for: a section of the scene, the sketch's sheet shown flat or the space in front, both
    /// borrowed through the one loan of the session, or the view as it was - the section taken off and a view
    /// borrowed given back whole, the camera as the person left it before the tool.
    fn view_request(&mut self, request: ViewRequest) {
        let session = &mut self.world.session;
        match request {
            ViewRequest::Section(plane) => self.world.section = Some(SectionPlane { plane }),
            ViewRequest::Flat(sketch) => {
                let _kept = session.lend_view(ViewLoan::Borrow);
                let facts = session.read().facts();
                if let Some(frame) = qymcad_ops::DerivedFacts::sketch_plane(&facts, sketch) {
                    let _applied = session.view(CameraChange::Face { normal: frame.normal(), over: TURN_TIME });
                }
            }
            // a sheet faced for a pick of contours inside the same command is given back first, so the camera comes
            // back as the person left it once the pick is done, then the view is borrowed again
            ViewRequest::Space => {
                let _back = session.lend_view(ViewLoan::GiveBack);
                let _kept = session.lend_view(ViewLoan::Borrow);
                let _shown = session.lend_view(ViewLoan::Space);
            }
            ViewRequest::Restore => {
                self.world.section = None;
                let _back = session.lend_view(ViewLoan::GiveBack);
            }
            ViewRequest::GiveBack => {
                let _back = session.lend_view(ViewLoan::GiveBack);
            }
            ViewRequest::LetGo => {
                let _back = session.lend_view(ViewLoan::LetGo);
            }
        }
    }

    /// WHAT A WORKBENCH ASKED in answer to an action, a row of its panel or a late answer of a plugin.
    pub(crate) fn bench_asks(&mut self, asks: Vec<BenchAsk>) {
        for ask in asks {
            match ask {
                BenchAsk::Operation(request) => self.operation(&request),
                BenchAsk::Make(ask) => self.make(&ask),
                BenchAsk::Section(section) => self.section_asked(section, Told::NotYet),
                BenchAsk::Tool(request) => self.tool_request(request, Origin::Properties),
                BenchAsk::Say(notice) => self.world.session.say(notice, Source::Program),
                // A workbench names its dialogs by key; the program opens the dialog of that key when the shell
                // holds one, and says nothing more: a key nobody registered is a fault of the workbench's
                // registration, which the registry checks.
                BenchAsk::Dialog(key) => self
                    .hand
                    .shell_asks
                    .push(qymcad_shell::ShellRequest::Open(qymcad_shell::DialogId::new(key.as_str()))),
                // A file a workbench's action asks for is chosen as an import: the formats it names are the formats
                // the program reads.
                BenchAsk::ChooseFile(_) => self.answer(crate::Ask::File(FileAsk::Choose(ChooseFor::Import))),
                BenchAsk::Delete(records) => {
                    self.ask_delete_of(records.into_iter().map(ItemRef::Record).collect());
                }
                BenchAsk::Pick(record) => self.row_picked(record),
                BenchAsk::HandShow(tick) => self.world.session.hand_show(tick),
                BenchAsk::OpenSketch(sketch) => self.sketch_scope(SketchScopeChange::Enter(sketch)),
                BenchAsk::Switch(set) => {
                    self.answer(crate::Ask::Switch(crate::ask::SwitchAsk { switch: set.switch, lit: set.lit }));
                }
                BenchAsk::Shelf(ask) => super::held::shelf_asked(self, ask),
                BenchAsk::WriteInto(into) => super::held::written_into(self, into),
                BenchAsk::ChooseFolder(ask) => self.choose(&super::route::ChosenFor::BenchFolder(ask)),
                BenchAsk::ShowFolder(path) => {
                    let shown = qymcad_home::made_folder(&path)
                        .and_then(|()| self.world.os.open(&qymcad_home::OsTarget::Folder { path }));
                    if let Err(refusal) = shown {
                        self.world.session.say(Notice::of(&refusal), Source::Program);
                    }
                }
            }
        }
    }

    /// THE CHANGE `ask` OF THE PERSON'S FOLDER carried out, and what came of it said.
    pub(crate) fn change_shelf(&mut self, ask: crate::doors::shelves::ShelfDo) {
        let said = match self.world.shelves.change(self.world.session.read().home(), ask) {
            Ok(said) => said,
            Err(refusal) => vec![Notice::of(&refusal)],
        };
        for notice in said {
            self.world.session.say(notice, Source::Program);
        }
        self.tool_event(ToolEvent::ShelfChanged);
    }

    /// THE SHELF READ AGAIN WHERE ITS FOLDERS CHANGED ON THE DISK, what stopped reading said, and the tool in hand and
    /// the workbench told, as after a change the program made ([`Self::change_shelf`]).
    pub(crate) fn shelf_reread(&mut self) {
        let Some(said) = self.world.shelves.reread(self.world.session.read().home()) else { return };
        for notice in said {
            self.world.session.say(notice, Source::Program);
        }
        self.tool_event(ToolEvent::ShelfChanged);
    }

    /// A CHANGE AND WHAT FOLLOWS WHAT IT MADE: the records the step made become the selection, or the component it
    /// made is entered, as its card's way inside enters it.
    fn make(&mut self, ask: &MakeAsk) {
        // a refusal is said on the board by the session's door itself, once
        let made = match self.world.session.run(&ask.request) {
            OpOutcome::Done { made, .. } => made,
            OpOutcome::Refused(_) | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy => return,
        };
        let answer = match ask.then {
            AfterMade::Selected => {
                let items = made.into_iter().map(|id| Picked::whole(ItemRef::Record(id))).collect();
                crate::Ask::Select(qymcad_select::SelectionChange::of(qymcad_select::SelectionOp::Replace, items))
            }
            AfterMade::Entered => {
                let Some(component) = made
                    .iter()
                    .find_map(|id| if let AnyId::Component(component) = id { Some(*component) } else { None })
                else {
                    return;
                };
                let path = qymcad_ops::ContextPath::to_component(self.world.session.read().doc(), component);
                crate::Ask::Navigate(qymcad_session::ContextChange::To(path))
            }
        };
        self.answer(answer);
    }

    /// A RECORD A LIST OF A WORKBENCH NAMES, clicked: the pick of its row for the tool in hand, else the record
    /// selected, added to what is picked with Shift or the command key held.
    fn row_picked(&mut self, record: AnyId) {
        if self.hand.tools.held().is_some() {
            self.tool_event(ToolEvent::Pick(Pick::off_view(Hit::Row { row: record })));
            return;
        }
        // Shift or the command key held adds the record to what is picked, as the released list of joints held them
        let held = self.hand.ctx.as_ref().map_or(egui::Modifiers::NONE, |ctx| ctx.input(|input| input.modifiers));
        let op = qymcad_select::selection_op(qymcad_select::PlaceKind::List, qymcad_ui::selection_modifiers(held));
        let items = vec![Picked::whole(ItemRef::Record(record))];
        self.answer(crate::Ask::Select(qymcad_select::SelectionChange::of(op, items)));
    }

    /// ASK AGAIN every preview the session had not answered.
    pub(crate) fn retry_previews(&mut self) {
        let waiting = std::mem::take(&mut self.hand.previews);
        let effects: Vec<HostEffect> = waiting.into_iter().map(HostEffect::Preview).collect();
        self.carry_out(effects);
    }

    /// A FRAME OF THE VIEW for a tool that animates: the pointer where it stands, the time since the frame before.
    pub(crate) fn tick_tool(&mut self, since: Duration) {
        let animates = self.hand.tools.animates() == qymcad_tool::Animates::EveryFrame;
        if !animates {
            return;
        }
        let pointer = self.hand.pointer.unwrap_or(Pick {
            on: Hit::Place { place: EmptyPlace::Space { at: qymcad_math::Point3::ORIGIN } },
            at: PointerPlace::Off,
            modifiers: Modifiers::NONE,
            gesture: Gesture::Rest,
            grab: GrabReach::least(),
            corner: None,
        });
        self.tool_event(ToolEvent::Frame(FrameTick { pointer, since }));
    }

    /// WHY THE COMMAND `command` MAY NOT RUN NOW ([`qymcad_tool::Commands::lacks`]), said on its button before it is
    /// pressed; `None` for one that may, and for one `lit` ([`Program::lit`]), whose press puts its tool down. `views`
    /// is what the tool in hand holds ([`held_records`]) and the switches of the path bar, read once for all the
    /// buttons of a bar.
    pub(crate) fn lacks(&self, command: &CommandId, views: &ViewsOf<'_>, lit: Lit) -> Option<Notice> {
        if lit == Lit::On {
            return None;
        }
        let registry = &self.world.registry;
        let lacks =
            with_views_of(&self.world, views, |_host, bench| registry.commands().lacks(command, bench, registry));
        lacks.map(|refusal| Notice::of(&refusal))
    }

    /// Whether the command `command` is lit, the switches of the path bar standing as `switches`: its tool in hand.
    pub(crate) fn lit(&self, command: &CommandId, switches: &qymcad_tool::PathSwitches) -> Lit {
        self.world.registry.commands().lit(command, &self.hand.tools, switches)
    }
}

/// THE HINT OF THE TOOL IN HAND ON ITS PLATE: the hint of the command row that took it (the row lit), unless the tools
/// of its workbench `bench` say their own ([`ToolHint::Own`]). The hint is the tool's; the status line keeps what was
/// said.
pub(crate) fn plate_hint(program: &Program, bench: &WorkbenchId) -> Option<Notice> {
    if program.world.registry.tool_hint(bench) == ToolHint::Own {
        return None;
    }
    let switches = program.world.path_switches();
    let row = program.world.registry.commands().rows().find(|row| program.lit(&row.id, &switches) == Lit::On)?;
    Some(Notice { tone: Tone::Info, phrase: Phrase::of_key(row.hint.clone()) })
}

/// What the read views take from the hand and the path bar, gathered once for all who are shown in a frame.
#[derive(Clone, Copy)]
pub(crate) struct ViewsOf<'a> {
    /// What the tool in hand holds.
    pub(crate) holding: &'a Holding,
    /// The switches of the path bar.
    pub(crate) switches: &'a qymcad_tool::PathSwitches,
}

/// THE READ VIEWS OF THE WORLD the tool host and the workbenches are handed, made in this one place and handed to
/// `act`. The tool host reads the head, the revision its draft is laid on; the workbenches read the revision shown, so
/// they draw the draft a gesture lays. A tool reading the pending revision of its own gesture found the size it was
/// trying there (a dimension laid only in the gesture) and asked to change that one, which the head does not hold.
pub(crate) fn with_views<R>(
    world: &World,
    holding: &Holding,
    act: impl FnOnce(&HostView<'_>, &BenchView<'_>) -> R,
) -> R {
    with_views_of(world, &ViewsOf { holding, switches: &world.path_switches() }, act)
}

/// [`with_views`] over what is gathered already: the buttons of a bar are read over one gathering.
pub(crate) fn with_views_of<R>(
    world: &World,
    views: &ViewsOf<'_>,
    act: impl FnOnce(&HostView<'_>, &BenchView<'_>) -> R,
) -> R {
    let ViewsOf { holding, switches } = *views;
    let read = world.session.read();
    let state = read.state();
    let head = read.head();
    let facts = read.facts();
    let sections = Sections {
        registry: &world.registry,
        doc: head.view(),
        facts: &facts,
        evaluation: &head.evaluation,
        shelves: &world.shelves,
    };
    let trials = read.trials();
    let host = HostView {
        doc: head.view(),
        selection: read.selection(),
        settings: &world.tool_settings,
        ops: &world.session,
        sections: &sections,
        evaluation: &head.evaluation,
        path: read.context(),
        sketch: world.sketch(),
        facts: &facts,
        clip: &read,
        switches,
        fonts: &world.fonts,
        shelves: &world.shelves,
        probe: &trials,
        words: &world.words,
        turn: match read.view().view {
            qymcad_view::View::Flat(sheet) => sheet.turn,
            qymcad_view::View::Space(_) => qymcad_view::SheetTurn::Square,
        },
    };
    let pictured = crate::panels::LaidPictured { world };
    let bench = BenchView {
        doc: read.doc(),
        document: read.replaced(),
        key: state.key,
        head: head.key,
        evaluation: &state.evaluation,
        facts: &facts,
        shelves: &world.shelves,
        switches,
        selection: read.selection(),
        held: &holding.records,
        editing: holding.editing,
        reopened: holding.reopened,
        context: read.context(),
        sketch: world.sketch(),
        add_on: world.add_on.as_ref(),
        in_hand: holding.tool.as_ref(),
        laid_by: holding.laid_by,
        laid_of: holding.laid_of,
        standing: &world.watched.standing,
        probe: &trials,
        zoom: zoom_of(&read.view().view),
        numbers: *world.words.numbers(),
        settings: &world.tool_settings,
        words: &world.words,
        eyes: world,
        file: read.file().path.as_deref(),
        pictures: &pictured,
    };
    act(&host, &bench)
}

/// What the tool in hand holds of the document, as the workbenches read it: the records in its slots, and the record
/// it reopened for editing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Holding {
    /// The records its slots hold ([`qymcad_tool::ToolState::records_held`]).
    pub(crate) records: Vec<AnyId>,
    /// The record it reopened ([`qymcad_tool::Editing::record`]).
    pub(crate) editing: Option<AnyId>,
    /// The record of an add-on's section it reopened ([`qymcad_tool::Editing::AddOn`]).
    pub(crate) reopened: Option<qymcad_doc::LaidRef>,
    /// The tool itself.
    pub(crate) tool: Option<qymcad_tool::ToolId>,
    /// Whose bodies stand in the view with it in hand.
    pub(crate) laid_by: qymcad_tool::LaidBy,
    /// The record those bodies are of ([`qymcad_tool::ToolLaid::of`]).
    pub(crate) laid_of: Option<qymcad_doc::LaidRef>,
}

/// What the tool in hand holds of the document; nothing with nothing in hand.
pub(crate) fn held_records(tools: &ToolHost) -> Holding {
    tools.held().map_or_else(Holding::default, |tool| Holding {
        records: tool.state.records_held(tool.spec),
        editing: tool.state.editing.record(),
        reopened: match tool.state.editing {
            qymcad_tool::Editing::AddOn(item) => Some(item),
            qymcad_tool::Editing::New
            | qymcad_tool::Editing::Node(_)
            | qymcad_tool::Editing::Joint(_)
            | qymcad_tool::Editing::Relation(_)
            | qymcad_tool::Editing::SketchItem(_)
            | qymcad_tool::Editing::CompPattern(_)
            | qymcad_tool::Editing::Connector(_)
            | qymcad_tool::Editing::Param(_)
            | qymcad_tool::Editing::Mate(_) => None,
        },
        tool: Some(tool.spec.id.clone()),
        laid_by: tool.derived.lays.as_ref().map_or(qymcad_tool::LaidBy::Workbench, qymcad_tool::ToolLaid::laid_by),
        laid_of: tool.derived.lays.as_ref().and_then(|laid| laid.of),
    })
}

/// The reach of a pick at the zoom `view` stands at, as the viewport gives a pick its reach.
fn zoom_of(view: &qymcad_view::View) -> GrabReach {
    let scale = view.px_per_mm();
    if scale > 0.0 { GrabReach::at_zoom(1.0 / scale) } else { GrabReach::least() }
}

/// THE REQUEST OF THE DOCUMENT a request on an add-on's section makes, through the tool crate's one door, the copies
/// of shapes taken from the session.
///
/// # Errors
///
/// The copies being written; the refusal of the add-on or of the copies.
fn section_run(world: &World, section: &SectionRequest) -> Result<OpRequest, SectionStopped> {
    let read = world.session.read();
    let facts = read.facts();
    let head = read.head();
    let sections = Sections {
        registry: &world.registry,
        doc: read.doc(),
        facts: &facts,
        evaluation: &head.evaluation,
        shelves: &world.shelves,
    };
    let copier = Copier::of(read);
    section_applied(&sections, section, &copier).map_err(|said| match copier.stood.get() {
        CopyStood::Waits => SectionStopped::Waits(CopiesWait { said }),
        CopyStood::Answered => SectionStopped::Refused(said),
    })
}

/// Whether the copies asked through a [`Copier`] were answered.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyStood {
    /// Taken or refused, or none asked.
    Answered,
    /// Being written.
    Waits,
}

/// The copies of shapes the session takes, as the tool crate asks them.
struct Copier<'s> {
    read: qymcad_session::SessionView<'s>,
    stood: Cell<CopyStood>,
}

impl<'s> Copier<'s> {
    /// The copies `read` gives, none asked yet.
    fn of(read: qymcad_session::SessionView<'s>) -> Copier<'s> {
        Copier { read, stood: Cell::new(CopyStood::Answered) }
    }

    /// The words of `refused`, a wait noted.
    fn stopped(&self, refused: &CopyRefused) -> Refusal {
        if *refused == CopyRefused::Waiting {
            self.stood.set(CopyStood::Waits);
        }
        Refusal::told(refused, RefusalPlace::Whole)
    }
}

impl ShapeDoor for Copier<'_> {
    fn copy_shapes(&self, asked: &[ShapeOf]) -> Result<Vec<ShapeCopy>, Refusal> {
        self.read.copy_shapes(asked).map_err(|refused| self.stopped(&refused))
    }

    fn copies_drawn(&self, bodies: &[BodyRef]) -> Result<(), Refusal> {
        self.read.copies_drawn(bodies).map_err(|refused| self.stopped(&refused))
    }
}

/// WHAT STANDS AFTER A REBUILD, asked of the workbenches once for every revision of the derived data of a document, and
/// each thing said once, when it first stands: a part copied into an add-on that changed in the CAD is told at the
/// rebuild that changed it, not at every frame after. A thing is the same while its workbench, what it is about and the
/// key of its words are: a part renamed is not said again. An undo that brings the part back clears it, and the redo
/// that changes it again says it again - it changed again.
pub(crate) fn watch_rebuilds(world: &mut World) {
    let at = {
        let read = world.session.read();
        super::WatchedAt { doc: read.head().key, rev: read.derived().rev() }
    };
    if world.watched.at == Some(at) {
        return;
    }
    let copier = Copier::of(world.session.read());
    let now = with_views(world, &Holding::default(), |_host, bench| world.registry.standing(bench, &copier));
    // asked again at the next frame while a copy to compare is being written
    let at = (copier.stood.get() == CopyStood::Answered).then_some(at);
    let key = |watched: &qymcad_tool::Owned<qymcad_tool::Watched>| {
        watched.item.notice.as_ref().map(|notice| notice.phrase.key.clone())
    };
    let same = |a: &qymcad_tool::Owned<qymcad_tool::Watched>, b: &qymcad_tool::Owned<qymcad_tool::Watched>| {
        a.bench == b.bench && a.item.about == b.item.about && key(a) == key(b)
    };
    let fresh: Vec<Notice> = now
        .iter()
        .filter(|watched| !world.watched.standing.iter().any(|before| same(before, watched)))
        .filter_map(|watched| watched.item.notice.clone())
        .collect();
    world.watched = super::Watching { at, standing: now };
    for notice in fresh {
        world.session.say(notice, Source::Document);
    }
}
