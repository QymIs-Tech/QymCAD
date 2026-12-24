//! A MODE OF THE TOOL IN HAND CHOSEN as a person chooses it: the drop-down list of the group opened where it stands -
//! on the bar, in a row of the box, in the place of the caption of a row (the sign "R" / "\u{d8}" of a round size) -
//! and the choice pressed in it. The one job owned here: setting a mode group through the screen.

use qymcad_phrase::{Key, Phrase, key};
use qymcad_tool::{BoxCell, BoxOption, ModeIs, ModeKey, SwitchIs};

use crate::driver::doors::{Beside, on_line_after};
use crate::{Driver, DriverError};

/// A choice made in a drop-down list: the words the list shows now and the words of the choice.
#[derive(Clone, Copy, Debug)]
pub struct ListChoice<'a> {
    /// What the list shows.
    pub showing: &'a str,
    /// The choice pressed in it.
    pub choice: &'a str,
}

/// A choice made in a drop-down list, by the keys of the words: what the list shows now and the choice.
#[derive(Clone, Copy, Debug)]
pub struct KeyChoice {
    /// What the list shows.
    pub showing: Key,
    /// The choice pressed in it.
    pub choice: Key,
}

/// Whether a mode or a switch was set where it stands now, or is not on screen yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached {
    /// It stood on screen and is set.
    Set,
    /// It is not on screen yet (a group shown once a point is picked, the popup a pick brings up): nothing was pressed.
    NotShown,
}

/// What the group of a mode shows now and what is asked of it.
struct GroupNow {
    /// The words of the choice asked.
    asked: Phrase,
    /// The words of the choice in force.
    shown: Phrase,
}

impl Driver {
    /// CHOOSE A MODE of the tool in hand where its group stands: the drop-down list of the group opened and the choice
    /// pressed in it, the choice in force too, as a person chooses it again (a way of drawing chosen again lets go of
    /// the points clicked before).
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the group, its list or the choice is not on screen.
    pub fn set_mode(&mut self, mode: &ModeIs) -> Result<(), DriverError> {
        let now = self.group_now(mode).ok_or_else(|| DriverError::NoSuchWords { words: format!("{mode:?}") })?;
        self.open_section_holding(|cell| matches!(cell, BoxCell::Option(BoxOption::Mode(key)) if *key == mode.group))?;
        let asked = self.harness().say(&now.asked);
        let shown = self.harness().say(&now.shown);
        let list =
            self.list_of(&mode.group, &shown).ok_or_else(|| DriverError::NoSuchWords { words: shown.clone() })?;
        self.choose_at(list, &asked)
    }

    /// Where the list of the group `group`, showing `shown`, stands: the one on the line of the caption of its row,
    /// where the box has a row of the group's own - two rows of a box show choices of the same words (the ways in and
    /// out of a contour) - else the one that shows the words ([`Driver::list_showing`]).
    fn list_of(&self, group: &ModeKey, shown: &str) -> Option<egui::Rect> {
        let caption = self.harness().held(|tool| {
            let rows = tool.spec.layout.sections.iter().flat_map(|section| &section.rows);
            let mut own = rows.filter(|row| {
                row.cells.iter().any(|cell| matches!(cell, BoxCell::Option(BoxOption::Mode(key)) if key == group))
            });
            own.next().and_then(|row| row.caption.clone())
        });
        let line = caption.flatten().and_then(|caption| {
            let said = self.harness().say(&Phrase::of_key(caption));
            self.caption(&said)?.bounds
        });
        let beside = line.and_then(|line| {
            self.lists_showing(shown).into_iter().find(|rect| on_line_after(Beside { rect: *rect, label: line }))
        });
        beside.or_else(|| self.list_showing(shown))
    }

    /// CHOOSE A MODE IF IT STANDS ON SCREEN ([`Driver::set_mode`]), as a person sets what is in sight and leaves the
    /// rest for when the picks bring it up: a group the tool does not show now, or whose list is not on screen,
    /// is [`Reached::NotShown`] and nothing is pressed.
    ///
    /// # Errors
    /// What choosing it answers, but that it is not on screen.
    pub fn set_mode_if_shown(&mut self, mode: &ModeIs) -> Result<Reached, DriverError> {
        if self.mode_shown(&mode.group) != Some(true) {
            return Ok(Reached::NotShown);
        }
        let Some(now) = self.group_now(mode) else { return Ok(Reached::NotShown) };
        // the group stands on screen by its list, showing the choice in force
        let shown = self.harness().say(&now.shown);
        if self.list_of(&mode.group, &shown).is_none() {
            return Ok(Reached::NotShown);
        }
        self.set_mode(mode).map(|()| Reached::Set)
    }

    /// Whether the tool in hand shows the mode group `group` now; `None` with nothing in hand or no such group.
    #[must_use]
    pub fn mode_shown(&self, group: &ModeKey) -> Option<bool> {
        self.harness().held(|tool| tool.spec.mode(group).map(|mode| mode.shown.holds(tool.state))).flatten()
    }

