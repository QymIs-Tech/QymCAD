//! WHAT WAITS FOR THE COPIES OF HEAVY MESHES to be written by a job: an Apply of the tool in hand, a request of a
//! workbench. The one job owned here: kept until the copies are there, asked again every frame, and let go - by the
//! person, or in words where a step made meanwhile overtook them.

use qymcad_doc::{Refusal, StepId};
use qymcad_notice::{Notice, Source};
use qymcad_tool::{ApplyAnswer, ApplyJob, ApplyOutcome, HostEffect, SectionRequest, ToolEvent};

use super::Program;
use super::tool::section_run;
use crate::said::AppSaid;

/// What waits for the copies of heavy meshes to be written.
pub(crate) enum CopyWaited {
    /// An Apply of the tool in hand, which stays applying until it is answered.
    Tool(ApplyJob),
    /// A request a workbench asked for with no tool.
    Bench(SectionRequest),
}

/// A request waiting, and the newest step of the person it was asked after: one made since lets it go.
struct AskedAfter {
    one: CopyWaited,
    step: Option<StepId>,
}

/// THE REQUESTS WAITING FOR THE COPIES of heavy meshes to be written.
#[derive(Default)]
pub(crate) struct Copying {
    waited: Vec<AskedAfter>,
}

impl Copying {
    /// Whether none waits.
    pub(crate) fn is_empty(&self) -> bool {
        self.waited.is_empty()
    }

    /// Every one let go: another document stands.
    pub(crate) fn clear(&mut self) {
        self.waited.clear();
    }

    /// The Apply of the tool put down let go; the requests of a workbench wait on.
    pub(super) fn tool_let_go(&mut self) {
        self.waited.retain(|waited| matches!(waited.one, CopyWaited::Bench(_)));
    }
}

/// Whether the person was told that the copies are being written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Told {
    /// Not yet: the request is asked for the first time.
    NotYet,
    /// Told as the request was asked first.
    Before,
}

/// A request not carried out yet: the copies it needs are being written, in the words that say so.
pub(super) struct CopiesWait {
    /// The words.
    pub(super) said: Refusal,
}

/// Why a request on an add-on's section made none of the document.
pub(super) enum SectionStopped {
    /// The copies it needs are being written.
    Waits(CopiesWait),
    /// It is refused.
    Refused(Refusal),
}

impl Program {
    /// ASK AGAIN every request that waited for the copies of heavy meshes; where the person made a step since they were
    /// asked, they are let go in words instead: landed now, they would stand after that step and copy what it changed.
    pub(crate) fn retry_copying(&mut self) {
        if self.hand.copying.is_empty() {
            return;
        }
        let stands = self.world.session.read().newest_step();
        let mut overtaken = std::mem::take(&mut self.hand.copying.waited);
        let current: Vec<AskedAfter> = overtaken.extract_if(.., |waited| waited.step == stands).collect();
        for AskedAfter { one, .. } in current {
            match one {
                CopyWaited::Tool(job) => {
                    let effects = self.apply_job(job, Told::Before);
                    self.carry_out(effects);
                }
                CopyWaited::Bench(section) => self.section_asked(section, Told::Before),
            }
        }
        // one that landed made a step of its own: those still waiting beside it are not overtaken by it
        let stands = self.world.session.read().newest_step();
        for waited in &mut self.hand.copying.waited {
            waited.step = stands;
        }
        if !overtaken.is_empty() {
            self.copying_overtaken(overtaken);
        }
    }

    /// The requests `waited` overtaken by a step let go, said once: the tool in hand reads the document as it stands
    /// and is applied again by the person.
    fn copying_overtaken(&mut self, waited: Vec<AskedAfter>) {
        self.world.session.say(Notice::of(&AppSaid::CopyOvertaken), Source::Document);
        for AskedAfter { one, .. } in waited {
            if let CopyWaited::Tool(job) = one {
                let effects = self.applied(job, Ok(ApplyOutcome::Overtaken), Told::Before);
                self.carry_out(effects);
            }
        }
    }

    /// `one` kept until its copies are written, asked after the step the document stands at.
    fn copying_waits_for(&mut self, one: CopyWaited) {
        let step = self.world.session.read().newest_step();
        self.hand.copying.waited.push(AskedAfter { one, step });
    }

    /// Whether a request of a workbench waits for a copy.
    pub(crate) fn copying_waits(&self) -> bool {
        self.hand.copying.waited.iter().any(|waited| matches!(waited.one, CopyWaited::Bench(_)))
    }

    /// THE REQUESTS OF A WORKBENCH WAITING FOR A COPY let go: whether there was one.
    pub(crate) fn copying_dropped(&mut self) -> bool {
        let waited = &mut self.hand.copying.waited;
        let before = waited.len();
        waited.retain(|waited| matches!(waited.one, CopyWaited::Tool(_)));
        waited.len() < before
    }

    /// The words that the copies are being written, said once.
    fn copies_wait(&mut self, wait: &CopiesWait, told: Told) {
        if told == Told::NotYet {
            self.world.session.say(Notice::of(&wait.said), Source::Document);
        }
    }

    /// AN APPLY of the tool in hand carried out and answered; one that waits for copies is kept and answered later.
    pub(super) fn apply_job(&mut self, job: ApplyJob, told: Told) -> Vec<HostEffect> {
        let outcome = match super::unlink::held(self, &job.request) {
            Some(held) => Ok(held),
            None => self.apply_request(&job.request),
        };
        self.applied(job, outcome, told)
    }

    /// The tool answered with `outcome` of `job`, or the job kept while its copies are written.
    pub(super) fn applied(
        &mut self,
        job: ApplyJob,
        outcome: Result<ApplyOutcome, CopiesWait>,
        told: Told,
    ) -> Vec<HostEffect> {
        match outcome {
            Ok(outcome) => {
                let answer = ApplyAnswer { ticket: job.ticket, outcome };
                self.with_host(|tools, view| tools.step(ToolEvent::Applied(answer), view))
            }
            Err(wait) => {
                self.copies_wait(&wait, told);
                self.copying_waits_for(CopyWaited::Tool(job));
                Vec::new()
            }
        }
    }

    /// A request on an add-on's section a workbench asked for, run as one step or kept while its copies are written.
    pub(super) fn section_asked(&mut self, section: SectionRequest, told: Told) {
        match section_run(&self.world, &section) {
            Ok(request) => self.operation(&request),
            Err(SectionStopped::Refused(refusal)) => self.world.session.say(Notice::of(&refusal), Source::Document),
            Err(SectionStopped::Waits(wait)) => {
                let waits = |waited: &AskedAfter| matches!(&waited.one, CopyWaited::Bench(held) if *held == section);
                // pressed again while it waits, the request is one
                if !self.hand.copying.waited.iter().any(waits) {
                    self.copies_wait(&wait, told);
                    self.copying_waits_for(CopyWaited::Bench(section));
                }
            }
        }
    }
}
