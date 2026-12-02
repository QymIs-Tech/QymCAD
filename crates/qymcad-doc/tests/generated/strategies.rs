//! The generators of documents: tables of parameters and the test's own reading of them, trees of components with
//! rigid placements and the test's own walk of them, and the history every generated document is written through.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use proptest::test_runner::Config;
use qymcad_doc::{
    ComponentKind, ComponentRec, DocView, Document, Edit, Grounding, History, IdAlloc, Name, OpName, Refusal,
    RunResult, Settle, UndoCap, Visibility,
};
use qymcad_math::{Angle, Placement, Point3, Rotation3, Vec3};
use qymcad_phrase::{Phrase, key};
use qymcad_value::{Formula, Ident, Scope};

/// The cases a property draws: the run's `PROPTEST_CASES` when it is set, else `usual`, a count that keeps the
/// suite of this crate within its budget.
pub(crate) fn config(usual: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|text| text.parse().ok()).unwrap_or(usual);
    Config { cases, ..Config::default() }
}

pub(crate) use crate::wide::Wide;

impl Settle for Wide {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// The name of a step of these documents.
pub(crate) fn step() -> OpName {
    OpName::new(Phrase::new(key!("op-test")))
}

/// Runs one change as one history step.
pub(crate) fn change<T>(
    history: &mut History,
    mut body: impl FnMut(&mut Edit<'_>) -> Result<T, Refusal>,
) -> Result<RunResult<T>, Refusal> {
    history.run(step(), &Wide, &mut body)
}

/// The root assembly every generated document starts from, id 1.
pub(crate) fn root() -> ComponentRec {
    ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Given("Top".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    }
}

/// A history over the root assembly alone.
pub(crate) fn empty_history() -> History {
    History::new(Document::new(root()).unwrap(), UndoCap::FACTORY, &Wide)
}

/// The name of the parameter at a place of the pool of names.
pub(crate) fn param_name(place: usize) -> Ident {
    Ident::new(&format!("p{place}")).unwrap()
}

/// A term of a generated formula.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Term {
    /// A number.
    Number(f64),
    /// The parameter at this place of the pool of names.
    Name(usize),
}

/// How the two terms of a generated formula are joined.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Join {
    Plus,
    Minus,
    Times,
    Least,
    Most,
}

/// A generated formula: one term alone, or two joined.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Draft {
    pub(crate) first: Term,
    pub(crate) rest: Option<Rest>,
}

/// The second term of a formula and its join.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rest {
    pub(crate) join: Join,
    pub(crate) term: Term,
}

fn term_text(term: Term) -> String {
    match term {
        Term::Number(number) => format!("{number}"),
        Term::Name(place) => param_name(place).as_str().to_owned(),
    }
}

impl Draft {
    /// The formula's text.
    pub(crate) fn text(self) -> String {
        let first = term_text(self.first);
        match self.rest {
            None => first,
            Some(Rest { join, term }) => {
                let second = term_text(term);
                match join {
                    Join::Plus => format!("{first} + {second}"),
                    Join::Minus => format!("{first} - {second}"),
                    Join::Times => format!("{first} * {second}"),
                    Join::Least => format!("min({first}, {second})"),
                    Join::Most => format!("max({first}, {second})"),
                }
            }
        }
    }

    /// The formula.
    pub(crate) fn formula(self) -> Formula {
        Formula::parse(&self.text()).unwrap()
    }
}

fn term(names: usize) -> BoxedStrategy<Term> {
    prop_oneof![
        1 => (-100.0..100.0_f64).prop_map(Term::Number),
        1 => (0..=1000_u32).prop_map(|n| Term::Number(f64::from(n))),
        3 => (0..names).prop_map(Term::Name),
    ]
    .boxed()
}

/// A formula over the first `names` names of the pool.
pub(crate) fn draft(names: usize) -> BoxedStrategy<Draft> {
    let join = proptest::sample::select(&[Join::Plus, Join::Minus, Join::Times, Join::Least, Join::Most][..]);
    let rest = proptest::option::of((join, term(names)).prop_map(|parts| Rest { join: parts.0, term: parts.1 }));
    (term(names), rest).prop_map(|parts| Draft { first: parts.0, rest: parts.1 }).boxed()
}

/// A parameter as the test reads it.
#[derive(Clone, Debug)]
pub(crate) struct Param {
    pub(crate) name: Ident,
    pub(crate) formula: Formula,
}

/// What the test's own reading says a parameter comes to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reading {
    /// This number.
    Number(f64),
    /// No number: it reads itself through a chain of names.
    Circle,
    /// No number for another reason: a name with no number, a result that is not a number or out of the spec.
    Fault,
}

