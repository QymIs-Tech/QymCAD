# qymcad-help

Layer: 4 resources

## Owns
The help of the program: the articles in Markdown, one folder per language, and the pictures and animations they
share, baked into the binary from the repository's `docs/help/`. The crate indexes them (`HelpIndex`), picks the
language to show the help in from the person's wishes (exact code, then the base language, English otherwise), and
answers the contents, one article and the search, all three over the sections the workbenches register
(`WorkbenchHelp`) and nothing else; an article a language lacks is shown from English and marked
`Presence::FromEnglish`. It lists every article of a language for the checks that every command has one, finds a
picture or a folder of animation frames by its path, and gives the address of the same article on the site. Names are
checked once (`ArticleId`, `SectionId`, `ImagePath`), so a command's F1 article or a picture link cannot point outside
the help. It parses the Markdown subset the articles are written in into `Block`s (headings, paragraphs, lists, quotes,
code, rules, tables, pictures, with bold, italic, code and links inside a line), and places after an article's text
the blocks the program builds from its own tables (`Generated`: the settings, the keys, the gestures). It draws
nothing: the window that shows an article lives in the UI. A function that finds, lists, searches or parses a help
article, or names one, comes here.

## Doors
- `HelpIndex::embedded`, `HelpIndex` - every article and picture of the help baked into the binary
- `HelpIndex::from_files`, `HelpFile` - an index of given files (`<language>/<article id>.md` for an article, anything else a picture)
- `HelpIndex::unread` - the `.md` files that are not articles: not UTF-8 or named outside the `ArticleId` rule
- `HelpIndex::languages`, `HelpIndex::language`, `HelpLanguage`, `HelpLanguage::as_str`, `HelpLanguage::code` - the languages of the help and the one to show it in, from the person's wishes
- `HelpIndex::contents`, `HelpContents`, `HelpSection`, `ArticleEntry` - the table of contents in a language: the root articles, then the registered sections, each overview first
- `HelpIndex::article`, `Article`, `Presence` - one article by its id, from English when the language lacks it; none when it does not exist or its section is not registered
- `HelpIndex::every_article` - every article of a language, whatever the sections: for the checks that every command's article exists
- `HelpIndex::search`, `SearchForms` - the articles of the registered sections a query hits, title hits first, then text hits; the caller's rule judges a hit on the shown and the English forms
- `HelpIndex::image`, `HelpIndex::images`, `Image` - a picture or an animation (a folder of frames) by its path, and every one an article can name
- `HelpIndex::site_url`, `SiteUrl`, `SiteUrl::as_str` - the address of the same article on the site, in English when the language lacks it
- `WorkbenchHelp` - a section as a workbench registers it: its folder, the catalogue key of its title, its place in the contents
- `ArticleId::new`, `ArticleId::as_str`, `ArticleId::section`, `ArticleId::is_overview` - the checked name of an article, its section and whether it is an overview
- `SectionId::new`, `SectionId::as_str` - the checked name of a section folder
- `ImagePath::new`, `ImagePath::as_str` - the checked path of a picture; none for one that could leave the help folder
- `parse`, `Article::blocks` - the Markdown subset of an article into `Block`s, a pure function
- `Block`, `Span`, `SpanLook`, `Weight`, `Slant`, `Face`, `Link`, `HeadingLevel`, `Cell`, `TableRow` - the parsed article the UI draws: blocks, runs of text with their look, links to an article or the web
- `Generated`, `Article::blocks_with` - blocks the program builds from its own tables, placed after an article's text
- `Span::plain`, `Span::code` - a run of ordinary text and of text set as code, for the generated blocks

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- draw anything: the UI draws the `Block`s
- name a workbench: it shows the sections that are registered and no others
- refuse in words of its own: a missing article is `None`, which the window says
- read the file system at run time: the help is baked into the binary
