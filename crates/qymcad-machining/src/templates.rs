//! TEMPLATES OF OPERATIONS IN THE MACHINING: rows of the plan kept as a template in a library of the person's, and a
//! template laid on a part - each step on the geometry its rule finds there. The one job owned here: the template a
//! request chooses off the shelf, the geometry each of its steps is found on (the curves picked, the flat areas of the
//! parts of the setup, the holes of a diameter), the bottom the tool offers there, and the rows it lays; the save of
//! rows selected as a template. The law of a template and its rows are `qymcad-cam`'s ([`OpTemplate`]).

use qymcad_cam::{
    CamSection, FlatsRecord, GeometryRule, OpGeometry, OpTemplate, OperationId, OperationKind, PartCopyId, SetupId,
    TemplateDrafts, TemplateOperation,
};
use qymcad_doc::Refusal;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_tool::{BenchAsk, BenchView, SectionRequest, ShelfFrom, SlotValue};
use qymcad_tooling::{Library, LibraryEntry};
use qymcad_toolpath::RecordName;

use crate::chain::ChainRead;
use crate::cuts::{AT_THE_CURVES, CutAgain, bottom_again};
use crate::flats::FlatsAgain;
use crate::laid::copy_whole;
use crate::named::{chosen_in, name_of_operation, picks_in};
use crate::section::told;
use crate::shelved::{chosen_of, shelved};
use crate::taken::{CURVES, CurvesAsk, curves_asked};

/// The group of the bar the template is chosen in.
pub(crate) const TEMPLATE: &str = "template";
/// The first choice of the group: none chosen yet.
pub(crate) const NO_TEMPLATE: &str = "none";

/// What a template laid makes, before it is made.
pub(crate) struct TemplateAsked {
    /// The rows, and the steps that found nothing.
    pub(crate) drafts: TemplateDrafts,
}

/// What is said of templates.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TemplateSaid {
    /// No template is chosen on the bar.
    NoneChosen,
    /// The template chosen is on the shelf no more.
    Gone,
    /// No setup is made to lay it in.
    NoSetup,
    /// No step found its geometry.
    NothingFound,
    /// Steps found nothing on the part and are left out.
    Missed {
        /// The steps, from 1.
        steps: Vec<usize>,
    },
    /// Nothing selected is an operation.
    NoRows,
}

impl Said for TemplateSaid {
    fn phrase(&self) -> Phrase {
        let plain = |key: Key| Phrase::new(key);
        match self {
            TemplateSaid::NoneChosen => plain(key!("cam-template-none-chosen")),
            TemplateSaid::Gone => plain(key!("cam-template-gone")),
            TemplateSaid::NoSetup => plain(key!("cam-template-no-setup")),
            TemplateSaid::NothingFound => plain(key!("cam-template-nothing-found")),
            TemplateSaid::Missed { steps } => Phrase::new(key!("cam-template-missed"))
                .with("steps", Arg::List(steps.iter().map(|step| Arg::count(*step)).collect())),
            TemplateSaid::NoRows => plain(key!("cam-template-no-rows")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            TemplateSaid::NoneChosen | TemplateSaid::NoSetup | TemplateSaid::NoRows => Tone::Info,
            TemplateSaid::Gone | TemplateSaid::NothingFound => Tone::Refusal,
            TemplateSaid::Missed { .. } => Tone::Warning,
        }
    }
}

/// THE ROWS THE TEMPLATE `request` CHOOSES LAYS in the setup it asks: every step on the geometry its rule finds -
/// the curves picked, the flat areas of the parts of the setup, the holes of its diameter of the part picked or of
/// the one part of the setup.
///
/// # Errors
///
/// No template chosen, or gone from the shelf; no setup; no step found its geometry.
pub(crate) fn template_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<TemplateAsked, Refusal> {
    let chosen = chosen_in(&request.choices, TEMPLATE).filter(|chosen| chosen.choice.as_str() != NO_TEMPLATE);
    let chosen = chosen.ok_or_else(|| told(&TemplateSaid::NoneChosen))?;
    let template =
        chosen_of(shelved::<OpTemplate>(read.shelves), &chosen.choice).ok_or_else(|| told(&TemplateSaid::Gone))?;
    let setup = crate::op_setup::asked(request, read.section)?.of_plan(read.section, None);
    let setup = setup.ok_or_else(|| told(&TemplateSaid::NoSetup))?;
    let on = LaidOn { request, read, setup };
    let drafts = template.record.laid(setup, &|op| on.found(op));
    if drafts.rows.iter().all(|row| matches!(row, qymcad_cam::RowDraft::Manual(_))) {
        return Err(told(&TemplateSaid::NothingFound));
    }
    Ok(TemplateAsked { drafts })
}

/// What the steps of a template are laid on.
#[derive(Clone, Copy)]
struct LaidOn<'a> {
    request: &'a SectionRequest,
    read: ChainRead<'a>,
    setup: SetupId,
}

