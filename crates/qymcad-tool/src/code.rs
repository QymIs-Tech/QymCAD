//! The names of everything a tool, a command and a workbench declares. The one job owned here: a name is checked once,
//! when it is made, so the registry, the settings and the plugin boundary never hold a name that could not be stored.
//!
//! Built-in code names its keys with its own enums and turns them into these types once, when it builds its spec; the
//! code string is the stored and the serialised form only. A name never comes from translated text, so the box of a
//! tool keeps its id and its typed text across a change of language.

use std::fmt;

use qymcad_doc::InputSlot;
use qymcad_help::ArticleId;
use qymcad_icons::IconId;
use qymcad_phrase::PluginId;
use qymcad_settings::WorkbenchCode;
use qymcad_settings::hotkeys::AreaId;
use serde::{Deserialize, Serialize};

/// The one grammar of a code and its checked type, owned by the value crate so the document, the settings and the
/// tools share it; re-exported so a workbench names its codes without seeing that crate. [`code!`] checks a literal
/// when the program is built.
pub use qymcad_value::{CODE_LIMIT, Code, CodeError, code};

/// A key type over [`Code`]: one per kind of thing a spec names, so a slot key cannot be passed where a field key is
/// asked.
macro_rules! code_key {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Code);

        impl $name {
            /// The key of the code `text`.
            ///
            /// # Errors
            ///
            /// The [`CodeError`] of [`Code::new`].
            pub fn new(text: &str) -> Result<$name, CodeError> {
                Code::new(text).map($name)
            }

            /// The key of a code already checked; with [`code!`], of a literal checked when the program is built.
            #[must_use]
            pub const fn of(code: Code) -> $name {
                $name(code)
            }

            /// The code.
            #[must_use]
            pub fn code(&self) -> &Code {
                &self.0
            }

            /// The code text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }
    };
}

code_key!(
    /// A pick slot of a tool. A slot answers for the input of the request its code names, so a refusal the
    /// operation places at that input lights the slot.
    SlotKey
);
code_key!(
    /// A value field of a tool. A field answers for the input of the request its code names.
    FieldKey
);
code_key!(
    /// A group of exclusive modes on the bar of a tool.
    ModeKey
);
code_key!(
    /// One choice of a mode group.
    ChoiceKey
);
code_key!(
    /// An on/off switch on the bar of a tool, or on the path bar.
    SwitchKey
);
code_key!(
    /// A handle of a tool, drawn at the geometry, that drives its fields.
    HandleKey
);
code_key!(
    /// A fact a tool found of the record it edits (the joint stands at the root, an end stands on a point of its
    /// own), kept in its state for the conditions of its spec to read.
    FactKey
);
code_key!(
    /// A one-shot button of the bar of a tool (flip, swap the reference face, reset the axis).
    PressKey
);
code_key!(
    /// An action of a workbench run by a command row that takes no tool (new part, insert, interference).
    ActionCode
);
code_key!(
    /// A group of commands on the bar, drawn with a caption.
    GroupKey
);
code_key!(
    /// A card of the properties panel a workbench declares.
    CardKey
);
code_key!(
    /// A panel a workbench declares.
    PanelCode
);
code_key!(
    /// A row of a declared panel or card that answers an event (a button, a choice, a toggle, a list, an item).
    RowCode
);

impl RowCode {
    /// THE CODE OF AN ITEM NUMBERED `number` among the items of `prefix` (`part-3`, `c17`): the one way an item of a
    /// list is named by a number, read back by [`RowCode::number`]. `None` for a prefix no code may start with.
    #[must_use]
    pub fn numbered(prefix: &str, number: u64) -> Option<RowCode> {
        RowCode::new(&format!("{prefix}{number}")).ok()
    }

    /// The number of an item named by [`RowCode::numbered`] with `prefix`, or `None` for a code of another prefix.
    #[must_use]
    pub fn number(&self, prefix: &str) -> Option<u64> {
        self.as_str().strip_prefix(prefix)?.parse().ok()
    }
}
code_key!(
    /// The section of the document an add-on keeps: the file `workbenches/<code>.ron` of the bundle.
    SectionCode
);
code_key!(
    /// An operation an add-on defines on its own section.
    OpCode
);
code_key!(
    /// A dialog a workbench asks the shell to open.
    DialogKey
);
code_key!(
    /// A fixture of the harness a contract starts from (`block`, `rectangle-sketch`).
    FixtureCode
);

