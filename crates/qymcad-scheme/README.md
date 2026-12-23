# qymcad-scheme

Layer: 4 resources

## Owns
The colours of the program, named by meaning. A place that draws asks for a `Role` (a sketch line, the viewport
background, an icon stroke) and the current scheme answers with a colour, so a new tool follows the scheme without
holding a colour of its own. The crate holds the one list of colour roles, from which the editor groups, the
catalogue keys and the icon tokens all come; the scheme itself (`Palette`): id, name, the colour of every role,
whether the canvas is light, whether the interface is painted, and the shading numbers; reading and writing a scheme
as one `.ron` file through the resource engine, with every problem of the file as a typed value; editing a scheme of
the person's own and copying a built-in one under an id made from the name given; the four built-in schemes (dark, light, Dracula,
Alucard), the light one derived from the dark one by rule; the fingerprint the render caches key on; and the colour
arithmetic a scheme decides: how lit a face is, how a body colour is lifted and shaded, how a colour moves onto a
light canvas, its luminance and its HSL form.

## Doors
Colour roles:
- `Role` - the one list of what a colour of the program means; every drawing place names one
- `Role::name`, `Role::from_name` - the name a scheme file writes for a role, and back
- `Role::key`, `Role::group` - the catalogue key of the role's caption and its group in the scheme editor
- `Role::dark` - the colour of the role in the dark scheme
- `Role::MachineLeft`, `Role::MachineWithin` - the stock left over a part and the stock within the tolerance, beside `Role::MachineGouge`
- `Role::token`, `Role::from_token`, `Role::tokens` - the icon token (`icon-stroke`, `--icon-stroke`) a role answers, the role of a token, every token
- `RoleGroup`, `RoleGroup::ALL`, `RoleGroup::key`, `RoleGroup::roles`, `RoleGroup::section` - the groups of the scheme editor, their captions, their roles in order, the heading each stands under
- `RoleSection`, `RoleSection::key` - a heading of the scheme editor that holds several groups

A scheme and what it holds:
- `Palette` - a colour scheme; always holds a colour for every role
- `Palette::colour` - the colour of a role in the scheme
- `Palette::token_colour` - the colour an icon token stands for, or none for an unknown token
- `Palette::id`, `Palette::name`, `Palette::display_name`, `SchemeName` - the stable id, the name (catalogue key or typed text) and the name as the person sees it
- `Palette::is_built_in` - whether the scheme is built in and therefore copied, never changed
- `Palette::brightness`, `Brightness` - whether the canvas is light
- `Palette::interface`, `InterfacePaint` - whether the scheme paints panels, buttons and fields or leaves the toolkit's stock look
- `Palette::shading`, `Shading` - the shading floors of bodies, the sketcher mesh and the view cube, and the lift of a body colour

Editing a scheme of the person's own:
- `Palette::set_colour`, `Palette::set_brightness`, `Palette::set_interface`, `Palette::set_shading` - change one part of a scheme; a built-in scheme or a shading number outside 0..=1 is refused
- `Palette::rename` - a scheme of the person's own renamed, its id following the name as its file is named, so the file moves along with the title
- `Palette::copy` - an editable copy under the name given and an id made from it as its file is named (`Mine`, `Mine-2` when taken)

Reading and writing a scheme file:
- `Palette::parse` - a scheme from the bytes of its `.ron` file: the one validator of a scheme
- `Palette::to_file` - the file of a scheme, every colour written out, for the shelf to save
- `Palette` as `qymcad_home::Resource` (`KIND`, `LIMITS`, `read`, `id`) - a scheme found, read and listed by the resource engine
- `Palette::fingerprint` - an imprint of every field, the key of the render caches

Built-in schemes:
- `BuiltinScheme`, `BuiltinScheme::ALL` - the built-in schemes, in the order the settings list them
- `BuiltinScheme::id`, `BuiltinScheme::of_id` - the stable id the settings store, and the built-in scheme of an id
- `BuiltinScheme::key`, `BuiltinScheme::palette` - the catalogue key of its name and its palette
- `builtin` - every built-in palette in order
- `dark`, `light`, `dracula`, `alucard` - each built-in palette separately

Colour arithmetic:
- `lit`, `Lighting` - how lit a face is: the floor of light plus what remains, scaled by the turn towards the light
- `tint` - a colour multiplied by a lighting in 0..=1: the shading of a face
- `brighten`, `Lift` - a body colour made brighter with its hue kept, before shading
- `toward_light` - a colour carried onto a light canvas; the rule the light scheme is derived by
- `luminance` - the relative luminance of a colour on the 0..=255 scale
- `Hsl`, `Hsl::of`, `Hsl::rgb` - a colour in hue, saturation and lightness, and back to RGB

Problems:
- `SchemeProblem`, `SchemeProblem::key` - why a scheme file was refused or a change not made (not a file, too big, not text, not RON with line and column, no id nor name, an unknown colour name, a shading number out of range, a blank name, a built-in scheme changed, every copy id taken, the file not written), said through `qymcad_phrase::Said`
- `ShadingPart`, `ShadingPart::ALL`, `ShadingPart::key`, `ShadingPart::hint` - one shading number of a scheme, its caption and the line saying what it does

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- know a screen: the conversion of a palette to the toolkit's look lives in the UI crate
- let a place that draws hold a colour as a number: it asks for a `Role`
- depend on a resource crate other than `qymcad-home`
- write words for the person: a problem is a typed value the edge turns into text
