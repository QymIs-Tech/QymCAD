//! A colour scheme: an id, a name, every role's colour and the shading numbers, read from and written to one `.ron`
//! file the person can edit by hand and hand to a colleague.
//!
//! The fields are private: a palette always holds a colour for every role (what a file leaves out comes from the dark
//! scheme), its shading numbers are within 0..=1, and a built-in scheme is never changed in place - it is copied. The
//! file is read by [`Palette::parse`], the one validator the shelf, the import and the checks share.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, safe_file_stem};
use qymcad_math::Rgb;
use qymcad_phrase::{DisplayName, Phrase};
use serde::{Deserialize, Serialize};

use crate::builtin::BuiltinScheme;
use crate::problem::{SchemeProblem, ShadingPart};
use crate::role::Role;
use crate::shade::Lift;

/// The largest scheme file read. A complete file of every role, pretty-printed, is about 6 KiB; 64 KiB leaves ten
/// times that for comments and still refuses a file that is plainly not a scheme before parsing it.
const MAX_SCHEME_BYTES: u64 = 64 * 1024;
/// The most copies of one name the copy id counts through before refusing (`Mine` .. `Mine-999`).
const MAX_COPIES: u32 = 999;

/// Whether a scheme is light. It picks the toolkit's stock look and the shades derived from the canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Brightness {
    /// A dark canvas.
    #[default]
    Dark,
    /// A light canvas.
    Light,
}

/// Whether a scheme paints the interface itself (panels, buttons, fields) or only the canvas.
///
/// `Stock` keeps the toolkit's own look, light or dark, exactly as it is: the built-in dark and light schemes do, so
/// their look does not change as a side effect of schemes being able to paint. Schemes like Dracula paint the whole
/// program through the interface roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InterfacePaint {
    /// The toolkit's stock look.
    #[default]
    Stock,
    /// The interface roles of the scheme.
    Painted,
}

/// How deep the shading of the scheme goes: how dark the most shaded face may become, per painter, and how the body
/// colour is lifted before shading.
///
/// Three floors and not one, because the three painters have different ranges: one number would change the dark
/// scheme in two places out of three. The depth was tuned on a dark canvas; on a light one the same depth turns a
/// part into a dark blot (reported: parts and assemblies darker than they should be, a very dark view cube).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shading {
    /// The floor of bodies in the 3D view.
    pub floor_body: f32,
    /// The floor of the mesh preview in the sketcher.
    pub floor_mesh: f32,
    /// The floor of the view cube.
    pub floor_viewcube: f32,
    /// How the body colour is lifted before shading.
    pub body_lift: Lift,
}

impl Shading {
    /// The first number outside 0..=1, or none.
    fn out_of_range(&self) -> Option<ShadingPart> {
        let inside = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        if !inside(self.floor_body) {
            Some(ShadingPart::FloorBody)
        } else if !inside(self.floor_mesh) {
            Some(ShadingPart::FloorMesh)
        } else if !inside(self.floor_viewcube) {
            Some(ShadingPart::FloorViewcube)
        } else if !inside(self.body_lift.lighten) {
            Some(ShadingPart::Lighten)
        } else if !inside(self.body_lift.saturate) {
            Some(ShadingPart::Saturate)
        } else {
            None
        }
    }
}

/// The name of a scheme: a built-in one is named by the catalogue, so it shows in the person's language; a scheme of
/// the person's own carries what they typed, which is never translated.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SchemeName {
    /// A built-in scheme.
    BuiltIn(BuiltinScheme),
    /// Typed by the person.
    Given(String),
}

/// A colour scheme.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    id: ResourceId,
    name: SchemeName,
    brightness: Brightness,
    interface: InterfacePaint,
    colours: BTreeMap<Role, Rgb>,
    shading: Shading,
}

/// The file shape of a scheme. Colours are keyed by the role's file name, so a name the program does not know is
/// refused with its own words rather than failing the whole parse.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeFile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    brightness: Brightness,
    #[serde(default)]
    interface: InterfacePaint,
    #[serde(default)]
    shading: Option<Shading>,
    #[serde(default)]
    colours: BTreeMap<String, Rgb>,
}

impl Palette {
    /// A palette from its parts; the built-in schemes are made through it.
    pub(crate) fn built_in(scheme: BuiltinScheme, look: Look, colours: BTreeMap<Role, Rgb>) -> Palette {
        Palette {
            id: ResourceId::declared(scheme.id()),
            name: SchemeName::BuiltIn(scheme),
            brightness: look.brightness,
            interface: look.interface,
            colours,
            shading: look.shading,
        }
    }

    /// The stable id: it lives in the settings and does not depend on the language.
    #[must_use]
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The name of the scheme.
    #[must_use]
    pub fn name(&self) -> &SchemeName {
        &self.name
    }

    /// The name as the person sees it: a built-in scheme's from the catalogue, a typed one as typed.
    #[must_use]
    pub fn display_name(&self) -> DisplayName {
        match &self.name {
            SchemeName::BuiltIn(scheme) => DisplayName::Made(Phrase::new(scheme.key())),
            SchemeName::Given(text) => DisplayName::Given(text.clone()),
        }
    }

