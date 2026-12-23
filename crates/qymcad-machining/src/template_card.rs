//! THE CARD OF A TEMPLATE OF OPERATIONS: its name and, step by step, what it does, by which cutter and on what the
//! step finds its geometry. The one job owned here: a template of a library said on its card and in its row of the
//! table; its steps are not edited there - a template is made of rows of the plan ([`crate::templates::saved`]).

use qymcad_cam::{GeometryRule, OpTemplate, TemplateOperation, TemplateStep};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::ItemCell;
use qymcad_toolpath::RecordName;

use crate::card_fields::{CardPart, CardRecord, FirstLibrary, Given};
use crate::named::{given, kind_word, placed};

impl CardRecord for OpTemplate {
    const FIRST: FirstLibrary = FirstLibrary { id: "my-templates", name: key!("cam-lib-my-templates") };

    fn parts(&self) -> Vec<CardPart> {
        self.steps().iter().enumerate().map(|(place, step)| CardPart::Note(step_said(place, step))).collect()
    }

    fn changed(&self, _field: &str, _given: &Given) -> Option<OpTemplate> {
        None
    }

    fn name(&self) -> &RecordName {
        OpTemplate::name(self)
    }

    fn named(&self, name: RecordName) -> OpTemplate {
        OpTemplate::named(self, name)
    }

    const HEADS: &'static [Key] = &[key!("cam-lib-head-template-steps")];

    fn cells(&self) -> Vec<ItemCell> {
        let steps = self.steps().len();
        vec![ItemCell {
            words: Phrase::new(key!("choice-named")).with("name", Arg::count(steps)),
            hint: None,
            order: u32::try_from(steps).ok().map(f64::from),
        }]
    }

    fn also(&self) -> Option<Phrase> {
        None
    }

    fn taken_by(&self, tool: &str) -> Option<&'static str> {
        (tool == crate::template_tool::TOOL).then_some(crate::templates::TEMPLATE)
    }
}

/// The words of the step `step` standing `place`-th from 0: of an operation its name, its cutter and what it finds its
/// geometry by; of a manual step its own words.
fn step_said(place: usize, step: &TemplateStep) -> Phrase {
    match step {
        TemplateStep::Manual(words) => Phrase::new(key!("cam-template-card-manual"))
            .with("step", Arg::count(place + 1))
            .with("words", Arg::Text(words.as_str().to_owned())),
        TemplateStep::Operation(op) => {
            let TemplateOperation { name, tool, kind, takes, .. } = op.as_ref();
            let name = name.as_ref().map_or_else(|| placed(kind_word(kind), place), given);
            Phrase::new(key!("cam-template-card-step"))
                .with("name", Arg::Phrase(Box::new(name)))
                .with("tool", Arg::Phrase(Box::new(crate::tools::tool_name(tool))))
                .with("takes", Arg::Phrase(Box::new(takes_said(*takes))))
        }
    }
}

/// What a step of the rule `takes` is cut on, in words.
fn takes_said(takes: GeometryRule) -> Phrase {
    match takes {
        GeometryRule::Picked => Phrase::new(key!("cam-template-takes-picked")),
        GeometryRule::FoundFlats => Phrase::new(key!("cam-template-takes-flats")),
        GeometryRule::TopOfPart => Phrase::new(key!("cam-template-takes-top")),
        GeometryRule::WholeParts => Phrase::new(key!("cam-template-takes-parts")),
        GeometryRule::HolesOf { diameter } => {
            Phrase::new(key!("cam-template-takes-holes")).with("diameter", Arg::length(diameter.mm))
        }
    }
}
