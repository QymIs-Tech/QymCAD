//! The screen grant: what a plugin registers inside its start, checked as it comes. The one job owned here: every
//! registration of a plugin is translated and checked once, here - its codes, its bench, its tool, its icons and
//! articles in its archive, and a tool whose product changes the document only from a plugin granted to change it -
//! and refused with the cause and the words, never dropped. What the registry checks of every workbench alike (the
//! words of every key in English, two tools reopening one kind) it checks when the plugin's workbench registers.

use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{ArticleRef, IconRef, Owned, ToolSpec, WorkbenchId};

use crate::Capability;
use crate::bindings::{wit, wit_ui, wit_uit};
use crate::state::{Calling, PluginState, Records, RegisteredTool};
use crate::wire::Scope;
use crate::{AnswerFault, HostTrap};

/// Whether the call running may register, and keeps what it registers.
enum Taking {
    /// It may, and what it registers is kept.
    Keep,
    /// It may; what it registers is the registry's already (an instance made afresh).
    Drop,
    /// It may not: start returned.
    TooLate,
}

/// A registration taken, or refused: boxed, a refusal is many times the size of nothing.
type Registered = Result<(), Box<wit_ui::RegisterRefusal>>;

/// Where a registration made for a workbench goes on: with the workbench it names, or with the answer already given.
enum BenchFor {
    /// The workbench named.
    Taken(WorkbenchId),
    /// The answer the registration gets without it.
    Answered(Registered),
}

impl PluginState {
    fn taking(&self) -> Taking {
        match self.calling {
            Calling::Start(Records::Kept) => Taking::Keep,
            Calling::Start(Records::Dropped) => Taking::Drop,
            Calling::Running(_) | Calling::Idle => Taking::TooLate,
        }
    }

    /// A refused registration: its cause for the plugin, its words for the plugin's row of the settings.
    fn register_refused(&mut self, cause: wit_ui::RegisterCause, phrase: Phrase) -> Registered {
        let refusal = wit_ui::RegisterRefusal { cause, phrase: self.scope().phrase_out(&phrase) };
        self.found.refused.push(Notice { tone: Tone::Refusal, phrase });
        Err(Box::new(refusal))
    }

    /// The check every registration starts with: start is running, and keeps what it registers.
    fn open_to(&mut self) -> Option<Registered> {
        match self.taking() {
            Taking::Keep => None,
            Taking::Drop => Some(Ok(())),
            Taking::TooLate => Some(
                self.register_refused(wit_ui::RegisterCause::TooLate, Phrase::new(key!("plugin-register-too-late"))),
            ),
        }
    }

    fn unreadable(&mut self, code: &str) -> Registered {
        self.register_refused(
            wit_ui::RegisterCause::BadCode(code.to_owned()),
            Phrase::new(key!("plugin-register-unreadable")).with("code", Arg::Text(code.to_owned())),
        )
    }

    fn duplicate(&mut self, code: &str) -> Registered {
        self.register_refused(
            wit_ui::RegisterCause::Duplicate(code.to_owned()),
            Phrase::new(key!("plugin-register-duplicate")).with("code", Arg::Text(code.to_owned())),
        )
    }

    fn unknown_bench(&mut self, code: &str) -> Registered {
        self.register_refused(
            wit_ui::RegisterCause::UnknownBench(code.to_owned()),
            Phrase::new(key!("plugin-register-unknown-bench")).with("code", Arg::Text(code.to_owned())),
        )
    }

    /// Whether the plugin registered the bench `code`.
    fn has_bench(&self, code: &str) -> bool {
        let id = self.scope().bench(code);
        self.found.benches.iter().any(|bench| Some(&bench.id) == id.as_ref())
    }

    /// The first icon or article of the plugin's archive a registration names and the archive lacks.
    fn missing_file(&mut self, icons: &[&IconRef], articles: &[&ArticleRef]) -> Option<Registered> {
        for icon in icons {
            if let IconRef::Plugin(own) = icon
                && !self.shelf.icons.contains(own.name.as_str())
            {
                let name = own.name.as_str().to_owned();
                return Some(self.register_refused(
                    wit_ui::RegisterCause::MissingIcon(name.clone()),
                    Phrase::new(key!("plugin-register-missing-icon")).with("icon", Arg::Text(name)),
                ));
            }
        }
        for article in articles {
            if let ArticleRef::Plugin(own) = article
                && !self.shelf.articles.contains(own.path.as_str())
            {
                let path = own.path.as_str().to_owned();
                return Some(self.register_refused(
                    wit_ui::RegisterCause::MissingArticle(path.clone()),
                    Phrase::new(key!("plugin-register-missing-article")).with("article", Arg::Text(path)),
                ));
            }
        }
        None
    }

    fn tool_checked(&mut self, spec: &wit_uit::ToolSpec, tool: ToolSpec) -> Registered {
        if !self.has_bench(&spec.id.bench) {
            return self.unknown_bench(&spec.id.bench);
        }
        if self.found.tools.iter().any(|known| known.spec.id == tool.id) {
            return self.duplicate(&spec.id.tool);
        }
        if tool.product.operates() && !self.shelf.linked.contains(&Capability::DocOps) {
            return self.register_refused(
                wit_ui::RegisterCause::NeedsDocumentWrite(spec.id.clone()),
                Phrase::new(key!("plugin-register-needs-write")).with("tool", Arg::Text(spec.id.tool.clone())),
            );
        }
        let mut icons = vec![&tool.head.icon];
        icons.extend(tool.modes.iter().flat_map(|mode| mode.choices.iter().filter_map(|choice| choice.icon.as_ref())));
        icons.extend(tool.presses.iter().filter_map(|press| press.icon.as_ref()));
        if let Some(refused) = self.missing_file(&icons, &[&tool.head.help]) {
            return refused;
        }
        self.found.tools.push(RegisteredTool { spec: tool, wit: spec.id.clone() });
        Ok(())
    }