    /// Whether the scheme is one of the built-in ones, which are copied and never changed.
    #[must_use]
    pub fn is_built_in(&self) -> bool {
        matches!(self.name, SchemeName::BuiltIn(_))
    }

    /// Whether the canvas is light.
    #[must_use]
    pub fn brightness(&self) -> Brightness {
        self.brightness
    }

    /// Whether the scheme paints the interface.
    #[must_use]
    pub fn interface(&self) -> InterfacePaint {
        self.interface
    }

    /// The shading numbers.
    #[must_use]
    pub fn shading(&self) -> Shading {
        self.shading
    }

    /// The colour of a role.
    #[must_use]
    pub fn colour(&self, role: Role) -> Rgb {
        self.colours.get(&role).copied().unwrap_or_else(|| role.dark())
    }

    /// The colour an icon token stands for (`icon-stroke` or `--icon-stroke`), or none for a token the program does
    /// not know.
    #[must_use]
    pub fn token_colour(&self, token: &str) -> Option<Rgb> {
        Role::from_token(token).map(|role| self.colour(role))
    }

    /// Change one colour of a scheme of the person's own.
    ///
    /// # Errors
    /// [`SchemeProblem::BuiltInIsFixed`] for a built-in scheme.
    pub fn set_colour(&mut self, role: Role, colour: Rgb) -> Result<(), SchemeProblem> {
        self.editable()?;
        self.colours.insert(role, colour);
        Ok(())
    }

    /// Change whether the canvas is light.
    ///
    /// # Errors
    /// [`SchemeProblem::BuiltInIsFixed`] for a built-in scheme.
    pub fn set_brightness(&mut self, brightness: Brightness) -> Result<(), SchemeProblem> {
        self.editable()?;
        self.brightness = brightness;
        Ok(())
    }

    /// Change whether the scheme paints the interface.
    ///
    /// # Errors
    /// [`SchemeProblem::BuiltInIsFixed`] for a built-in scheme.
    pub fn set_interface(&mut self, interface: InterfacePaint) -> Result<(), SchemeProblem> {
        self.editable()?;
        self.interface = interface;
        Ok(())
    }

    /// Change the shading numbers.
    ///
    /// # Errors
    /// [`SchemeProblem::BuiltInIsFixed`] for a built-in scheme, [`SchemeProblem::ShadingOutOfRange`] for a number
    /// outside 0..=1.
    pub fn set_shading(&mut self, shading: Shading) -> Result<(), SchemeProblem> {
        self.editable()?;
        if let Some(part) = shading.out_of_range() {
            return Err(SchemeProblem::ShadingOutOfRange { part });
        }
        self.shading = shading;
        Ok(())
    }

