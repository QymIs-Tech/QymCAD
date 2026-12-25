//! The build of the registry: each workbench that is on registers, then every contribution is checked against the
//! others, against the help and against the catalogue, and every fault is listed at once.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_help::WorkbenchHelp;
use qymcad_phrase::{Arg, MessageKey, Phrase, Said, Tone, key};

use super::{AddOnRow, ArticleUser, CodeKind, Owned, Registrar, Registry, RegistryError, Shelves};
use crate::{
    BenchKind, BodyGrab, CommandRow, Commands, Flow, GrabBy, Lit, Reopens, Runs, SectionUse, SpecFault, ToolContract,
    ToolId, ToolTable, Workbench, contract_points,
};

/// What every workbench that is on registered, gathered.
#[derive(Default)]
struct Gathered {
    benches: Vec<Arc<dyn Workbench>>,
    add_ons: Vec<AddOnRow>,
    commands: Vec<CommandRow>,
    tools: Vec<Arc<dyn crate::Tool>>,
    cards: Vec<Owned<crate::CardSpec>>,
    panels: Vec<Owned<crate::PanelSpec>>,
    path_switches: Vec<Owned<crate::PathSwitchSpec>>,
    help: Vec<WorkbenchHelp>,
    settings: Vec<Owned<crate::SettingsSectionSpec>>,
    words: Vec<crate::CatalogueSource>,
    icons: Vec<crate::IconSource>,
    contracts: Vec<ToolContract>,
    grabs: Vec<Owned<BodyGrab>>,
    sections: Vec<Owned<crate::SectionCode>>,
    section_ops: Vec<Owned<Arc<dyn crate::SectionOp>>>,
    errors: Vec<RegistryError>,
}

pub(super) fn build(
    benches: &[Arc<dyn Workbench>],
    switches: &qymcad_settings::AddOnStates,
    shelves: &Shelves<'_>,
) -> Result<Registry, Vec<RegistryError>> {
    let mut gathered = Gathered::default();
    let mut ids = Vec::new();
    for bench in benches {
        let id = bench.id();
        if ids.contains(&id) {
            gathered.errors.push(RegistryError::Duplicate { what: CodeKind::Bench, code: id.as_str().to_owned() });
            continue;
        }
        ids.push(id.clone());
        let kind = bench.kind();
        if let BenchKind::AddOn(switch) = kind {
            let lit = switches.of(id.settings_code()).map_or(switch.default, Lit::from);
            gathered.add_ons.push(AddOnRow { id: id.clone(), head: bench.head(), caution: bench.caution(), lit });
            if lit == Lit::Off {
                continue;
            }
        }
        gather(&mut gathered, bench, kind, shelves);
    }
    let checked = check_tools(&mut gathered, shelves);
    let tools = checked;
    check_commands(&mut gathered, &tools, shelves);
    let reopeners = reopeners(&mut gathered, &tools);
    check_contracts(&mut gathered, &tools);
    check_grabs(&mut gathered, &tools);
    check_codes(&mut gathered);
    if !gathered.errors.is_empty() {
        return Err(gathered.errors);
    }
    Ok(Registry {
        benches: gathered.benches,
        add_ons: gathered.add_ons,
        commands: Commands::of(gathered.commands),
        tools: Arc::new(tools),
        reopeners,
        cards: gathered.cards,
        panels: gathered.panels,
        path_switches: gathered.path_switches,
        help: gathered.help,
        settings: gathered.settings,
        words: gathered.words,
        icons: gathered.icons,
        contracts: gathered.contracts,
        grabs: gathered.grabs,
        sections: gathered.sections,
        section_ops: gathered.section_ops,
    })
}