    fn bench_taken(&mut self, bench: &wit_uit::BenchDecl) -> Registered {
        if let Some(answer) = self.open_to() {
            return answer;
        }
        let Some(decl) = self.scope().bench_decl(bench) else { return self.unreadable(&bench.id) };
        if self.found.benches.iter().any(|known| known.id == decl.id) {
            return self.duplicate(&bench.id);
        }
        if let Some(refused) = self.missing_file(&[&decl.head.icon], &[]) {
            return refused;
        }
        self.found.benches.push(decl);
        Ok(())
    }

    fn command_taken(&mut self, row: &wit_uit::CommandRow) -> Registered {
        if let Some(answer) = self.open_to() {
            return answer;
        }
        if !self.has_bench(&row.bench) {
            return self.unknown_bench(&row.bench);
        }
        let Some(command) = self.scope().command_row(row) else { return self.unreadable(&row.id) };
        if self.found.commands.iter().any(|known| known.id == command.id) {
            return self.duplicate(&row.id);
        }
        if let qymcad_tool::Runs::Tool(run) = &command.runs
            && !self.found.tools.iter().any(|tool| tool.spec.id == run.tool)
            && let wit_uit::Runs::Tool(wit_run) = &row.runs
        {
            let tool = wit_run.tool.clone();
            return self.register_refused(
                wit_ui::RegisterCause::UnknownTool(tool.clone()),
                Phrase::new(key!("plugin-register-unknown-tool")).with("tool", Arg::Text(tool.tool)),
            );
        }
        if let Some(refused) = self.missing_file(&[&command.icon], &[&command.help]) {
            return refused;
        }
        self.found.commands.push(command);
        Ok(())
    }

    fn tool_taken(&mut self, spec: &wit_uit::ToolSpec) -> Registered {
        if let Some(answer) = self.open_to() {
            return answer;
        }
        let Some(tool) = self.scope().tool_spec(spec) else { return self.unreadable(&spec.id.tool) };
        self.tool_checked(spec, tool)
    }

    /// The workbench `code` names for a panel or a card, or the answer already given: registering closed, a workbench
    /// unknown, a code unreadable.
    fn bench_for(&mut self, code: &str) -> BenchFor {
        if let Some(answer) = self.open_to() {
            return BenchFor::Answered(answer);
        }
        if !self.has_bench(code) {
            return BenchFor::Answered(self.unknown_bench(code));
        }
        match self.scope().bench(code) {
            Some(bench) => BenchFor::Taken(bench),
            None => BenchFor::Answered(self.unreadable(code)),
        }
    }

    fn panel_taken(&mut self, panel: &wit_uit::PanelSpec) -> Registered {
        let bench = match self.bench_for(&panel.bench) {
            BenchFor::Taken(bench) => bench,
            BenchFor::Answered(answer) => return answer,
        };
        let Some(item) = self.scope().panel_spec(panel) else { return self.unreadable(&panel.key) };
        if self.found.panels.iter().any(|known| known.bench == bench && known.item.key == item.key) {
            return self.duplicate(&panel.key);
        }
        self.found.panels.push(Owned { bench, item });
        Ok(())
    }

    fn card_taken(&mut self, card: &wit_uit::CardSpec) -> Registered {
        let bench = match self.bench_for(&card.bench) {
            BenchFor::Taken(bench) => bench,
            BenchFor::Answered(answer) => return answer,
        };
        let Some(item) = Scope::card_spec(card) else { return self.unreadable(&card.key) };
        if self.found.cards.iter().any(|known| known.bench == bench && known.item.key == item.key) {
            return self.duplicate(&card.key);
        }
        self.found.cards.push(Owned { bench, item });
        Ok(())
    }

    fn contract_taken(&mut self, contract: &wit_uit::ToolContract) -> Registered {
        if let Some(answer) = self.open_to() {
            return answer;
        }
        self.register_refused(
            wit_ui::RegisterCause::NotCarried,
            Phrase::new(key!("plugin-register-contract-not-carried"))
                .with("tool", Arg::Text(contract.tool.tool.clone())),
        )
    }
}

impl wit_ui::Host for PluginState {
    fn add_bench(&mut self, bench: wit_uit::BenchDecl) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.bench_taken(&bench).map_err(|refusal| *refusal))
    }

    fn add_command(&mut self, row: wit_uit::CommandRow) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.command_taken(&row).map_err(|refusal| *refusal))
    }

    fn add_tool(&mut self, spec: wit_uit::ToolSpec) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.tool_taken(&spec).map_err(|refusal| *refusal))
    }

    fn add_panel(&mut self, panel: wit_uit::PanelSpec) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.panel_taken(&panel).map_err(|refusal| *refusal))
    }

    fn add_card(&mut self, card: wit_uit::CardSpec) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.card_taken(&card).map_err(|refusal| *refusal))
    }

    fn add_contract(
        &mut self,
        contract: wit_uit::ToolContract,
    ) -> wasmtime::Result<Result<(), wit_ui::RegisterRefusal>> {
        Ok(self.contract_taken(&contract).map_err(|refusal| *refusal))
    }

    fn say(&mut self, notice: wit::Notice) -> wasmtime::Result<()> {
        let notice = self.scope().notice(&notice).ok_or(HostTrap { what: AnswerFault::Phrase })?;
        self.said.push(notice);
        Ok(())
    }
}
