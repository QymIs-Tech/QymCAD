# qymcad-raster

Layer: 5 view

## Owns
The picture of the 3D view on the processor and the contract every renderer draws through. It owns the renderer
contract (`Renderer`, drawn from one `FrameInput`: scene, camera, overlays, palette, floor, light, ghosts, edges,
pixels, lettering) that the processor's `CpuRenderer` and the graphics card's renderer both implement; the display list
a tool, a workbench or the window hands over to be drawn over the scene (`OverlayList` of `Overlay`: lines in the
world, on an item, on a sketch, on a sheet or on the screen, fills of named faces and of the region of a sketch
contour, glyphs, captions as phrases, layouts the pick hits too), each coloured by a meaning (`OverlayRole`) through
`role_colour` alone; the one layout of that list for a camera into marks in logical points (`lay_overlays`), so the
processor, the card and the window's painter put a mark on the same pixel; the numbers of the floor, the shading and
the lines both renderers draw with (`VIEW_NUMBERS`); the two lights carried with the camera (`Lights`); how the pixels
of a picture lie over the camera's viewport (`PixelGrid`); the picture itself (`Picture`: premultiplied pixels, PNG
both ways, the one downscale rule in linear light); the picture of a view drawn twice as large and brought down, a
scene framed whole from a standard view with its marks and edges (the pictures of a setup sheet), and the thumbnail of
a part; a closed mesh laid over the view as a veil with its outline (a round bar of stock, a clamp); and why a picture
was not made (`PictureRefused`), said as a phrase with its tone.

## Doors
Drawing a frame:
- `Renderer`, `Renderer::draw`, `Renderer::read_back` - the one contract that draws a frame of the 3D view and reads
  the picture back at a size, on the processor or the card
- `CpuRenderer`, `CpuRenderer::new` - the frame drawn on the processor, in bands of rows spread through the one thread
  budget; it keeps the blocks of the scene, the latest floors and the last frame
- `FrameInput` - everything one frame is drawn from: scene, camera, overlays, palette, floor, faces, edges, pixels,
  the lettering of captions
- `FloorLook`, `FloorLook::VIEW`, `Grid`, `Canvas` - the floor and what lies under everything: the grid shown or
  hidden; the viewport's background, the thumbnail's, or nothing
- `FaceLook`, `EdgeLook` - smooth or flat light and how much a ghost covers; no edges, or the picked edges and the
  others within a segment budget
- `DrawResult`, `DrawStats`, `CardWork`, `FloorDrawn` - what drawing a frame answered: drawn, with the triangles, edges and overlays it drew, what the graphics card was sent for it and whether its floor was kept from an earlier frame or made again, or
  refused
- `VIEW_NUMBERS`, `ViewNumbers`, `FloorNumbers`, `ShadeNumbers`, `LineNumbers`, `DepthNumbers` - every number of the
  floor, the shading, the widths of lines and the depth test of overlays that both renderers read
- `Lights`, `Lights::of`, `Lights::on`, `Lights::key`, `Lights::fill` - the key and fill lights carried with the camera, and how much light a face of
  a given normal takes

Pictures of the view:
- `picture_of_view` - a frame drawn by any renderer at a size, twice as large on each side and brought down: the
  report's screenshot, the help pictures, the checks
- `thumbnail` - the home view of a scene, orthographic, framed on the whole scene, without floor, edges or overlays:
  the thumbnail kept in a part file
- `framed_picture`, `FramedPicture`, `Framing`, `Framing::camera` (the camera marks of the screen are laid by before the picture is framed) - a scene framed whole, orthographic, from a standard view in a frame of its own, on the thumbnail's background without the floor, its marks over it, their captions lettered by the `Lettering` given, and its edges drawn or not: the same renderer and camera as the view, so a picture looks like what a person saw; `thumbnail` is its home view
- `whole_scene`, `fit_whole` - the box of everything a scene shows, and the camera change that frames it with the
  margin of the 3D view: the first framing of a model, the command that shows everything, the thumbnail

The display list over the view:
- `OverlayList`, `OverlayList::new`, `OverlayList::with` - the display list of one frame, drawn in its order over the
  scene
- `box_veil` - a box laid over the view where a placement stands it: its sides a veil the model reads through and its twelve edges, hidden where
  the model stands in front (the stock of a setup, which a click passes through); `VeilLook` its look and a plane's
- `mesh_veil` - a closed mesh laid over the view in a frame: its triangles a veil hidden where the model stands in front, the lines of its outline over them (a round bar of stock, a clamp being placed)
- `plane_sheet`, `VeilLook` - a plane laid over the view at the four corners of its square: its fill on both sides
  and its outline, over everything - a plane a pick lights, the plane cutting the view
- `Overlay`, `Overlay::words`, `Overlay::number`, `Overlay::Triangles`, `Overlay::snap_mark` - one thing drawn over the scene (the dot in a ring of a place a click took; triangles of no item filled: the faces a node adds in a preview); the number of a point of a sketch; a person's own words as typed, never looked up in the
  catalogue
- `Overlay::Curves`, `SmoothLine`, `SmoothLine::new`, `SmoothLine::flat`, `SmoothLine::pieces`, `SmoothLine::points`,
  `SmoothPiece`, `RisenCurve`, `Rise`, `Overlay::line_points` - a line with exact curves in it (a preview of a sketch, a
  path with its arcs, rising or level), laid for the scale of the camera, so a round stays round at any zoom; the
  points it was laid as are kept while the scale asks for the same sag, and a solid line lays only the curves on the
  screen; the points of a line of either kind within a sag
