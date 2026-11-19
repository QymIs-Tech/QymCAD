# qymcad-icons

Layer: 4 resources

## Owns
The icons of the program and the themes that draw them. `IconId` names every icon the program draws with the path of
its file in a theme, and sorts it into a gallery category. An icon theme is a resource a person brings: a folder or a
sealed `.qicons` package (a ZIP archive with a SHA-256 trailer), read by one validator shared by the resource shelf,
the packager and the checks; the validator checks the manifest (id, name, version, author, licence, description and
their translations), keeps the archive within its entry, size and compression limits, and reports which icons a theme
draws, which it misses and which files it rejected. One SVG policy decides what an icon or a preview file may hold:
the checker refuses a file with the fault and its line and column, and the cleaner removes exactly what the checker
refuses, for one file or a whole folder in place. A folder is made into a sealed package under a manifest. The cascade
looks an icon up in the active themes in the person's order, then the default theme, and falls back to a visible
square; the colour tokens of the icon (`var(--icon-stroke, ...)`, `currentColor`) are painted in the colours of the
current scheme. The built-in themes are compiled in from `themes/`, together with the format description of a theme.

## Doors
Icons:
- `IconId`, `IconId::ALL`, `IconId::path`, `IconId::file`, `IconId::from_path` - every icon of the program, its path inside `icons/` (`sketch/line`), its file in a theme (`icons/sketch/line.svg`), and the icon of a path
- `IconId::category`, `IconCategory`, `IconCategory::ALL`, `IconCategory::folder`, `IconCategory::key` - the gallery category of an icon, its folder and the catalogue key of its filter
- `ICONS_FOLDER` - the folder of a theme the icon files live in

Drawing an icon:
- `IconCascade`, `IconCascade::new`, `IconCascade::themes`, `IconCascade::active` - the active themes in the person's order, then the default theme
- `resolve`, `ResolvedIcon`, `IconSource` - the icon as the cascade gives it, painted in a palette, and the theme it came from or the fallback square
- `paint_tokens` - an SVG with every colour token and `currentColor` replaced by the palette's colours
- `DEFAULT_THEME` - the id of the default theme, the last of every cascade

A theme:
- `IconTheme`, `IconTheme::from_files` - a theme from its files by path inside it: the one validator, used by the shelf as `qymcad_home::Resource` (`KIND`, `LIMITS`, `read`, `id`)
- `IconTheme::manifest`, `IconTheme::svg`, `IconTheme::pack_icon`, `IconTheme::preview`, `Preview`, `PreviewFormat` - what a theme holds: its manifest, the SVG of an icon as written, its pack icon and preview image
- `IconTheme::report`, `ThemeReport`, `RejectedFile`, `FileFault`, `IconTheme::coverage`, `Coverage` - what a theme holds against what the program draws: missing icons, rejected and extraneous files, how many icons it draws
- `IconTheme::readme_in`, `Readme` - the README of a theme in a language, by the fallback chain of the language
- `IconTheme::files`, `IconTheme::package` - the files of a theme as taken, and the theme as a sealed package
- `ThemeProblem`, `ThemeProblem::key` - why a theme was refused (archive, no manifest, manifest too big or not text, bad manifest, a package of no icon, folder not read), said through `qymcad_phrase::Said`
- `MANIFEST_FILE`, `PACK_ICON_FILE` - the file names of a theme's manifest and pack icon

Manifest:
- `IconManifest`, `IconManifest::new`, `IconManifest::parse`, `IconManifest::to_ron`, `ManifestFields`, `ThemeText` - a manifest from its fields or from the text of `manifest.ron`, checked, and its text
- `IconManifest::fields`, `IconManifest::id`, `IconManifest::resource_id` - the checked fields and the id as the shelf and the settings hold it
- `IconManifest::name_in`, `IconManifest::description_in` - the name and description in a language: the exact tag, then its primary language, then the manifest's own
- `ManifestProblem`, `ManifestProblem::key`, `ManifestField`, `ManifestField::key` - why a manifest is refused and which field, said through `qymcad_phrase::Said`
- `MAX_ID_CHARS`, `MAX_NAME_CHARS`, `MAX_VERSION_CHARS`, `MAX_AUTHOR_CHARS`, `MAX_LICENSE_CHARS`, `MAX_DESCRIPTION_CHARS`, `MAX_TRANSLATIONS`, `MAX_LOCALE_CHARS` - the limits of the manifest fields

SVG policy:
- `check_svg`, `SvgUse`, `SvgUse::max_bytes` - check an SVG against the policy of its use: an icon (square, small, colour tokens allowed) or artwork (a preview)
- `clean_svg` - an icon rewritten so it passes the checker, by removing exactly what the checker refuses
- `SvgProblem`, `SvgFault`, `SvgFault::key` - a refused SVG: the fault and its place in the file, said through `qymcad_phrase::Said`

Packages and folders:
- `package`, `Packaged` - a theme folder as a sealed package under the manifest the person gave, with the report of what went in; a folder of no icon is refused (a theme of no icon is read and shelved, every icon drawn below it)
- `read_folder` - the files of a theme folder by path, within the size of a package; one file past the size a theme carries is read and refused by the theme in its report, not the whole folder
- `clean_folder`, `CleanReport`, `CleanFailure`, `clean_failure_phrase` - clean every icon and the pack icon of a folder in place; what was fixed and the phrase of each file that could not be
- `pack`, `unpack`, `trailer_of`, `Trailer` - a sealed package of files and back, and whether a file's trailer is intact, altered or absent
- `ArchiveProblem` - why a package was refused (too big, not sealed, not ZIP, too many entries, unsafe path, entry too big, decompression bomb, unpacks too big, not written)
- `MAX_PACKAGE_BYTES`, `MAX_ENTRIES`, `MAX_ENTRY_BYTES` - the limits of a package

Built-in themes:
- `builtin_sources`, `BuiltinTheme` - the built-in themes as the shelf takes them, the default first
- `builtin_themes` - the built-in themes read, the default first
- `format_readme` - the format description of icon themes: cascade, manifest, tokens, SVG hygiene, packages

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- know a screen: a glyph that is not a tool icon comes from the toolkit's icon font in the UI crate
- accept an SVG the checker refuses, from a folder, a package or a built-in theme
- unpack a package past its entry, size and total limits
- depend on a resource crate other than `qymcad-home` and `qymcad-scheme`
