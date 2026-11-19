//! The private samples against the released tables of them, where both are on the machine.

use super::*;

#[test]
fn the_sketches_of_the_samples_solve_as_released() {
    let Ok(tables) = std::env::var("QYMCAD_SKETCH_TABLES") else {
        eprintln!("PASSED OVER: no folder of the released tables of the samples (QYMCAD_SKETCH_TABLES)");
        return;
    };
    // every table of the folder against the sample it names: its path under the samples, `~` for each `/`
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/samples");
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let mut failures = Vec::new();
    let mut tables: Vec<PathBuf> = std::fs::read_dir(&tables)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    tables.sort();
    for table_path in tables {
        let Some(stem) = table_path.file_stem().map(|s| s.to_string_lossy().replace('~', "/")) else { continue };
        let sample = root.join(format!("{stem}.qcad"));
        if !sample.exists() {
            eprintln!("PASSED OVER: no sample {stem} in this tree");
            continue;
        }
        let table = std::fs::read_to_string(&table_path).expect("the released table");
        failures.extend(compared(&sample, &table, &pool));
    }
    assert!(failures.is_empty(), "{} facts part from the released program:\n{}", failures.len(), said(&failures));
}
