//! A TEMPLATE OF OPERATIONS: operations and manual steps of a plan kept apart from any part - each operation with its
//! cutter, its values and the rule its geometry is found by on the part it is laid on - as a record of a library the
//! person keeps in their folder (`cam/templates/*.ron`, [`ResourceKind::OpTemplate`]), read and written by the one
//! reader of libraries ([`Library`]), the starting set baked in ([`built_in_templates`]). The one job owned here: a
//! template made of rows of a section, its law, and the rows it lays on new geometry - which go into the section by the
//! one door that adds rows (`RecordOp::AddRows`), so a template never writes a section itself.

use include_dir::{Dir, include_dir};
use qymcad_doc::Name;
use qymcad_home::{BuiltIn, ResourceKind};
use qymcad_math::Length;
use qymcad_phrase::{Arg, DisplayName, Phrase, Said, Tone, key};
use qymcad_tooling::{
    Library, LibraryEntry, LibraryFile, LibraryProblem, Shelvable, of_ron, row_ron, shown_or_key, to_ron,
};
use qymcad_toolpath::{Coolant, RecordName};
use serde::{Deserialize, Serialize};

use crate::records::cutter_refused;
use crate::{
    CamRefusal, CamSection, CamTool, ManualStep, OperationDraft, OperationId, OperationKind, PlanRow, RowDraft,
    SetupId, StepWords,
};

/// The most steps a template holds: the plan of a setup of the largest sample (the housing) holds 14 rows; 200 leaves
/// room for a whole family of parts.
const MOST_STEPS: usize = 200;

/// The built-in templates of operations, embedded at build time. Read only.
static BUILT_IN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/templates");

/// A library of templates of operations.
pub type TemplateLibrary = Library<OpTemplate>;

/// The built-in libraries of templates as the resource engine takes them.
#[must_use]
pub fn built_in_templates() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN, ResourceKind::OpTemplate)
}

/// HOW A STEP FINDS ITS GEOMETRY on the part a template is laid on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GeometryRule {
    /// What is selected when the template is laid: every step of this rule takes the one pick - a contour, its finish
    /// and the chamfer of its rim on one outline.
    Picked,
    /// Flat areas found anew on the part as a whole ([`OperationKind::finds_its_own`]).
    FoundFlats,
    /// The top of the part the template is laid on, which a facing goes down to ([`crate::FaceTo::TopOf`]).
    TopOfPart,
    /// Every part of the setup the template is laid in, gone over whole ([`crate::OpGeometry::Parts`]).
    WholeParts,
    /// The holes of the part of this diameter: the drilling of a 6.8 for M8 finds every 6.8 hole.
    HolesOf {
        /// The diameter.
        diameter: Length,
    },
}

/// A STEP OF A TEMPLATE.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TemplateStep {
    /// An operation, its geometry taken out.
    Operation(Box<TemplateOperation>),
    /// Words for the machinist.
    Manual(StepWords),
}

/// An operation of a template: an [`OperationDraft`] with no setup and no geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateOperation {
    /// The name the person gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    /// The cutter, whole: found in the table of the section it is laid in, or put in, as for an operation added.
    pub tool: CamTool,
    /// What it does, its geometry blank ([`OperationKind::blanked`]).
    pub kind: OperationKind,
    /// What cools its cut.
    #[serde(default)]
    pub coolant: Coolant,
    /// The way the spindle turns as it cuts.
    #[serde(default, skip_serializing_if = "crate::operation::is_clockwise")]
    pub turn: qymcad_toolpath::SpindleTurn,
    /// Where its tool is touched off for its Z zero, on no face of a part.
    #[serde(default, skip_serializing_if = "crate::OpZero::is_as_setup")]
    pub zero: crate::OpZero,
    /// How it finds its geometry.
    pub takes: GeometryRule,
}

/// A TEMPLATE OF OPERATIONS: its name and its steps, in order. Checked by its law ([`OpTemplate::problem`]) when made
/// and when its library is read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpTemplate {
    name: RecordName,
    steps: Vec<TemplateStep>,
}

