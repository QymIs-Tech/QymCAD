//! Every source rule over the whole tree, one test each. A red test prints the count of breaches per crate,
//! most first, then every breach as `file:line: what`.

use std::path::{Path, PathBuf};

use qymcad_rules::{
    BuildWatchesItsInputs, CatalogueKeys, DependencyTable, FileLength, LAYER_TABLE, MintSites, NamedParameters,
    NoColourAsANumber, NoPanics, NoRootedWalk, NoRussianLiterals, NoTestHooks, NoTuples, NoWorkDocuments,
    OneDeclaration, OneDoorForChecks, OneThreadBudget, OwnTools, PhraseArguments, Rule, SourceTree, UnsafeInItsPlace,
    run,
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("the workspace root exists")
}

fn holds(rule: &dyn Rule) {
    let tree = SourceTree::load(&workspace_root()).expect("the source tree reads");
    let findings = run(rule, &tree);
    assert!(findings.is_clean(), "{findings}");
}

#[test]
fn no_tuple_type_is_written_anywhere() {
    holds(&NoTuples);
}

#[test]
fn parameters_are_named_few_and_never_a_public_bool() {
    holds(&NamedParameters);
}

#[test]
fn product_code_never_panics() {
    holds(&NoPanics);
}

#[test]
fn only_the_thread_budget_starts_threads() {
    holds(&OneThreadBudget);
}

#[test]
fn every_crate_depends_on_lower_layers_only() {
    holds(&DependencyTable);
}

#[test]
fn no_source_file_is_longer_than_800_lines() {
    holds(&FileLength);
}

#[test]
fn product_code_carries_no_test_hooks() {
    holds(&NoTestHooks);
}

#[test]
fn every_named_key_is_in_the_english_catalogue() {
    holds(&CatalogueKeys);
}

#[test]
fn unsafe_lives_only_in_the_kernel_bridge_and_says_why() {
    holds(&UnsafeInItsPlace);
}

#[test]
fn every_phrase_passes_the_placeholders_its_english_entry_names() {
    holds(&PhraseArguments);
}

#[test]
fn every_folder_baked_in_and_the_release_tag_rebuild_their_crate_when_they_change() {
    holds(&BuildWatchesItsInputs);
}

#[test]
fn no_colour_of_the_interface_is_written_as_a_number() {
    holds(&NoColourAsANumber);
}

#[test]
fn no_workbench_holds_a_word_or_an_id_of_another() {
    holds(&OwnTools);
}

#[test]
fn the_checks_reach_the_program_through_its_door_alone() {
    holds(&OneDoorForChecks);
}

#[test]
fn the_walk_reads_the_checks_it_judges() {
    let tree = SourceTree::load(&workspace_root()).expect("the source tree reads");
    let checks = OneDoorForChecks::checks_met(&tree);
    assert!(checks > 50, "the walk met {checks} files of checks");
}

#[test]
fn no_check_walks_only_the_src_of_its_own_crate() {
    holds(&NoRootedWalk);
}

#[test]
fn a_package_two_crates_declare_comes_from_the_workspace() {
    holds(&OneDeclaration);
}

#[test]
fn no_source_names_a_document_of_work() {
    holds(&NoWorkDocuments);
}

#[test]
fn working_code_holds_no_russian_literal() {
    holds(&NoRussianLiterals);
}

#[test]
fn the_walk_of_the_rules_meets_every_crate_of_the_layer_table() {
    let tree = SourceTree::load(&workspace_root()).expect("the source tree reads");
    let mut missing: Vec<String> = Vec::new();
    for row in &LAYER_TABLE {
        if !tree.files().iter().any(|file| file.crate_name() == row.name) {
            missing.push(format!("{}: no source file read", row.name));
        }
        if !tree.manifests().iter().any(|manifest| manifest.package() == row.name) {
            missing.push(format!("{}: no manifest read", row.name));
        }
    }
    assert!(missing.is_empty(), "the walk is narrower than the tree:\n{}", missing.join("\n"));
}

#[test]
fn names_are_filed_only_in_the_places_that_name_by_recipe() {
    holds(&MintSites);
}
#[test]
fn the_walk_meets_every_call_that_files_a_name() {
    let seen = MintSites::calls_met(&SourceTree::load(&workspace_root()).expect("the source tree reads"));
    assert!(seen >= 15, "the walk met {seen} calls that file a name, fewer than the 15 the tree holds");
}