    /// SET A SWITCH IF IT STANDS ON SCREEN ([`Driver::set_switch`]): a switch not on screen yet (in the popup a pick
    /// brings up) is [`Reached::NotShown`] and nothing is pressed.
    ///
    /// # Errors
    /// What setting it answers, but that it is not on screen.
    pub fn set_switch_if_shown(&mut self, switch: &SwitchIs) -> Result<Reached, DriverError> {
        match self.set_switch(switch) {
            Err(DriverError::NoSuchWords { .. }) => Ok(Reached::NotShown),
            done => done.map(|()| Reached::Set),
        }
    }

    /// THE CHOICE OF THE GROUP `group` of the tool in hand whose words hold `words`, the first of them, as a person
    /// reads the list; `None` with no tool in hand or no such words in it.
    #[must_use]
    pub fn mode_named(&self, group: &ModeKey, words: &str) -> Option<ModeIs> {
        let listed = self.harness().held(|tool| {
            let spec = tool.spec.modes.iter().find(|one| one.key == *group)?;
            let mut keys = tool.derived.choices_of(spec).into_iter().map(|one| one.key);
            keys.find(|key| tool.choice_word(spec, key).is_some_and(|word| self.harness().say(&word).contains(words)))
        });
        Some(ModeIs { group: group.clone(), choice: listed.flatten()? })
    }

    /// What the group of `mode` shows now in the tool in hand: `None` with no tool in hand or no such group or choice.
    fn group_now(&self, mode: &ModeIs) -> Option<GroupNow> {
        self.harness()
            .held(|tool| {
                let group = tool.spec.modes.iter().find(|group| group.key == mode.group)?;
                let chosen = tool.chosen(group);
                Some(GroupNow {
                    asked: tool.choice_word(group, &mode.choice)?,
                    shown: tool.choice_word(group, chosen)?,
                })
            })
            .flatten()
    }

    /// CHOOSE A CHOICE IN A DROP-DOWN LIST: the list showing `asked.showing` opened and `asked.choice` pressed among
    /// what its popup adds, found by the search of a long list (a command of the ribbon of the same words aside) -
    /// the one the list shows too, as a person chooses it again. The list is never left open: with no such choice it
    /// is closed again before the error, and a choice it does not take (dimmed) leaves it open, so it is closed by
    /// the list again - an open list takes the next click in the window to close itself, and the click meant for the
    /// view or a button of the next step is lost.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no list shows the one or its popup holds no other.
    pub fn choose_in_list(&mut self, asked: ListChoice<'_>) -> Result<(), DriverError> {
        let list = self
            .list_showing(asked.showing)
            .ok_or_else(|| DriverError::NoSuchWords { words: asked.showing.to_owned() })?;
        self.choose_at(list, asked.choice)
    }

    /// CHOOSE A CHOICE IN A DROP-DOWN LIST by the keys of its words ([`Driver::choose_in_list`]).
    ///
    /// # Errors
    /// As [`Driver::choose_in_list`].
    pub fn choose_key(&mut self, asked: KeyChoice) -> Result<(), DriverError> {
        let showing = self.say(asked.showing);
        let choice = self.say(asked.choice);
        self.choose_in_list(ListChoice { showing: &showing, choice: &choice })
    }

    /// The list standing at `list` opened and `choice` pressed in it, as [`Driver::choose_in_list`] tells.
    fn choose_at(&mut self, list: egui::Rect, choice: &str) -> Result<(), DriverError> {
        let beside: Vec<_> = self.widgets(choice).into_iter().map(|node| node.bounds).collect();
        let mut popup = self.popup_opened(list.center())?;
        let search = self.harness().say(&Phrase::new(key!("opt-choices-search")));
        if popup.iter().any(|node| node.label.as_deref() == Some(search.as_str())) {
            // a long list holds the keyboard in its search: a choice past its lower edge is brought up by its words
            self.type_text(choice)?;
            popup.extend(self.widgets(choice).into_iter().filter(|node| !beside.contains(&node.bounds)));
        }
        let item = self.widgets(choice).into_iter().filter(|node| popup.contains(node)).find_map(|node| node.bounds);
        let Some(item) = item else {
            self.click(list.center())?;
            return Err(DriverError::NoSuchWords { words: choice.to_owned() });
        };
        self.click(item.center())?;
        // the choice still standing where it was pressed is an open list; another widget that came up while the list was
        // open (a row of the tree, a word of the plate) says nothing of it, and a click for it would open the list again
        if self.widgets(choice).iter().any(|node| node.label.is_some() && node.bounds == Some(item)) {
            self.click(list.center())?;
        }
        Ok(())
    }

    /// OPEN THE DROP-DOWN LIST SHOWING `showing` ([`Driver::list_showing`]).
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no list shows `showing`.
    pub fn open_list(&mut self, showing: &str) -> Result<(), DriverError> {
        let list = self.list_showing(showing).ok_or_else(|| DriverError::NoSuchWords { words: showing.to_owned() })?;
        self.click(list.center())
    }

    /// WHERE THE CHOICE `choice` OF THE OPEN LIST STANDS: its popup is laid last, so the last widget pressed by those
    /// words ([`Driver::widget`]) is the item, not the ribbon's command of the same words laid before it.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when nothing shows `choice`.
    pub fn list_item(&self, choice: &str) -> Result<egui::Rect, DriverError> {
        self.widget(choice)
            .and_then(|node| node.bounds)
            .ok_or_else(|| DriverError::NoSuchWords { words: choice.to_owned() })
    }
}