impl LaidOn<'_> {
    /// The kind of the step `op` on the geometry its rule finds; `None` where it finds none.
    fn found(&self, op: &TemplateOperation) -> Option<OperationKind> {
        match op.takes {
            GeometryRule::Picked => {
                let ask = CurvesAsk::of_kind(&op.kind)?;
                let taken = curves_asked(self.request, self.read, ask).ok()?;
                let curves = taken.iter().map(|one| one.curves.clone()).collect::<Vec<_>>();
                if curves.is_empty() {
                    return None;
                }
                let mut kind = op.kind.taking(OpGeometry::Curves(curves)).ok()?;
                let again = CutAgain { setup: self.setup, tool: &op.tool, taken: &taken };
                bottom_again(&mut kind, self.read.section, again);
                Some(kind)
            }
            GeometryRule::FoundFlats => {
                let OperationKind::Flats(record) = &op.kind else { return None };
                self.flats(record).map(OperationKind::Flats)
            }
            GeometryRule::TopOfPart => {
                let mut kind = op.kind.taking(OpGeometry::TopOf(self.one_part()?)).ok()?;
                kind.offer_bottom(AT_THE_CURVES);
                Some(kind)
            }
            GeometryRule::WholeParts => {
                let mut kind = op.kind.taking(OpGeometry::Parts(self.parts_whole()?)).ok()?;
                crate::surfaces::foot_again(&mut kind, self.read.section, self.setup);
                Some(kind)
            }
            GeometryRule::HolesOf { diameter } => {
                let part = self.one_part()?;
                let holes = crate::drills::holes_across(part, diameter, self.setup, self.read).ok()?;
                op.kind.taking(OpGeometry::Holes(holes)).ok()
            }
        }
    }

    /// The parts picked, whole; every part of the setup where none is.
    fn parts_whole(&self) -> Option<Vec<PartCopyId>> {
        let picked = crate::setups::picked_parts(self.request, CURVES, self.read.own).ok()?;
        if picked.is_empty() { Some(self.read.section.setup(self.setup)?.parts.clone()) } else { Some(picked) }
    }

    /// Every flat area of the parts of the setup, found anew as `record` finds them.
    fn flats(&self, record: &FlatsRecord) -> Option<FlatsRecord> {
        let own = self.read.own;
        let parts = self.read.section.setup(self.setup)?.parts.clone();
        let picks: Vec<SlotValue> = parts.iter().map(|part| copy_whole(own, *part)).collect();
        let from = self.read.section.side_of(self.setup);
        crate::flats::again(record, &picks, FlatsAgain { read: self.read, from }).ok()
    }

    /// The part holes are found on and a facing goes down to the top of: that of the copy picked, else the one part of
    /// the setup.
    fn one_part(&self) -> Option<PartCopyId> {
        let picks = picks_in(self.request, CURVES);
        let picked = picks.iter().find_map(|value| crate::setups::picked_copy(value, self.read.own));
        picked.or_else(|| {
            let parts = &self.read.section.setup(self.setup)?.parts;
            (parts.len() == 1).then(|| parts.first().copied()).flatten()
        })
    }
}

/// THE ROWS `rows` OF `section` WRITTEN AS A TEMPLATE into the person's library of templates - their first, else a new
/// one - named by the first operation and the count of its steps.
///
/// # Errors
///
/// No operation among them; the law of a template; every key or id taken.
pub(crate) fn saved(view: &BenchView<'_>, section: &CamSection, rows: &[OperationId]) -> Result<BenchAsk, Notice> {
    let first =
        rows.iter().find_map(|id| name_of_operation(section, *id)).ok_or_else(|| Notice::of(&TemplateSaid::NoRows))?;
    let name = Phrase::new(key!("cam-template-named"))
        .with("first", Arg::Phrase(Box::new(first)))
        .with("count", Arg::count(rows.len()));
    let name = view.words.say(&name);
    let template =
        OpTemplate::of_rows(section, rows, RecordName::Typed(name.clone())).map_err(|problem| Notice::of(&problem))?;
    let own = shelved_libraries(view).into_iter().next();
    let library = match own {
        Some(library) => library,
        None => crate::library_desk::begun::<OpTemplate>(view)?,
    };
    let taken = |key: &str| library.record(key).is_some();
    let key = qymcad_doc::apart::apart_by("template", &taken, &|n| format!("template-{n}"));
    let library = library.with(LibraryEntry { key, record: template }).map_err(|problem| Notice::of(&problem))?;
    Ok(crate::library_desk::write(&library, view.shelves))
}

/// The person's own libraries of templates, in the order of the shelf.
fn shelved_libraries(view: &BenchView<'_>) -> Vec<Library<OpTemplate>> {
    let items = view.shelves.items(qymcad_home::ResourceKind::OpTemplate);
    let own = items.iter().filter(|item| item.from == ShelfFrom::Own);
    own.filter_map(|item| item.read.of::<Library<OpTemplate>>().cloned()).collect()
}
