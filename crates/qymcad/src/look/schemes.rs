//! THE EDITS OF THE COLOUR SCHEMES carried out: a scheme chosen, a copy of one made the person's own, an own scheme
//! edited live, written to its file, renamed or deleted. The page that asks is [`qymcad_ui::scheme_page`]; the shelf
//! of the person's schemes and the scheme in force are the look's.

use qymcad_home::{Home, ResourceId};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_scheme::{Palette, SchemeProblem};
use qymcad_ui::SchemeEdit;
use qymcad_words::Words;

use super::Looks;

/// What an edit of the schemes came to: the scheme the settings are to name now, when it changed, and the words for
/// the person, when there are any.
pub(crate) struct SchemeEdited {
    /// The scheme to choose in the settings.
    pub(crate) choose: Option<ResourceId>,
    /// What the person is told.
    pub(crate) said: Option<Notice>,
}

impl SchemeEdited {
    fn chose(id: ResourceId) -> SchemeEdited {
        SchemeEdited { choose: Some(id), said: None }
    }

    fn told(notice: Notice) -> SchemeEdited {
        SchemeEdited { choose: None, said: Some(notice) }
    }

    fn quiet() -> SchemeEdited {
        SchemeEdited { choose: None, said: None }
    }
}

/// Words saying an edit of the schemes was done.
fn info(phrase: Phrase) -> Notice {
    Notice { tone: Tone::Done, phrase }
}

impl Looks {
    /// Every scheme in the order of the page: the built-in ones, then the person's.
    pub(crate) fn schemes(&self) -> Vec<&Palette> {
        self.built_in.iter().chain(self.schemes.items.iter().map(|shelved| &shelved.item)).collect()
    }

    /// CARRY OUT AN EDIT of the schemes. A colour, the brightness, the painting of the interface, the shading change
    /// the scheme in force at once - a draft until it is written - so the window, the view and the icons repaint with
    /// it.
    pub(crate) fn edit_scheme(&mut self, home: &Home, edit: SchemeEdit, words: &Words) -> SchemeEdited {
        let draft = match edit {
            SchemeEdit::Choose(id) => return SchemeEdited::chose(id),
            SchemeEdit::Duplicate => return self.duplicate(home, words),
            SchemeEdit::Delete => return self.delete(home, words),
            SchemeEdit::Save => return self.save(home),
            SchemeEdit::Rename(name) => return self.rename(home, &name),
            SchemeEdit::Brightness(brightness) => self.palette.set_brightness(brightness),
            SchemeEdit::Interface(interface) => self.palette.set_interface(interface),
            SchemeEdit::Shading(shading) => self.palette.set_shading(shading),
            SchemeEdit::Colour(colour) => self.palette.set_colour(colour.role, colour.colour),
        };
        match draft {
            Ok(()) => {
                self.paint_icons();
                SchemeEdited::quiet()
            }
            Err(problem) => SchemeEdited::told(Notice::of(&problem)),
        }
    }

    /// A copy of the scheme in force, named "<name> (copy)" or "(copy 2)", 3... past a name taken, written to the
    /// person's folder and chosen.
    fn duplicate(&mut self, home: &Home, words: &Words) -> SchemeEdited {
        let was = words.name(&self.palette.display_name());
        let schemes = self.schemes();
        let taken = self.taken_ids(None);
        let names: Vec<String> = schemes.iter().map(|scheme| words.name(&scheme.display_name())).collect();
        let first = words.say(&Phrase::new(key!("scheme-copy-of")).with("name", Arg::Text(was.clone())));
        let numbered = (2_u32..).map(|n| {
            words.say(
                &Phrase::new(key!("scheme-copy-of-n"))
                    .with("name", Arg::Text(was.clone()))
                    .with("n", Arg::Text(n.to_string())),
            )
        });
        let Some(name) = std::iter::once(first).chain(numbered).find(|name| !names.contains(name)) else {
            return SchemeEdited::told(Notice::of(&SchemeProblem::NoFreeId));
        };
        let copy = match self.palette.copy(&taken, &name) {
            Ok(copy) => copy,
            Err(problem) => return SchemeEdited::told(Notice::of(&problem)),
        };
        match self.shelve(home, copy) {
            Ok(id) => {
                let path = self.path_of(&id);
                let said =
                    Phrase::new(key!("scheme-created")).with("name", Arg::Text(name)).with("path", Arg::Text(path));
                SchemeEdited { choose: Some(id), said: Some(info(said)) }
            }
            Err(notice) => SchemeEdited::told(notice),
        }
    }

