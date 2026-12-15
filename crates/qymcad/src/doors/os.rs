//! THE SYSTEM, as the program asks it: a file or a page opened by its own program, a path chosen in the system's file
//! chooser, a message box for what must be said when no window is there to say it. The [`qymcad_home::Os`] door over
//! the system's own calls; the checks give the program a recording stand-in instead.
//!
//! The chooser runs on a service thread of its own and answers through a channel, so the window keeps drawing while it
//! is open (the shell holds the person's input meanwhile).

use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, PoisonError};

use qymcad_home::{Chooser, Chosen, FileAsk, Os, OsTarget, Platform, Refusal, command_for, start_on_system};
use qymcad_phrase::{Notice, Tone, key};
use qymcad_threads::{ServiceHandle, ServiceName, service};
use qymcad_words::Words;

/// The system's own calls.
pub(crate) struct SystemOs {
    /// The words the filters of a chooser and a message box are said in; they follow the language of the program.
    words: Mutex<Words>,
    /// The choosers open now; a finished one is let go at the next question.
    open: Mutex<Vec<ServiceHandle>>,
}

impl SystemOs {
    /// The system, speaking `words`.
    pub(crate) fn new(words: Words) -> SystemOs {
        SystemOs { words: Mutex::new(words), open: Mutex::new(Vec::new()) }
    }

    /// The words change with the language of the program.
    pub(crate) fn speak(&self, words: Words) {
        *self.words.lock().unwrap_or_else(PoisonError::into_inner) = words;
    }

    /// SAY `message` IN THE SYSTEM'S OWN BOX, and wait until the person closes it or `ended` says the run must end (a
    /// signal of the system asked it): the box is shown by a service thread, and a box nobody can see - a start under
    /// a check, a session ending - never holds the process past the signal. Reported behaviour: the box of a failed
    /// start stayed on the screen and the process ignored SIGTERM.
    pub(crate) fn tell_until(&self, message: &Notice, ended: &dyn Fn() -> bool) {
        let words = self.words();
        let level = level_of(message.tone);
        let title = words.say_key(key!("app-name"));
        let text = words.say(&message.phrase);
        let (answer, answered) = mpsc::channel();
        let shown = service(ServiceName::new("start-message"), move |_stop| {
            let dialog = rfd::AsyncMessageDialog::new()
                .set_level(level)
                .set_title(title)
                .set_description(text)
                .set_buttons(rfd::MessageButtons::Ok);
            let _closed = pollster::block_on(dialog.show());
            let _sent = answer.send(());
        });
        let Ok(_shown) = shown else { return };
        while answered.recv_timeout(SIGNAL_LOOK) == Err(mpsc::RecvTimeoutError::Timeout) {
            if ended() {
                return;
            }
        }
    }

    fn words(&self) -> Words {
        self.words.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Os for SystemOs {
    fn open(&self, target: &OsTarget) -> Result<(), Refusal> {
        start_on_system(&command_for(target, Platform::current()))
    }

    fn choose(&self, ask: FileAsk) -> Receiver<Chosen> {
        let (answer, answered) = mpsc::channel();
        let words = self.words();
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(folder) = &ask.folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = &ask.file_name {
            dialog = dialog.set_file_name(name);
        }
        for filter in &ask.filters {
            dialog = dialog.add_filter(words.say(&filter.name), &filter.extensions);
        }
        let chooser = ask.chooser;
        let started = service(ServiceName::new("file-chooser"), move |_stop| {
            let chosen = pollster::block_on(async {
                match chooser {
                    Chooser::Open => dialog.pick_file().await,
                    Chooser::Save => dialog.save_file().await,
                    Chooser::Folder => dialog.pick_folder().await,
                }
            });
            let chosen = chosen.map_or(Chosen::Nothing, |handle| Chosen::Path(handle.path().to_path_buf()));
            // The window may have stopped asking; nothing waits for the answer then.
            let _sent = answer.send(chosen);
        });
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.retain(|handle| !handle.ended());
        if let Ok(handle) = started {
            open.push(handle);
        }
        // A chooser that could not start answers nothing: the sender is gone and the receiver says so at once.
        answered
    }

    fn tell(&self, message: Notice) {
        let words = self.words();
        let level = level_of(message.tone);
        let _shown = rfd::MessageDialog::new()
            .set_level(level)
            .set_title(words.say_key(key!("app-name")))
            .set_description(words.say(&message.phrase))
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

/// How often the wait on the box of a failed start looks whether a signal asked the end: below what a person notices
/// after `kill`, as the window's own watch of the signals.
const SIGNAL_LOOK: std::time::Duration = std::time::Duration::from_millis(200);

/// The level of the system's box a tone is shown at.
fn level_of(tone: Tone) -> rfd::MessageLevel {
    match tone {
        Tone::Info | Tone::Done => rfd::MessageLevel::Info,
        Tone::Warning | Tone::Refusal => rfd::MessageLevel::Warning,
        Tone::Error => rfd::MessageLevel::Error,
    }
}