/// THE TEST'S OWN READING of a table of parameters: a parameter on a circle of names has none; one reading a name
/// nobody holds or a name without a number has none; else its formula evaluated over the numbers it reads, judged
/// against the spec.
pub(crate) fn read_params(params: &[Param]) -> Vec<Reading> {
    let by_name: BTreeMap<&Ident, usize> = params.iter().enumerate().map(|(k, p)| (&p.name, k)).collect();
    let reads: Vec<Vec<Option<usize>>> =
        params.iter().map(|p| p.formula.names().map(|name| by_name.get(name).copied()).collect()).collect();
    let on_circle: Vec<bool> = (0..params.len()).map(|start| reaches(&reads, start)).collect();
    let mut readings: Vec<Option<Reading>> = vec![None; params.len()];
    for k in 0..params.len() {
        reading_of(k, &Table { params, reads: &reads, on_circle: &on_circle }, &mut readings);
    }
    readings.into_iter().map(|reading| reading.unwrap_or(Reading::Fault)).collect()
}

/// What the reading of one parameter needs.
struct Table<'a> {
    params: &'a [Param],
    reads: &'a [Vec<Option<usize>>],
    on_circle: &'a [bool],
}

/// Whether `start` reaches itself through the names its formulas read.
fn reaches(reads: &[Vec<Option<usize>>], start: usize) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<usize> = reads[start].iter().flatten().copied().collect();
    while let Some(at) = stack.pop() {
        if at == start {
            return true;
        }
        if seen.insert(at) {
            stack.extend(reads[at].iter().flatten().copied());
        }
    }
    false
}

fn reading_of(k: usize, table: &Table<'_>, readings: &mut Vec<Option<Reading>>) -> Reading {
    if let Some(done) = &readings[k] {
        return done.clone();
    }
    let reading = if table.on_circle[k] {
        Reading::Circle
    } else {
        let mut scope: BTreeMap<Ident, f64> = BTreeMap::new();
        let mut whole = true;
        for (name, read) in table.params[k].formula.names().zip(&table.reads[k]) {
            match read.map(|at| reading_of(at, table, readings)) {
                Some(Reading::Number(number)) => {
                    scope.insert(name.clone(), number);
                }
                Some(Reading::Circle | Reading::Fault) | None => whole = false,
            }
        }
        if whole { judged(&table.params[k].formula, &scope) } else { Reading::Fault }
    };
    readings[k] = Some(reading.clone());
    reading
}

fn judged(formula: &Formula, scope: &dyn Scope) -> Reading {
    match formula.eval(scope).ok().map(|number| Wide::value_spec().judge(number)) {
        Some(Ok(number)) => Reading::Number(number),
        Some(Err(_)) | None => Reading::Fault,
    }
}

/// A rigid placement: a turn about any axis by any angle and a shift up to `reach` along each axis, fractional and
/// negative numbers among them.
pub(crate) fn placement(reach: f64) -> BoxedStrategy<Placement> {
    (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64, -7.0..7.0_f64, -reach..reach, -reach..reach, -reach..reach)
        .prop_map(|parts| {
            let axis = Vec3 { x: parts.0, y: parts.1, z: parts.2 };
            let rotation =
                axis.unit().map_or(Rotation3::IDENTITY, |unit| Rotation3::about(unit, Angle::radians(parts.3)));
            Placement { rotation, shift: Vec3 { x: parts.4, y: parts.5, z: parts.6 } }
        })
        .boxed()
}

/// A component of a generated tree: the place of its parent among the components before it (0 is the root), where
/// it stands in its parent, and its place among its siblings.
#[derive(Clone, Debug)]
pub(crate) struct Branch {
    pub(crate) parent: usize,
    pub(crate) placement: Placement,
    pub(crate) order: u32,
}

/// A tree of one to twelve components below the root.
pub(crate) fn tree() -> BoxedStrategy<Vec<Branch>> {
    proptest::collection::vec((any::<prop::sample::Index>(), placement(1000.0), 0..3_u32), 1..=12)
        .prop_map(|raw| {
            raw.into_iter()
                .enumerate()
                .map(|(k, parts)| Branch { parent: parts.0.index(k + 1), placement: parts.1, order: parts.2 })
                .collect()
        })
        .boxed()
}

/// Points a placement is tried on.
pub(crate) const PROBES: [Point3; 3] =
    [Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: -3.5, z: 2.0 }, Point3 { x: -700.0, y: 250.0, z: 1e3 }];

/// THE TEST'S OWN WALK of the tree of `view`: `point` carried from the frame of `component` into the world, one
/// parent at a time.
pub(crate) fn carried(view: DocView<'_>, component: qymcad_doc::Id<ComponentRec>, point: Point3) -> Point3 {
    let mut at = point;
    let mut walk = view.component(component);
    while let Some(here) = walk {
        at = here.placement.point(at);
        walk = here.parent.and_then(|parent| view.component(parent));
    }
    at
}