    /// Rename a scheme of the person's own: its id follows the name as its file is named ([`Palette::copy`]), so the
    /// file moves along with the title, as released; numbered when `taken` holds it. `taken` leaves out the scheme's
    /// own id, so a name that makes the same id keeps it.
    ///
    /// # Errors
    /// [`SchemeProblem::BuiltInIsFixed`] for a built-in scheme, [`SchemeProblem::NameEmpty`] for a blank name,
    /// [`SchemeProblem::NoFreeId`] when every numbered id is taken.
    pub fn rename(&mut self, name: &str, taken: &[ResourceId]) -> Result<(), SchemeProblem> {
        self.editable()?;
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(SchemeProblem::NameEmpty);
        }
        self.id = id_of_name(trimmed, taken)?;
        self.name = SchemeName::Given(trimmed.to_owned());
        Ok(())
    }

    /// A copy the person can edit, under the name they gave it and an id made from that name as its file is named
    /// ([`safe_file_stem`]: `Main Light FIX` is saved as `Main Light FIX.ron`, as released named the file after the
    /// title), numbered when `taken` holds it (`Mine`, `Mine-2`, ...).
    ///
    /// # Errors
    /// [`SchemeProblem::NameEmpty`] for a blank name, [`SchemeProblem::NoFreeId`] when every numbered id is taken.
    pub fn copy(&self, taken: &[ResourceId], name: &str) -> Result<Palette, SchemeProblem> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(SchemeProblem::NameEmpty);
        }
        let id = id_of_name(trimmed, taken)?;
        Ok(Palette { id, name: SchemeName::Given(trimmed.to_owned()), ..self.clone() })
    }

    /// An imprint of every field, for the keys of the render caches: switching the scheme, editing one colour or
    /// turning interface painting on changes it. Reported behaviour: toggling "paint the interface" kept the old key,
    /// because the imprint left that field out.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.id.hash(&mut hasher);
        self.name.hash(&mut hasher);
        self.brightness.hash(&mut hasher);
        self.interface.hash(&mut hasher);
        for role in Role::ALL {
            self.colour(*role).hash(&mut hasher);
        }
        for number in [
            self.shading.floor_body,
            self.shading.floor_mesh,
            self.shading.floor_viewcube,
            self.shading.body_lift.lighten,
            self.shading.body_lift.saturate,
        ] {
            number.to_bits().hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The file of the scheme, every colour written out, for the shelf to save.
    ///
    /// # Errors
    /// A refusal when the scheme cannot be written as text (a number that RON cannot hold).
    pub fn to_file(&self) -> Result<ResourceBytes, Refusal> {
        let name = match &self.name {
            SchemeName::BuiltIn(_) => String::new(),
            SchemeName::Given(text) => text.clone(),
        };
        let mut file = SchemeFile {
            id: self.id.as_str().to_owned(),
            name,
            brightness: self.brightness,
            interface: self.interface,
            shading: Some(self.shading),
            colours: BTreeMap::new(),
        };
        for role in Role::ALL {
            file.colours.insert(role.name().to_owned(), self.colour(*role));
        }
        ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
            .map(|text| ResourceBytes::File(text.into_bytes()))
            .map_err(|_| refusal(&SchemeProblem::NotWritten))
    }

    /// A scheme from the bytes of its file: the one validator of a scheme.
    ///
    /// What the file leaves out comes from the built-in scheme of its brightness (dark or light), so a file of a few
    /// colours is a whole scheme. A colour name the program does not know is refused rather than skipped: a typo
    /// would otherwise vanish without a word.
    ///
    /// # Errors
    /// The [`SchemeProblem`] that refused the file.
    pub fn parse(bytes: &[u8]) -> Result<Palette, SchemeProblem> {
        let limit = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if limit > MAX_SCHEME_BYTES {
            return Err(SchemeProblem::TooBig { limit: MAX_SCHEME_BYTES });
        }
        let text = std::str::from_utf8(bytes).map_err(|_| SchemeProblem::NotText)?;
        // A person writes the shading as the numbers it holds, `shading: (floor_body: ...)`; the writer of the program
        // wraps it in `Some(...)`. Both read: a hand-written scheme refused as no RON at the word `shading` named no
        // fault of its own.
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let file: SchemeFile = options
            .from_str(text)
            .map_err(|error| SchemeProblem::NotRon { line: error.span.start.line, column: error.span.start.col })?;
        let name = file.name.trim().to_owned();
        let written_id = file.id.trim();
        let candidate = if written_id.is_empty() { name.as_str() } else { written_id };
        let id = ResourceId::new(candidate).ok_or(SchemeProblem::NoIdNorName)?;
        // What the file leaves out comes from the built-in scheme of its brightness: a role the program added after
        // the file was written takes the light colour in a light scheme, never the dark one.
        let base = match file.brightness {
            Brightness::Dark => crate::builtin::dark(),
            Brightness::Light => crate::builtin::light(),
        };
        let mut colours: BTreeMap<Role, Rgb> = Role::ALL.iter().map(|role| (*role, base.colour(*role))).collect();
        for (written, colour) in file.colours {
            let role = Role::from_name(&written).ok_or(SchemeProblem::UnknownColour { name: written.clone() })?;
            colours.insert(role, colour);
        }
        let shading = file.shading.unwrap_or(base.shading);
        if let Some(part) = shading.out_of_range() {
            return Err(SchemeProblem::ShadingOutOfRange { part });
        }
        let name = SchemeName::Given(if name.is_empty() { id.as_str().to_owned() } else { name });
        Ok(Palette { id, name, brightness: file.brightness, interface: file.interface, colours, shading })
    }

    /// Refuse a change of a built-in scheme.
    fn editable(&self) -> Result<(), SchemeProblem> {
        if self.is_built_in() { Err(SchemeProblem::BuiltInIsFixed) } else { Ok(()) }
    }
}

/// The look of a built-in scheme besides its colours.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub(crate) brightness: Brightness,
    pub(crate) interface: InterfacePaint,
    pub(crate) shading: Shading,
}

/// A scheme problem as the resource layer carries it.
fn refusal(problem: &SchemeProblem) -> Refusal {
    use qymcad_phrase::Said;
    Refusal::new(problem.phrase())
}

impl Resource for Palette {
    const KIND: ResourceKind = ResourceKind::Scheme;
    const LIMITS: Limits = Limits { max_bytes: MAX_SCHEME_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<Palette, Refusal> {
        match bytes {
            ResourceBytes::File(data) => Palette::parse(&data).map_err(|problem| refusal(&problem)),
            ResourceBytes::Folder(_) => Err(refusal(&SchemeProblem::NotAFile)),
        }
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

/// The id of a scheme of the person's own named `name`: the stem its file is named by ([`safe_file_stem`]), numbered
/// when `taken` holds it (`Mine`, `Mine-2`, ...).
fn id_of_name(name: &str, taken: &[ResourceId]) -> Result<ResourceId, SchemeProblem> {
    let stem = safe_file_stem(name);
    (1..=MAX_COPIES)
        .filter_map(|n| {
            if n == 1 { ResourceId::new(stem.as_str()) } else { ResourceId::new(&format!("{}-{n}", stem.as_str())) }
        })
        .find(|candidate| !taken.contains(candidate))
        .ok_or(SchemeProblem::NoFreeId)
}
