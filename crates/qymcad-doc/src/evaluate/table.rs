//! The value table and the one scope algorithm.
//!
//! A [`Table`] is every value of a document with what was typed for it, and the owner of every name, copied out of the
//! document so a proposed change can be tried on the copy: a typed input under a key, a name given, a rename. The
//! algorithm works a table out: the graph of which value reads which, its circles found in one pass (Tarjan, iterative
//! so a long chain read from a file cannot exhaust the stack), then every value after the values it reads. Measured on
//! 150 parameters reading each other in a chain: a walk back from every name took 14 ms in the dev build, the one pass
//! 3.6 ms.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use qymcad_math::tol;
use qymcad_value::{CountRange, Ident, LimitError, NumberKind, Range, Rename, ValueSpec, count_of};

use super::{Evaluation, EvaluationParts, SpecSource, ValueFault, walk};
use crate::{DocView, JointValue, SlotRole, ValueInput, ValueKey};

/// Every value of a document with its input, and every name with its owner; the document it was copied from, whose
/// owners (the kind of a node, of a dimension, of a joint) decide the spec of each value.
pub(crate) struct Table<'v> {
    view: DocView<'v>,
    entries: BTreeMap<ValueKey, ValueInput>,
    owners: BTreeMap<Ident, ValueKey>,
}