/// Why rows of a plan make no template, or a template of a file is none.
#[derive(Clone, Debug, PartialEq)]
pub enum TemplateProblem {
    /// It holds no operation.
    NoOperation,
    /// More steps than a template holds.
    TooMany {
        /// The most.
        most: usize,
    },
    /// A step holds geometry of a part.
    HoldsGeometry {
        /// The step, from 1.
        step: usize,
    },
    /// The cutter or a value of a step is refused.
    Step {
        /// The step, from 1.
        step: usize,
        /// Why.
        refusal: CamRefusal,
    },
}

impl Said for TemplateProblem {
    fn phrase(&self) -> Phrase {
        match self {
            TemplateProblem::NoOperation => Phrase::new(key!("cam-template-no-operation")),
            TemplateProblem::TooMany { most } => {
                Phrase::new(key!("cam-template-too-many")).with("most", Arg::count(*most))
            }
            TemplateProblem::HoldsGeometry { step } => {
                Phrase::new(key!("cam-template-holds-geometry")).with("step", Arg::count(*step))
            }
            TemplateProblem::Step { step, refusal } => Phrase::new(key!("cam-template-step-refused"))
                .with("step", Arg::count(*step))
                .with("why", Arg::Phrase(Box::new(refusal.phrase()))),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            TemplateProblem::NoOperation | TemplateProblem::TooMany { .. } => Tone::Refusal,
            TemplateProblem::HoldsGeometry { .. } | TemplateProblem::Step { .. } => Tone::Error,
        }
    }
}

/// What a template laid makes: the rows to add, in the order of its steps, and the steps that found no geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateDrafts {
    /// The rows: operation drafts and manual steps.
    pub rows: Vec<RowDraft>,
    /// The steps, from 1, whose geometry was not found or did not fit: left out.
    pub missed: Vec<usize>,
}

impl OpTemplate {
    /// The template of `steps` named `name`.
    ///
    /// # Errors
    ///
    /// The law of a template ([`OpTemplate::problem`]).
    pub fn new(name: RecordName, steps: Vec<TemplateStep>) -> Result<OpTemplate, TemplateProblem> {
        let template = OpTemplate { name, steps };
        match template.problem() {
            Some(problem) => Err(problem),
            None => Ok(template),
        }
    }

    /// THE TEMPLATE OF THE ROWS `rows` of `section`, in the order of the plan, named `name`: each operation with its
    /// cutter whole, its geometry taken out and its rule found from it - flat areas found anew stay so, holes of one
    /// diameter are found by it, everything else takes the pick.
    ///
    /// # Errors
    ///
    /// The law of a template ([`OpTemplate::problem`]).
    pub fn of_rows(
        section: &CamSection,
        rows: &[OperationId],
        name: RecordName,
    ) -> Result<OpTemplate, TemplateProblem> {
        let mut steps = Vec::new();
        for entry in section.rows().filter(|entry| rows.contains(&entry.id)) {
            match entry.row {
                PlanRow::Manual(step) => steps.push(TemplateStep::Manual(step.words.clone())),
                PlanRow::Operation(op) => {
                    let Some(tool) = section.tool(op.tool) else { continue };
                    steps.push(TemplateStep::Operation(Box::new(TemplateOperation {
                        name: op.name.clone(),
                        tool: tool.clone(),
                        kind: op.kind.blanked(),
                        coolant: op.coolant,
                        turn: op.turn,
                        zero: op.zero.blanked(),
                        takes: rule_of(&op.kind),
                    })));
                }
            }
        }
        OpTemplate::new(name, steps)
    }

    /// THE LAW OF A TEMPLATE: an operation at least, at most [`MOST_STEPS`] steps, no geometry in any, every cutter
    /// whole and serving its step, every value one the toolpath takes with it. `None` when it holds.
    #[must_use]
    pub fn problem(&self) -> Option<TemplateProblem> {
        if self.steps.len() > MOST_STEPS {
            return Some(TemplateProblem::TooMany { most: MOST_STEPS });
        }
        if !self.steps.iter().any(|step| matches!(step, TemplateStep::Operation(_))) {
            return Some(TemplateProblem::NoOperation);
        }
        self.steps.iter().enumerate().find_map(|(at, step)| {
            let TemplateStep::Operation(op) = step else { return None };
            let step = at + 1;
            if !op.kind.is_blank() || op.zero.face().is_some() {
                return Some(TemplateProblem::HoldsGeometry { step });
            }
            let refusal = cutter_refused(&op.tool, &op.kind)
                .or_else(|| op.kind.values_refused(&op.tool).map(|value| CamRefusal::Value { value }));
            refusal.map(|refusal| TemplateProblem::Step { step, refusal })
        })
    }

