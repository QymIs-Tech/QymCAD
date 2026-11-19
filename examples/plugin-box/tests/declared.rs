//! The example's declaration, as its `start` registers it, against what its folder ships: every key of its own
//! catalogue it names has an English entry, every article of its own it names is in its help, every tool sits on
//! the bench that declares it, and every command taking a tool takes one the plugin has.

use std::collections::BTreeSet;
use std::path::Path;

use qymcad_plugin_sdk::wit::qymcad::plugin::types::MessageKey;
use qymcad_plugin_sdk::wit::qymcad::plugin::ui_types::{ArticleRef, FieldSpec, Runs, ToolRef};

/// The keys of the plugin's English words.
fn english_keys() -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n/en.ftl");
    let words = std::fs::read_to_string(path).expect("the English words are read");
    words.lines().filter_map(|line| line.split_once(" = ").map(|(key, _)| key.trim().to_owned())).collect()
}

/// The key, when it is one of the plugin's own catalogue.
fn own_key(key: &MessageKey) -> Option<String> {
    match key {
        MessageKey::Own(key) => Some(key.clone()),
        MessageKey::Builtin(_) => None,
    }
}

/// The article, when it is one of the plugin's own help.
fn own_article(article: &ArticleRef) -> Option<String> {
    match article {
        ArticleRef::Own(code) => Some(code.clone()),
        ArticleRef::Builtin(_) => None,
    }
}

/// A tool reference as one text, to be kept in a set.
fn named(tool: &ToolRef) -> String {
    format!("{}/{}", tool.bench, tool.tool)
}

#[test]
fn every_name_the_declaration_uses_is_shipped_and_registered() {
    let benches = qymcad_plugin_box::declared();
    assert!(!benches.is_empty(), "the plugin declares a workbench");
    let mut keys = Vec::new();
    let mut articles = Vec::new();
    let mut tools = BTreeSet::new();
    let mut failures = Vec::new();
    for bench in &benches {
        keys.push(bench.decl.name.clone());
        articles.push(bench.decl.help.clone());
        for tool in &bench.tools {
            let spec = tool.spec();
            if spec.id.bench != bench.decl.id {
                failures.push(format!("tool {} sits on the bench {}", named(&spec.id), bench.decl.id));
            }
            tools.insert(named(&spec.id));
            keys.push(spec.head.name.clone());
            articles.push(spec.head.help.clone());
            keys.extend(spec.fields.iter().map(|field: &FieldSpec| field.caption.clone()));
        }
    }
    for bench in &benches {
        for row in &bench.commands {
            keys.push(row.name.clone());
            keys.push(row.hint.clone());
            articles.push(row.help.clone());
            if let Runs::Tool(run) = &row.runs
                && !tools.contains(&named(&run.tool))
            {
                failures.push(format!("command {} takes the tool {}, which no bench has", row.id, named(&run.tool)));
            }
        }
    }
    let english = english_keys();
    for key in keys.iter().filter_map(own_key).filter(|key| !english.contains(key)) {
        failures.push(format!("key {key} has no English entry"));
    }
    let help = Path::new(env!("CARGO_MANIFEST_DIR")).join("help/en");
    for article in articles.iter().filter_map(own_article) {
        if !help.join(format!("{article}.md")).is_file() {
            failures.push(format!("article {article} is not in the help"));
        }
    }
    assert!(failures.is_empty(), "the declaration names what is not there: {failures:#?}");
}