impl<'v> Table<'v> {
    /// The values and names of the document as they stand.
    pub(crate) fn of(view: DocView<'v>) -> Table<'v> {
        let mut entries = BTreeMap::new();
        for keyed in walk::every(&view) {
            entries.insert(keyed.key, keyed.value.input().clone());
        }
        // a place that reads the geometry, stands empty and is named holds what the points measure: the name reads
        // that; an empty place no name reads stays out, so a size no one typed is judged against no limits
        for sketch in view.sketches().iter() {
            for item in walk::geometry_places(sketch) {
                let key = ValueKey::SketchItem(crate::SketchItemValue { sketch: sketch.id, item });
                if entries.contains_key(&key) || view.names().name_of(&key).is_none() {
                    continue;
                }
                if let Some(number) = sketch.measured(item) {
                    entries.insert(key, ValueInput::Literal(number));
                }
            }
        }
        let mut owners = BTreeMap::new();
        for entry in view.names().all() {
            owners.insert(entry.name.clone(), entry.key.clone());
        }
        for param in view.params().iter() {
            owners.insert(param.name.clone(), ValueKey::Param(param.id));
        }
        Table { view, entries, owners }
    }

    /// The table with `input` under `key`, in place of what was there or in an empty slot.
    pub(crate) fn set(&mut self, key: ValueKey, input: ValueInput) {
        self.entries.insert(key, input);
    }

    /// The table with `name` given to the value under `key`, a name it held before taken off.
    pub(crate) fn name(&mut self, name: Ident, key: ValueKey) {
        self.owners.retain(|_, held| *held != key);
        self.owners.insert(name, key);
    }

    /// The table as it would stand after `rename`: the name moved to its new spelling and every formula reading it
    /// reading the new one.
    pub(crate) fn rename(&mut self, rename: &Rename) {
        if let Some(key) = self.owners.remove(&rename.from) {
            self.owners.insert(rename.to.clone(), key);
        }
        for input in self.entries.values_mut() {
            if let ValueInput::Formula(formula) = input
                && formula.mentions(&rename.from)
            {
                *formula = formula.renamed(rename);
            }
        }
    }

    /// Every value worked out.
    pub(crate) fn evaluate(&self, specs: &dyn SpecSource) -> Evaluation {
        let graph = Graph::of(self);
        let starts: Vec<usize> = (0..graph.keys.len()).collect();
        let mut outcomes = graph.work_out(&starts, Judge { view: self.view, specs });
        graph.cross_limits(&mut outcomes);
        let mut values = BTreeMap::new();
        let mut faults = BTreeMap::new();
        for (key, outcome) in graph.keys.iter().zip(outcomes) {
            match outcome {
                Some(Ok(number)) => {
                    values.insert((*key).clone(), number);
                }
                Some(Err(fault)) => {
                    faults.insert((*key).clone(), fault);
                }
                None => {
                    faults.insert((*key).clone(), ValueFault::Missing);
                }
            }
        }
        Evaluation::from_parts(EvaluationParts { values, faults, names: self.owners.clone() })
    }

    /// The value under `key` worked out, with only what it reads.
    pub(crate) fn outcome(&self, key: &ValueKey, specs: &dyn SpecSource) -> Result<f64, ValueFault> {
        self.outcomes(core::slice::from_ref(key), specs).pop().unwrap_or(Err(ValueFault::Missing))
    }

    /// The values under `keys` worked out together, in the order of `keys`, with only what they read: one working
    /// out, so a value reading another of them through a chain of names reads its new number.
    pub(crate) fn outcomes(&self, keys: &[ValueKey], specs: &dyn SpecSource) -> Vec<Result<f64, ValueFault>> {
        let graph = Graph::of(self);
        let mut starts = Vec::new();
        for key in keys {
            starts.extend(graph.index_of(key));
            starts.extend(partner_of(key).and_then(|partner| graph.index_of(&partner)));
        }
        let mut outcomes = graph.work_out(&starts, Judge { view: self.view, specs });
        graph.cross_limits(&mut outcomes);
        keys.iter()
            .map(|key| {
                graph
                    .index_of(key)
                    .and_then(|at| outcomes.get(at).cloned().flatten())
                    .unwrap_or(Err(ValueFault::Missing))
            })
            .collect()
    }

    /// The chain by which the value under `key` reads itself, its own name first and last; none when it does not.
    pub(crate) fn circle_through(&self, key: &ValueKey) -> Option<Vec<Ident>> {
        let graph = Graph::of(self);
        let start = graph.index_of(key)?;
        let parts = Tarjan::run(&graph.deps, &[start]);
        let part = parts.iter().find(|part| part.members.contains(&start))?;
        (part.shape == Shape::Circle).then(|| graph.chain(part, start))
    }
}

/// The other limit of a joint slot's pair of limits; none for any other key.
fn partner_of(key: &ValueKey) -> Option<ValueKey> {
    let ValueKey::Joint(JointValue { joint, slot, role }) = key else {
        return None;
    };
    let other = match role {
        SlotRole::LimitMin => SlotRole::LimitMax,
        SlotRole::LimitMax => SlotRole::LimitMin,
        SlotRole::Drive => return None,
    };
    Some(ValueKey::Joint(JointValue { joint: *joint, slot: *slot, role: other }))
}

/// How a number was given: typed as a number, or worked out from a formula.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Given {
    /// Typed as a number.
    Literal,
    /// Worked out from a formula.
    Formula,
}

/// What a worked-out number is judged against: the spec of its key, as the field, Apply and the evaluation of a
/// revision ask. A number that is not finite is outside every spec.
#[derive(Clone, Copy)]
struct Judge<'s> {
    /// The document whose owners decide the specs.
    view: DocView<'s>,
    /// Who declares them.
    specs: &'s dyn SpecSource,
}

impl Judge<'_> {
    /// The spec of the value under `key`.
    fn spec(self, key: &ValueKey) -> ValueSpec {
        self.specs.spec(self.view, key)
    }

    /// The number judged by its spec ([`judge_given`]).
    fn number(spec: &ValueSpec, number: f64, given: Given) -> Result<f64, ValueFault> {
        judge_given(spec, number, given).map_err(|error| ValueFault::Limit { error })
    }
}

/// THE JUDGEMENT OF A NUMBER BY ITS SPEC, as the field, Apply and the evaluation of a revision take it: a typed number
/// as it stands; a count worked out from a formula (`w / 20` copies) is the nearest whole number, as every reader of a
/// count takes it ([`count_of`]), and refused when that lies outside the spec's range, never clamped into it.
pub(crate) fn judge_given(spec: &ValueSpec, number: f64, given: Given) -> Result<f64, LimitError> {
    if given == Given::Formula && spec.number == NumberKind::Whole {
        return whole(spec, number);
    }
    spec.judge(number)
}