    /// THE ROWS IT LAYS into the setup `setup`: every operation step as `found` makes it on the geometry it finds for
    /// it ([`OperationKind::taking`], or flat areas found anew with what stands over them), every manual step as it
    /// is. A step `found` makes nothing of is left out and named in [`TemplateDrafts::missed`].
    pub fn laid(&self, setup: SetupId, found: &dyn Fn(&TemplateOperation) -> Option<OperationKind>) -> TemplateDrafts {
        let mut rows = Vec::new();
        let mut missed = Vec::new();
        for (at, step) in self.steps.iter().enumerate() {
            match step {
                TemplateStep::Manual(words) => rows.push(RowDraft::Manual(ManualStep { setup, words: words.clone() })),
                TemplateStep::Operation(op) => match found(op) {
                    Some(kind) => rows.push(RowDraft::from(OperationDraft {
                        setup,
                        name: op.name.clone(),
                        tool: op.tool.clone(),
                        kind,
                        coolant: op.coolant,
                        turn: op.turn,
                        copies: crate::OpCopies::One,
                        zero: op.zero,
                    })),
                    None => missed.push(at + 1),
                },
            }
        }
        TemplateDrafts { rows, missed }
    }

    /// The template named `name`, its steps as they are.
    #[must_use]
    pub fn named(&self, name: RecordName) -> OpTemplate {
        OpTemplate { name, steps: self.steps.clone() }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &RecordName {
        &self.name
    }

    /// Its steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[TemplateStep] {
        &self.steps
    }
}

/// How the step of `kind` finds its geometry: holes of one diameter by it, flat areas found anew so, the top of a
/// part a facing goes down to on the part laid on, the rest picked.
fn rule_of(kind: &OperationKind) -> GeometryRule {
    match kind.holes().and_then(crate::HolesTaken::one_diameter) {
        Some(diameter) => GeometryRule::HolesOf { diameter },
        None if kind.finds_its_own() => GeometryRule::FoundFlats,
        None => match kind.geometry() {
            crate::OpGeometry::TopOf(_) => GeometryRule::TopOfPart,
            crate::OpGeometry::Parts(_) => GeometryRule::WholeParts,
            crate::OpGeometry::Curves(_) | crate::OpGeometry::Areas(_) | crate::OpGeometry::Holes(_) => {
                GeometryRule::Picked
            }
        },
    }
}

/// A template of a library as its file writes it.
#[derive(Serialize, Deserialize)]
struct TemplateRow {
    key: String,
    template: OpTemplate,
}

/// A library of templates as its file writes it.
#[derive(Serialize, Deserialize)]
#[serde(rename = "TemplateLibrary")]
struct TemplateFile {
    format: u32,
    id: String,
    name: RecordName,
    templates: Vec<TemplateRow>,
}

impl Shelvable for OpTemplate {
    const KIND: ResourceKind = ResourceKind::OpTemplate;
    const LIST: &'static str = "templates";

    fn wrong(&self, key: &str) -> Option<LibraryProblem> {
        self.problem().map(|problem| LibraryProblem::Record { key: key.to_owned(), why: problem.phrase() })
    }

    fn shown(&self, key: &str) -> DisplayName {
        shown_or_key(&self.name, key)
    }

    fn read(text: &str) -> Result<LibraryFile<OpTemplate>, LibraryProblem> {
        let TemplateFile { format, id, name, templates } = of_ron(text)?;
        let records = templates.into_iter().map(|row| LibraryEntry { key: row.key, record: row.template }).collect();
        Ok(LibraryFile { format, id, name, records })
    }

    fn write(file: LibraryFile<OpTemplate>) -> Result<String, LibraryProblem> {
        let LibraryFile { format, id, name, records } = file;
        let templates =
            records.into_iter().map(|entry| TemplateRow { key: entry.key, template: entry.record }).collect();
        to_ron(&TemplateFile { format, id, name, templates })
    }

    fn row(entry: LibraryEntry<OpTemplate>) -> Result<String, LibraryProblem> {
        row_ron(&TemplateRow { key: entry.key, template: entry.record })
    }
}