- `free_words` - the phrase of a person's own words, by the key that says its text as it is
- `Space`, `Anchor` - the frame the points of a polyline come in (world, item, sketch, sheet, screen); where a glyph or
  a caption stands
- `Stroke`, `Stroke::solid`, `Dash`, `CONSTRUCTION_DASH`, `OverDepth` - how a polyline is drawn: its width, its
  dashes (a construction line's and a datum axis's alike), hidden behind the bodies in front of it or on top
- `Cover`, `RegionFill` - how much of a face shows through its fill; what the fill of a region of a sketch means (a
  profile picked, the region under the pointer)
- `Cover::share` - the share of a pixel a fill of that cover covers, 0..1: what a check that reads a tinted fill off
  a picture mixes to
- `both_ways` - triangles laid both ways round, for a sheet with no inside read from either side
- `OverlayRole`, `OverlayRole::of_axis`, `role_colour` - what an overlay means (the role of an axis among them), and the one map from that meaning to a palette colour
- `GlyphShape`, `GlyphPiece`, `GlyphShape::cross`, `CrossLook` - a small drawing in logical points about its anchor, the same pieces on every painter; a cross with a ring about its crossing (a datum point, the base point of a copy)
- `DrawLayout` - a layout (handles, glyphs, dimension lines and their captions) drawn over the view and hit by the
  pick from the same value; the lists it keeps from frame to frame handed over apart (`DrawLayout::kept`), for a card
  that never looks inside a layout

Captions lettered by the interface:
- `Lettering`, `LetterAsk`, `Lettered` - the door through which the interface letters a caption in its own font, and
  what it is asked: the words and which point of them stands on the anchor
- `Letters`, `Letters::new`, `Letters::size`, `Letters::coverage` - a lettered caption as the coverage of each pixel
  of its box
- `NoLetters` - a lettering that draws no captions, for a picture without words (a thumbnail, a check of geometry)

The one layout of the overlays:
- `lay_overlays`, `LayAsk`, `LaidOverlays`, `MarksAsked` - a display list laid out for a camera, a scene and a palette
  into marks in logical points, in its order, those `MarksAsked` names (all, those over everything the card does not hold, the fills under a kept list, the hidden the card does not hold, the captions); what the card and the window's
  painter draw from
- `Overlay::Kept`, `KeptList`, `KeptList::new`, `KeptList::standing`, `KeptList::marks`, `KeptList::by`, `Overlay::standing`, `Overlay::held_by_card`, `Overlay::is_fill` (whether a mark fills what it lies on and would hide a line laid before it), `OverlayList::held_to`, `OverlayList::held_lists`, `HeldList`, `HeldOf` - a display list kept from frame to frame and how far it is drawn moved; at which depth a card holds each of its marks in the model, and what of each list it draws: the lines a body may hide of every one, the marks over everything of those no mark of the window comes before
- `model_pieces`, `ModelAsk`, `ModelPiece`, `ModelEnd`, `PieceLook` - those marks of one depth as straight pieces and rings of the world, handed over as they come, for a card that projects them itself
- `light_whole`, `PaintLit` - a heavy body every face of which is filled lit by the colours of its blocks, with no mark
- `LaidMark`, `LaidMark::depth`, `MarkPoint`, `MarkLine`, `MarkDash`, `MarkFill`, `MarkDisc`, `DiscShape`,
  `MarkText` - one laid mark (a piece of a line, a filled triangle, a disc or a ring, a caption) and whether a body in
  front hides it

Pixels and pictures:
- `PixelGrid`, `PixelGrid::of`, `PixelGrid::pixel`, `PixelGrid::across`, `PixelGrid::down`, `PixelGrid::mean` - the
  pixels of a picture over the camera's viewport: where a screen point lands in the picture, pixels per logical point
- `Picture`, `Picture::new`, `Picture::filled`, `Picture::size`, `Picture::pixels`, `Picture::at` - premultiplied
  pixels of a known size, row after row from the top left
- `Picture::png`, `Picture::from_png` - the picture as a PNG file and back
- `Picture::downscale`, `Factor`, `Factor::new`, `Factor::get`, `Factor::ONE` - the one downscale rule: every block
  of pixels averaged in linear light, premultiplied
- `PixelSize`, `PixelSize::pixels`, `PixelSize::checked`, `PixelSize::times`, `Counted`, `Counted::all`,
  `MAX_PIXELS` - the size of a picture, checked against the most pixels a picture may hold
- `Rgba8`, `Rgba8::CLEAR`, `Rgba8::opaque`, `Rgba8::straight`, `PixelAt` - one premultiplied pixel and its straight
  colour; a pixel by its column and row

Refusals:
- `PictureRefused`, `CardTrouble` - why a picture was not made (no pixels, too large, an unreadable PNG, nothing
  shown, trouble on the graphics card), said as a phrase with its tone

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- change what it is given: every door takes its inputs by `&` and answers a value
- start a thread of its own: bands of rows run through `qymcad_threads::ThreadBudget::map`
- hold a formula of the camera or the pick twice: it reads the projection and the back-face rule from `qymcad-view`
- pick a colour by name: a colour is an `OverlayRole` mapped to the palette by `role_colour` alone
- find or measure words: a caption is a phrase lettered by the interface through `Lettering`