/// One workbench registers; what it registered is gathered under its id.
fn gather(gathered: &mut Gathered, bench: &Arc<dyn Workbench>, kind: BenchKind, shelves: &Shelves<'_>) {
    let id = bench.id();
    let head = bench.head();
    word(gathered, shelves, &head.name);
    match (bench.section(), kind) {
        (SectionUse::Own(code), BenchKind::AddOn(_)) => {
            gathered.sections.push(Owned { bench: id.clone(), item: code });
        }
        (SectionUse::Own(_), BenchKind::Cad) => gathered.errors.push(RegistryError::SectionOnCad { bench: id.clone() }),
        (SectionUse::None, BenchKind::Cad | BenchKind::AddOn(_)) => {}
    }
    let mut registrar = Registrar::new(id.clone(), kind);
    if let Err(refusal) = bench.register(&mut registrar) {
        gathered.errors.push(RegistryError::Refused { bench: id, refusal });
        return;
    }
    let found = registrar.found;
    gathered.benches.push(Arc::clone(bench));
    gathered.commands.extend(found.commands);
    gathered.tools.extend(found.tools);
    gathered.cards.extend(found.cards.into_iter().map(|item| owned(&id, item)));
    for panel in &found.panels {
        word(gathered, shelves, &panel.title);
    }
    gathered.panels.extend(found.panels.into_iter().map(|item| owned(&id, item)));
    for switch in &found.path_switches {
        word(gathered, shelves, &switch.word);
    }
    gathered.path_switches.extend(found.path_switches.into_iter().map(|item| owned(&id, item)));
    gathered.help.extend(found.help);
    gathered.settings.extend(found.settings.into_iter().map(|item| owned(&id, item)));
    gathered.words.extend(found.words);
    gathered.icons.extend(found.icons);
    gathered.grabs.extend(found.grabs.into_iter().map(|item| owned(&id, item)));
    gathered.contracts.extend(found.contracts);
    gathered.section_ops.extend(found.section_ops.into_iter().map(|item| owned(&id, item)));
    gathered.errors.extend(found.errors);
}

/// A contribution of `bench`.
fn owned<T>(bench: &crate::WorkbenchId, item: T) -> Owned<T> {
    Owned { bench: bench.clone(), item }
}

/// A key shown that has no English words.
fn word(gathered: &mut Gathered, shelves: &Shelves<'_>, key: &MessageKey) {
    let missing = RegistryError::MissingWord { key: key.clone() };
    if !shelves.words.has(key) && !gathered.errors.contains(&missing) {
        gathered.errors.push(missing);
    }
}

/// The tools: no id twice, every spec sound, every head's article in the help, every word in the catalogue.
fn check_tools(gathered: &mut Gathered, shelves: &Shelves<'_>) -> ToolTable {
    let tools = std::mem::take(&mut gathered.tools);
    for tool in &tools {
        let spec = tool.spec();
        for fault in spec.faults() {
            gathered.errors.push(RegistryError::BadSpec { tool: spec.id.clone(), fault });
        }
        if !shelves.articles.has(&spec.head.help) {
            let by = ArticleUser::Tool(spec.id.clone());
            gathered.errors.push(RegistryError::MissingArticle { article: spec.head.help.clone(), by });
        }
        for key in spec.words() {
            word(gathered, shelves, key);
        }
    }
    match ToolTable::of(tools) {
        Ok(table) => table,
        Err(twice) => {
            for tool in twice.tools {
                gathered.errors.push(RegistryError::Duplicate { what: CodeKind::Tool, code: tool_code(&tool) });
            }
            ToolTable::default()
        }
    }
}

fn tool_code(tool: &ToolId) -> String {
    format!("{}.{}", tool.bench, tool.tool)
}

