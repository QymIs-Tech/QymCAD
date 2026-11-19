//! The files of a bench: a later run of the program in the same home, a document saved and opened there again, a
//! file copied in and opened - a shipped example or a private sample.

use super::*;

impl Bench {
    /// A LATER RUN OF THE PROGRAM in the same home: another session, started at another second, holding a new part -
    /// what the next start of the program is after this one ended.
    pub(crate) fn next_run(&self) -> Bench {
        let start = Start { started: UnixSecs(2), jobs: self.jobs, workers: ThreadCount::new(WORKERS) };
        Bench::in_home(self.home.clone(), start)
    }

    /// The file at `path` opened in [`Bench::next_run`], its rebuild settled: a document a later start of the program
    /// reads back.
    pub(crate) fn opened_next_run(&self, path: PathBuf) -> Bench {
        let mut next = self.next_run();
        assert!(matches!(next.session.file(FileRequest::Open(path)), FileOutcome::Started(_)), "the open");
        next.settle();
        next
    }

    /// The document saved as `name` in the folder of the bench and opened in the next run ([`Bench::opened_next_run`]).
    pub(crate) fn reopened(&mut self, name: &str) -> Bench {
        let path = self.folder().join(name);
        assert!(matches!(self.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)), "the save");
        self.settle();
        self.opened_next_run(path)
    }

    /// The file at `source` copied into the folder of the bench as `name` and opened there, its rebuild settled: the
    /// file a check reads is never the one given.
    pub(crate) fn opened_copy(&mut self, source: &std::path::Path, name: &str) {
        let copy = self.folder().join(name);
        fs::copy(source, &copy).expect("a copy of the file");
        let opened = self.session.file(FileRequest::Open(copy));
        assert!(matches!(opened, FileOutcome::Started(_)), "{name} opens: {opened:?}");
        self.settle();
    }

    /// The shipped example `name` (`qymcad-compat/tests/fixtures`) opened in the bench ([`Bench::opened_copy`]).
    pub(crate) fn example_opened(&mut self, name: &str) {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures").join(name);
        self.opened_copy(&source, name);
    }

    /// The private sample `name` copied into the bench's folder and opened there, landed; `false` where this tree has
    /// it not.
    pub(crate) fn sample_opened(&mut self, name: &str) -> bool {
        let path = samples_folder().join(name);
        if !path.is_file() {
            return false;
        }
        self.opened_copy(&path, name);
        true
    }
}