/// The count a formula's number stands for under `spec`, or why it has none.
fn whole(spec: &ValueSpec, number: f64) -> Result<f64, LimitError> {
    let range = count_range(spec.range);
    let Some(count) = count_of(number, range) else {
        let error = if !number.is_finite() {
            LimitError::NotFinite
        } else if number.round() < f64::from(range.min) {
            LimitError::Below(spec.range)
        } else {
            LimitError::Above(spec.range)
        };
        return Err(error);
    };
    spec.judge(f64::from(count))
}

/// The whole numbers of a range, as a count is read: from the first whole number at or above its lowest value to the
/// last at or below its highest, within what a count holds.
fn count_range(range: Range) -> CountRange {
    let every = CountRange { min: 0, max: u32::MAX };
    let top = f64::from(u32::MAX);
    let min = count_of(range.min().clamp(0.0, top).ceil(), every).unwrap_or(u32::MAX);
    let max = count_of(range.max().clamp(0.0, top).floor(), every).unwrap_or(0);
    CountRange { min, max }
}

/// The graph of a table: node `i` is the `i`-th key in key order.
struct Graph<'t> {
    /// The keys, in order.
    keys: Vec<&'t ValueKey>,
    /// What was typed for each.
    inputs: Vec<&'t ValueInput>,
    /// The names each formula reads, each once, in the order first written.
    reads: Vec<Vec<Read<'t>>>,
    /// The nodes each node reads: the owners of its names that are in the table.
    deps: Vec<Vec<usize>>,
    /// The name of each node, if it has one.
    names: Vec<Option<&'t Ident>>,
}

/// A name a formula reads, and whose it is.
struct Read<'t> {
    /// The name.
    name: &'t Ident,
    /// Its owner.
    owner: Owner,
}

/// Whose a name a formula reads is.
#[derive(Clone, Copy)]
enum Owner {
    /// A value of the table.
    Node(usize),
    /// A value named so that the document no longer holds: the name stands, its value is gone.
    Gone,
    /// Nobody: the formula itself decides (a constant in another case, or an unknown name).
    Nobody,
}