/// The commands: no id or action twice, keys in their workbench's area, tools registered, articles in the help, words
/// in the catalogue.
fn check_commands(gathered: &mut Gathered, tools: &ToolTable, shelves: &Shelves<'_>) {
    let commands = std::mem::take(&mut gathered.commands);
    let mut seen_ids = Vec::new();
    let mut seen_actions = Vec::new();
    for row in &commands {
        if seen_ids.contains(&&row.id) {
            let code = format!("{}.{}", row.id.bench, row.id.command);
            gathered.errors.push(RegistryError::Duplicate { what: CodeKind::Command, code });
        }
        seen_ids.push(&row.id);
        if seen_actions.contains(&&row.action) {
            gathered.errors.push(RegistryError::Duplicate { what: CodeKind::Action, code: row.action.to_string() });
        }
        seen_actions.push(&row.action);
        if row.action.area != *row.id.bench.area() {
            let error = RegistryError::ActionOutsideArea { command: row.id.clone(), action: row.action.clone() };
            gathered.errors.push(error);
        }
        match &row.runs {
            Runs::Tool(run) if tools.get(&run.tool).is_none() => {
                gathered.errors.push(RegistryError::UnknownTool { command: row.id.clone(), tool: run.tool.clone() });
            }
            Runs::Press(run)
                if !tools
                    .iter()
                    .any(|tool| tool.spec().id.bench == row.id.bench && tool.spec().press(&run.press).is_some()) =>
            {
                let error = RegistryError::UnknownPress { command: row.id.clone(), press: run.press.clone() };
                gathered.errors.push(error);
            }
            Runs::Tool(_) | Runs::Action(_) | Runs::Press(_) => {}
        }
        if !shelves.articles.has(&row.help) {
            let by = ArticleUser::Command(row.id.clone());
            gathered.errors.push(RegistryError::MissingArticle { article: row.help.clone(), by });
        }
        word(gathered, shelves, &row.name);
        word(gathered, shelves, &row.hint);
    }
    gathered.commands = commands;
}

/// Every grab takes a tool the registry holds, a workbench takes one tool per press, and a tool applied by a drag
/// has a handle to drag or is taken by a drag of the view (the drag of a body of an assembly drags the body itself).
fn check_grabs(gathered: &mut Gathered, tools: &ToolTable) {
    for tool in tools.iter() {
        let spec = tool.spec();
        let dragged = |grab: &Owned<BodyGrab>| grab.item.by == GrabBy::Drag && grab.item.tool.tool == spec.id;
        if spec.flow == Flow::Drag && spec.handles.is_empty() && !gathered.grabs.iter().any(dragged) {
            gathered
                .errors
                .push(RegistryError::BadSpec { tool: spec.id.clone(), fault: SpecFault::DragWithoutHandles });
        }
    }
    for (at, grab) in gathered.grabs.iter().enumerate() {
        let bench = || grab.bench.clone();
        if tools.get(&grab.item.tool.tool).is_none() {
            gathered.errors.push(RegistryError::GrabOfNoTool { bench: bench(), tool: grab.item.tool.tool.clone() });
        }
        // two tools for one press of one workbench split what they take: a press on a thing both take would be
        // taken by whichever was registered first (the Sketch drags a dimension's label and its points apart)
        let shared = |b: &BodyGrab| b.wants.kinds.iter().any(|kind| grab.item.wants.kinds.contains(kind));
        let before = gathered
            .grabs
            .iter()
            .take(at)
            .any(|b| b.bench == grab.bench && b.item.by == grab.item.by && shared(&b.item));
        if before {
            gathered.errors.push(RegistryError::TwoGrabs { bench: bench(), by: grab.item.by });
        }
    }
}

/// The reopening tool of every kind of record: exactly one each.
fn reopeners(gathered: &mut Gathered, tools: &ToolTable) -> BTreeMap<Reopens, ToolId> {
    let mut by_kind: BTreeMap<Reopens, Vec<ToolId>> = BTreeMap::new();
    for tool in tools.iter() {
        let spec = tool.spec();
        for kind in &spec.reopens {
            by_kind.entry(*kind).or_default().push(spec.id.clone());
        }
    }
    let mut reopeners = BTreeMap::new();
    for (kind, ids) in by_kind {
        if ids.len() > 1 {
            gathered.errors.push(RegistryError::TwoReopeners { kind, tools: ids });
        } else if let Some(id) = ids.into_iter().next() {
            reopeners.insert(kind, id);
        }
    }
    reopeners
}