    /// The person's scheme in force deleted from the disk and the shelf, the dark one chosen.
    fn delete(&mut self, home: &Home, words: &Words) -> SchemeEdited {
        let Some(id) = ResourceId::new(self.palette.id()) else { return SchemeEdited::quiet() };
        let name = words.name(&self.palette.display_name());
        match self.schemes.remove(home, &id) {
            Ok(()) => SchemeEdited {
                choose: ResourceId::new(qymcad_scheme::dark().id()),
                said: Some(info(Phrase::new(key!("scheme-deleted")).with("name", Arg::Text(name)))),
            },
            Err(refusal) => SchemeEdited::told(Notice::of(&refusal)),
        }
    }

    /// The person's scheme in force renamed, its file moved along with the title, as released: written under the id
    /// the new name makes, the file of the old one removed, the scheme chosen under its new id.
    fn rename(&mut self, home: &Home, name: &str) -> SchemeEdited {
        let was = ResourceId::new(self.palette.id());
        let mut renamed = self.palette.clone();
        if let Err(problem) = renamed.rename(name, &self.taken_ids(was.as_ref())) {
            return SchemeEdited::told(Notice::of(&problem));
        }
        if ResourceId::new(renamed.id()) == was {
            self.palette = renamed;
            return self.save(home);
        }
        // the scheme in force takes the new name only once its file is written under it
        match self.shelve(home, renamed.clone()) {
            Ok(id) => {
                self.palette = renamed;
                let gone = was.map_or(Ok(()), |old| self.schemes.remove(home, &old));
                let said = gone.err().map(|refusal| Notice::of(&refusal));
                SchemeEdited { choose: Some(id), said }
            }
            Err(notice) => SchemeEdited::told(notice),
        }
    }

    /// The ids every scheme holds, built-in and the person's, but `except`: the ids a new name of a scheme must not
    /// take.
    fn taken_ids(&self, except: Option<&ResourceId>) -> Vec<ResourceId> {
        self.schemes()
            .iter()
            .filter_map(|scheme| ResourceId::new(scheme.id()))
            .filter(|id| Some(id) != except)
            .collect()
    }

    /// The draft of the person's scheme in force written to its file.
    fn save(&mut self, home: &Home) -> SchemeEdited {
        match self.shelve(home, self.palette.clone()) {
            Ok(id) => {
                let path = self.path_of(&id);
                SchemeEdited::told(info(Phrase::new(key!("scheme-saved")).with("path", Arg::Text(path))))
            }
            Err(notice) => SchemeEdited::told(notice),
        }
    }

    /// A scheme written to the person's folder and put on the shelf.
    fn shelve(&mut self, home: &Home, scheme: Palette) -> Result<ResourceId, Notice> {
        let bytes = scheme.to_file().map_err(|refusal| Notice::of(&refusal))?;
        self.schemes.save(home, scheme, bytes).map_err(|refusal| Notice::of(&refusal))
    }

    /// Where the person's scheme `id` is written, as words.
    fn path_of(&self, id: &ResourceId) -> String {
        self.schemes
            .get(id)
            .and_then(|shelved| shelved.source.path())
            .map(|path| path.display().to_string())
            .unwrap_or_default()
    }
}