impl<'t> Graph<'t> {
    fn of(table: &'t Table<'_>) -> Graph<'t> {
        let keys: Vec<&ValueKey> = table.entries.keys().collect();
        let inputs: Vec<&ValueInput> = table.entries.values().collect();
        let mut names = vec![None; keys.len()];
        for (name, key) in &table.owners {
            if let Ok(node) = keys.binary_search(&key) {
                names[node] = Some(name);
            }
        }
        let mut reads = Vec::with_capacity(keys.len());
        let mut deps = Vec::with_capacity(keys.len());
        for &input in &inputs {
            let mut node_reads = Vec::new();
            let mut node_deps = Vec::new();
            if let ValueInput::Formula(formula) = input {
                let mut seen = BTreeSet::new();
                for name in formula.names().filter(|name| seen.insert(*name)) {
                    let owner = match table.owners.get(name) {
                        None => Owner::Nobody,
                        Some(key) => keys.binary_search(&key).map_or(Owner::Gone, Owner::Node),
                    };
                    if let Owner::Node(dep) = owner {
                        node_deps.push(dep);
                    }
                    node_reads.push(Read { name, owner });
                }
            }
            reads.push(node_reads);
            deps.push(node_deps);
        }
        Graph { keys, inputs, reads, deps, names }
    }

    fn index_of(&self, key: &ValueKey) -> Option<usize> {
        self.keys.binary_search(&key).ok()
    }

    /// The outcome of every node `starts` reach; none for a node they do not reach.
    fn work_out(&self, starts: &[usize], judge: Judge<'_>) -> Vec<Option<Result<f64, ValueFault>>> {
        let mut outcomes = vec![None; self.keys.len()];
        for part in Tarjan::run(&self.deps, starts) {
            for &member in &part.members {
                let outcome = match part.shape {
                    Shape::Circle => Err(ValueFault::Circle { chain: self.chain(&part, member) }),
                    Shape::Single => self.one(member, &outcomes, judge),
                };
                outcomes[member] = Some(outcome);
            }
        }
        outcomes
    }

    /// The outcome of one node outside any circle, the nodes it reads already worked out.
    fn one(
        &self,
        node: usize,
        outcomes: &[Option<Result<f64, ValueFault>>],
        judge: Judge<'_>,
    ) -> Result<f64, ValueFault> {
        let spec = judge.spec(self.keys[node]);
        let number = match self.inputs[node] {
            ValueInput::Literal(number) => *number,
            ValueInput::Formula(formula) => {
                formula.units_fit(spec.quantity).map_err(ValueFault::Expr)?;
                let mut scope = BTreeMap::new();
                for read in &self.reads[node] {
                    let read_value = match read.owner {
                        Owner::Node(dep) => match &outcomes[dep] {
                            Some(Ok(value)) => Some(*value),
                            Some(Err(_)) | None => None,
                        },
                        Owner::Gone => None,
                        Owner::Nobody => continue,
                    };
                    let Some(value) = read_value else {
                        return Err(ValueFault::NameWithoutValue { name: read.name.clone() });
                    };
                    scope.insert(read.name.clone(), value);
                }
                formula.eval(&scope).map_err(ValueFault::Expr)?
            }
        };
        let given = match self.inputs[node] {
            ValueInput::Literal(_) => Given::Literal,
            ValueInput::Formula(_) => Given::Formula,
        };
        Judge::number(&spec, number, given)
    }

    /// Takes the numbers off every joint slot whose lower limit came out above its upper one: both limits get
    /// [`ValueFault::CrossedLimits`], since neither is wrong alone and the person mends whichever they meant. A limit
    /// not worked out (not reached, or faulty) leaves its pair as it is.
    fn cross_limits(&self, outcomes: &mut [Option<Result<f64, ValueFault>>]) {
        for (low, key) in self.keys.iter().enumerate() {
            let ValueKey::Joint(JointValue { role: SlotRole::LimitMin, .. }) = key else {
                continue;
            };
            let Some(high) = partner_of(key).and_then(|partner| self.index_of(&partner)) else {
                continue;
            };
            let Some(Some(Ok(min))) = outcomes.get(low) else {
                continue;
            };
            let Some(Some(Ok(max))) = outcomes.get(high) else {
                continue;
            };
            let min = *min;
            let max = *max;
            if min > max + tol::VALUE {
                outcomes[low] = Some(Err(ValueFault::CrossedLimits { min, max }));
                outcomes[high] = Some(Err(ValueFault::CrossedLimits { min, max }));
            }
        }
    }

    /// The chain by which `from` reads itself inside its circle `part`, its own name first and last: the shortest way
    /// round, found breadth first along what each formula reads.
    fn chain(&self, part: &Part, from: usize) -> Vec<Ident> {
        let inside: BTreeSet<usize> = part.members.iter().copied().collect();
        let mut came: BTreeMap<usize, usize> = BTreeMap::new();
        let mut queue = VecDeque::from([from]);
        let mut last = None;
        while let Some(node) = queue.pop_front() {
            if self.deps[node].contains(&from) {
                last = Some(node);
                break;
            }
            for &dep in &self.deps[node] {
                if inside.contains(&dep) && !came.contains_key(&dep) {
                    came.insert(dep, node);
                    queue.push_back(dep);
                }
            }
        }
        let mut way = Vec::new();
        let mut at = last.unwrap_or(from);
        while at != from {
            way.push(at);
            at = came.get(&at).copied().unwrap_or(from);
        }
        way.reverse();
        let own = self.names[from].cloned();
        let mut chain = Vec::with_capacity(way.len() + 2);
        chain.extend(own.clone());
        chain.extend(way.iter().filter_map(|&node| self.names[node].cloned()));
        chain.extend(own);
        chain
    }
}