/// The contracts: each of a registered tool, one per tool, without a gap against its spec.
fn check_contracts(gathered: &mut Gathered, tools: &ToolTable) {
    let mut seen = Vec::new();
    for contract in &gathered.contracts {
        if seen.contains(&&contract.tool) {
            let code = tool_code(&contract.tool);
            gathered.errors.push(RegistryError::Duplicate { what: CodeKind::Contract, code });
        }
        seen.push(&contract.tool);
        let Some(tool) = tools.get(&contract.tool) else {
            gathered.errors.push(RegistryError::ContractOfNoTool { tool: contract.tool.clone() });
            continue;
        };
        if let Err(gaps) = contract_points(tool.spec(), contract) {
            for gap in gaps {
                gathered.errors.push(RegistryError::ContractGap { tool: contract.tool.clone(), gap });
            }
        }
        let laid = contract.dependency.as_ref().and_then(|dependency| dependency.laid.as_ref());
        if let Some(laid) = laid
            && tools.get(&laid.tool).is_none()
        {
            let error =
                RegistryError::DownstreamOfNoTool { tool: contract.tool.clone(), downstream: laid.tool.clone() };
            gathered.errors.push(error);
        }
    }
}

/// The codes of cards, panels, path switches, sections and section operations: none twice.
fn check_codes(gathered: &mut Gathered) {
    let mut twice = Vec::new();
    let mut check = |what: CodeKind, codes: Vec<String>| {
        let mut seen = Vec::new();
        for code in codes {
            if seen.contains(&code) {
                twice.push(RegistryError::Duplicate { what, code });
            } else {
                seen.push(code);
            }
        }
    };
    let owned = |bench: &crate::WorkbenchId, code: &str| format!("{bench}.{code}");
    check(CodeKind::Card, gathered.cards.iter().map(|c| owned(&c.bench, c.item.key.as_str())).collect());
    check(CodeKind::Panel, gathered.panels.iter().map(|p| owned(&p.bench, p.item.key.as_str())).collect());
    check(CodeKind::PathSwitch, gathered.path_switches.iter().map(|s| owned(&s.bench, s.item.key.as_str())).collect());
    check(CodeKind::Section, gathered.sections.iter().map(|s| s.item.code().as_str().to_owned()).collect());
    check(
        CodeKind::SectionOp,
        gathered.section_ops.iter().map(|s| owned(&s.bench, s.item.head().op.as_str())).collect(),
    );
    gathered.errors.extend(twice);
}

impl CodeKind {
    /// The words of the kind, nested in an error's words.
    fn phrase(self) -> Phrase {
        Phrase::new(match self {
            CodeKind::Bench => key!("registry-kind-bench"),
            CodeKind::Tool => key!("registry-kind-tool"),
            CodeKind::Command => key!("registry-kind-command"),
            CodeKind::Action => key!("registry-kind-action"),
            CodeKind::Card => key!("registry-kind-card"),
            CodeKind::Panel => key!("registry-kind-panel"),
            CodeKind::PathSwitch => key!("registry-kind-path-switch"),
            CodeKind::Section => key!("registry-kind-section"),
            CodeKind::SectionOp => key!("registry-kind-section-op"),
            CodeKind::Contract => key!("registry-kind-contract"),
        })
    }
}