impl SlotKey {
    /// Whether a refusal placed at an input of the request names this slot.
    #[must_use]
    pub fn answers(&self, input: &InputSlot) -> bool {
        *self.code() == input.code
    }
}

impl FieldKey {
    /// Whether a refusal placed at an input of the request names this field.
    #[must_use]
    pub fn answers(&self, input: &InputSlot) -> bool {
        *self.code() == input.code
    }
}

impl ModeKey {
    /// Whether a refusal placed at an input of the request names this mode group.
    #[must_use]
    pub fn answers(&self, input: &InputSlot) -> bool {
        *self.code() == input.code
    }
}

/// A workbench: its code, the area its keys act in, and the code its settings and bar record are stored under. The
/// three are one name; they are kept apart because the settings crate checks each in its own type.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkbenchId {
    code: Code,
    area: AreaId,
    settings: WorkbenchCode,
}

impl WorkbenchId {
    /// The workbench of the code `text` (`sketch`, `part`, `plugin-gears-cam`).
    ///
    /// # Errors
    ///
    /// The [`CodeError`] of [`Code::new`], or [`CodeError::Reserved`] for the code `general`, the area of keys every
    /// workbench shares. A code of the grammar is an area and a settings code by the same grammar, so nothing else
    /// is refused.
    pub fn new(text: &str) -> Result<WorkbenchId, CodeError> {
        let code = Code::new(text)?;
        let reserved = || CodeError::Reserved { code: text.to_owned() };
        let area = AreaId::new(text).filter(|area| *area != AreaId::general()).ok_or_else(reserved)?;
        let settings = WorkbenchCode::new(text).ok_or_else(reserved)?;
        Ok(WorkbenchId { code, area, settings })
    }

    /// The code.
    #[must_use]
    pub fn code(&self) -> &Code {
        &self.code
    }

    /// The code text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.code.as_str()
    }

    /// The area the workbench's keys act in.
    #[must_use]
    pub fn area(&self) -> &AreaId {
        &self.area
    }

    /// The code its settings record and its bar arrangement are stored under.
    #[must_use]
    pub fn settings_code(&self) -> &WorkbenchCode {
        &self.settings
    }
}

impl fmt::Display for WorkbenchId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.code.fmt(formatter)
    }
}

/// A tool: the workbench that registers it and its code there.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToolId {
    /// The workbench.
    pub bench: WorkbenchId,
    /// The tool's code in it.
    pub tool: Code,
}

/// A command: the workbench that registers it and its code there.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId {
    /// The workbench.
    pub bench: WorkbenchId,
    /// The command's code in it.
    pub command: Code,
}

/// An icon: one of the program's own, or an SVG a plugin brought in its archive (checked at install).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconRef {
    /// The program's own icon.
    Builtin(IconId),
    /// An icon of a plugin.
    Plugin(PluginIcon),
    /// A glyph of the toolkit's font of icons, as the released panels drew their buttons.
    Glyph(crate::ItemGlyph),
}

impl From<IconId> for IconRef {
    fn from(id: IconId) -> IconRef {
        IconRef::Builtin(id)
    }
}

/// An icon of a plugin's archive (`icons/<name>.svg`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PluginIcon {
    /// The plugin.
    pub plugin: PluginId,
    /// The icon's name in its archive.
    pub name: Code,
}

/// A help article: one of the program's help, or one a plugin brought (`help/<lang>/<path>.md`), shown under the
/// plugin's section.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ArticleRef {
    /// An article of the program's help.
    Builtin(ArticleId),
    /// An article of a plugin.
    Plugin(PluginArticle),
}

/// An article of a plugin's archive.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PluginArticle {
    /// The plugin.
    pub plugin: PluginId,
    /// The article's path in its archive, without `.md`, as a code.
    pub path: Code,
}