/// A strongly connected part of the graph: one value, or the values of one circle.
struct Part {
    /// Its nodes.
    members: Vec<usize>,
    /// Whether it is a circle.
    shape: Shape,
}

/// Whether a part of the graph is a circle.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// One value that does not read itself.
    Single,
    /// Values that read each other round, or one value that reads itself.
    Circle,
}

/// Where the depth-first walk of Tarjan's algorithm stands at a node.
#[derive(Clone, Copy)]
enum Visit {
    /// Not reached yet.
    New,
    /// Reached and on the stack: its order of reaching, and the lowest order it reaches back to.
    Open {
        /// The order in which it was reached.
        index: usize,
        /// The lowest order reachable from it through the stack.
        low: usize,
    },
    /// Given to a part.
    Closed,
}

/// One frame of the walk: a node and the next of its edges to follow.
#[derive(Clone, Copy)]
struct Frame {
    /// The node.
    node: usize,
    /// The next edge.
    edge: usize,
}

/// Tarjan's strongly connected components, iterative. Parts come out in dependency order: a part after every part it
/// reads, so working them out in that order needs no second pass.
struct Tarjan<'g> {
    deps: &'g [Vec<usize>],
    visit: Vec<Visit>,
    stack: Vec<usize>,
    calls: Vec<Frame>,
    next: usize,
    parts: Vec<Part>,
}

/// A node of the walk and the lowest index reached from it, for [`Tarjan::lower`].
#[derive(Clone, Copy, Debug)]
struct Reach {
    node: usize,
    reached: usize,
}

impl Tarjan<'_> {
    fn run(deps: &[Vec<usize>], starts: &[usize]) -> Vec<Part> {
        let mut walk = Tarjan {
            deps,
            visit: vec![Visit::New; deps.len()],
            stack: Vec::new(),
            calls: Vec::new(),
            next: 0,
            parts: Vec::new(),
        };
        for &start in starts {
            if matches!(walk.visit[start], Visit::New) {
                walk.descend(start);
            }
        }
        walk.parts
    }

    fn open(&mut self, node: usize) {
        self.visit[node] = Visit::Open { index: self.next, low: self.next };
        self.next += 1;
        self.stack.push(node);
        self.calls.push(Frame { node, edge: 0 });
    }

    fn descend(&mut self, start: usize) {
        self.open(start);
        while let Some(&Frame { node, edge }) = self.calls.last() {
            let Some(&dep) = self.deps[node].get(edge) else {
                self.calls.pop();
                self.finish(node);
                continue;
            };
            if let Some(top) = self.calls.last_mut() {
                top.edge += 1;
            }
            match self.visit[dep] {
                Visit::New => self.open(dep),
                Visit::Open { index, .. } => self.lower(Reach { node, reached: index }),
                Visit::Closed => {}
            }
        }
    }

    fn finish(&mut self, node: usize) {
        let Visit::Open { index, low } = self.visit[node] else {
            return;
        };
        if let Some(&Frame { node: parent, .. }) = self.calls.last() {
            self.lower(Reach { node: parent, reached: low });
        }
        if low == index {
            self.close(node);
        }
    }

    fn lower(&mut self, reach: Reach) {
        let Reach { node, reached } = reach;
        if let Visit::Open { low, .. } = &mut self.visit[node] {
            *low = (*low).min(reached);
        }
    }

    fn close(&mut self, root: usize) {
        let mut members = Vec::new();
        while let Some(member) = self.stack.pop() {
            self.visit[member] = Visit::Closed;
            members.push(member);
            if member == root {
                break;
            }
        }
        let shape = if members.len() > 1 || self.deps[root].contains(&root) { Shape::Circle } else { Shape::Single };
        self.parts.push(Part { members, shape });
    }
}