impl Said for RegistryError {
    fn phrase(&self) -> Phrase {
        let text = |text: String| Arg::Text(text);
        let nested = |phrase: Phrase| Arg::Phrase(Box::new(phrase));
        match self {
            RegistryError::Refused { bench, refusal } => Phrase::new(key!("registry-bench-refused"))
                .with("bench", text(bench.to_string()))
                .with("why", nested(refusal.phrase())),
            RegistryError::BadSpec { tool, fault } => Phrase::new(key!("registry-bad-spec"))
                .with("tool", text(tool_code(tool)))
                .with("why", nested(fault.phrase())),
            RegistryError::Duplicate { what, code } => Phrase::new(key!("registry-duplicate"))
                .with("what", nested(what.phrase()))
                .with("code", text(code.clone())),
            RegistryError::ForeignId { bench, what, code } => Phrase::new(key!("registry-foreign-id"))
                .with("bench", text(bench.to_string()))
                .with("what", nested(what.phrase()))
                .with("code", text(code.clone())),
            RegistryError::TwoReopeners { kind: _, tools } => Phrase::new(key!("registry-two-reopeners"))
                .with("tools", text(tools.iter().map(tool_code).collect::<Vec<_>>().join(", "))),
            RegistryError::UnknownTool { command, tool } => Phrase::new(key!("registry-unknown-tool"))
                .with("command", text(format!("{}.{}", command.bench, command.command)))
                .with("tool", text(tool_code(tool))),
            RegistryError::MissingArticle { article, by: _ } => Phrase::new(key!("registry-missing-article")).with(
                "article",
                text(match article {
                    crate::ArticleRef::Builtin(id) => id.as_str().to_owned(),
                    crate::ArticleRef::Plugin(own) => own.path.to_string(),
                }),
            ),
            RegistryError::MissingWord { key } => {
                Phrase::new(key!("registry-missing-word")).with("key", text(key.text().to_owned()))
            }
            RegistryError::ActionOutsideArea { command, action } => Phrase::new(key!("registry-action-outside-area"))
                .with("command", text(format!("{}.{}", command.bench, command.command)))
                .with("action", text(action.to_string())),
            RegistryError::SectionOnCad { bench } => {
                Phrase::new(key!("registry-section-on-cad")).with("bench", text(bench.to_string()))
            }
            RegistryError::ContractOfNoTool { tool } => {
                Phrase::new(key!("registry-contract-of-no-tool")).with("tool", text(tool_code(tool)))
            }
            RegistryError::ContractGap { tool, gap } => Phrase::new(key!("registry-contract-gap"))
                .with("tool", text(tool_code(tool)))
                .with("why", nested(gap.phrase())),
            RegistryError::GrabOfNoTool { bench, tool } => Phrase::new(key!("registry-grab-of-no-tool"))
                .with("bench", text(bench.to_string()))
                .with("tool", text(tool_code(tool))),
            RegistryError::TwoGrabs { bench, by: _ } => {
                Phrase::new(key!("registry-two-grabs")).with("bench", text(bench.to_string()))
            }
            RegistryError::UnknownPress { command, press } => Phrase::new(key!("registry-unknown-press"))
                .with("command", text(format!("{}.{}", command.bench, command.command)))
                .with("key", text(press.as_str().to_owned())),
            RegistryError::DownstreamOfNoTool { tool, downstream } => {
                Phrase::new(key!("registry-downstream-of-no-tool"))
                    .with("tool", text(tool_code(tool)))
                    .with("downstream", text(tool_code(downstream)))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RegistryError::Refused { .. }
            | RegistryError::BadSpec { .. }
            | RegistryError::Duplicate { .. }
            | RegistryError::ForeignId { .. }
            | RegistryError::TwoReopeners { .. }
            | RegistryError::UnknownTool { .. }
            | RegistryError::MissingArticle { .. }
            | RegistryError::MissingWord { .. }
            | RegistryError::ActionOutsideArea { .. }
            | RegistryError::SectionOnCad { .. }
            | RegistryError::ContractOfNoTool { .. }
            | RegistryError::ContractGap { .. }
            | RegistryError::GrabOfNoTool { .. }
            | RegistryError::TwoGrabs { .. }
            | RegistryError::UnknownPress { .. }
            | RegistryError::DownstreamOfNoTool { .. } => Tone::Error,
        }
    }
}
