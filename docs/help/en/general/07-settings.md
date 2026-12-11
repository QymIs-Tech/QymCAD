# Settings

The settings window is split into sections; above them is a search that finds a setting by its label.

![The settings window: sections on the left, search above them, “Reset this section” at the bottom.](img/settings.png)

- **General** - the language of the program and of the help, how to open the help, the decimals of a length and of
  an angle.
- **Appearance** - the interface scale, the colour scheme, the icon theme.
- **3D view** - projection, field of view, shading, the edges of the model, the view cube, the size of the handles,
  ghost transparency.
- **Mouse and selection** - mouse navigation, zooming with the wheel, what the mouse does while a command is open,
  what the view turns about, pointing precision, and **Keys**.
- **Sketch** - snapping, grid and rotation steps, auto constraints while drawing; what is shown (point numbers, points
  on the geometry, constraints); what a dimension label says and how it lies; the offset distance; whether the
  constraint tool stays in hand.
- **Part** - the extrusion height; hiding a sketch after its first operation; seeing through while picking a face.
- **Assembly** - sketch contours, datums, joint glyphs and the interference check in an assembly.
- **Panels** - which panels are shown, where the options of the tool in hand stand (the **Command bar** over the
  view or the popup of the tool), the opacity of the panels, the workbench tools group, and **Buttons of the bar** -
  one fold per workbench.
- **Files and work** - reopening the last project, the start screen, recent files, autosave, undo steps, asking for
  units and scale on every import.
- **System** - the viewport engine, the graphics adapter, antialiasing, the body mesh density, how many processors to
  give to computing, update checks, the settings profile.
- **Add-ons** - a tick for each add-on (the Machining): ticked, it is on at once, with no restart, and its own page
  hangs under this one; unticked, its page leaves and what you set on it is kept for next time.
- **Plugins**.

**Body mesh density** (System) - Draft, Normal or Fine: how finely bodies are drawn. Press **Fine** if round faces and
the edges of cylinders look angular; the bodies are drawn again at once, and a large project then takes longer to
rebuild. **Draft** helps a heavy assembly move faster.

Every section has **Reset this section**: it restores the factory values in that section only, leaving
the rest alone.

## Colour schemes

There are four: **Dark**, **Light**, **Dracula** and **Alucard** (the light twin of Dracula). The
first two paint the canvas only — their panels and buttons keep the stock look; Dracula and Alucard
paint the whole program.

![Dracula: the scheme paints not only the scene but panels, buttons and fields.](img/scheme-dracula.png)

![Alucard — the same canon on a light background.](img/scheme-alucard.png)

**“Make my own copy”** creates your scheme next to the selected one and opens the editor. Edits show
up live, right on the screen, so a shade can be picked without closing the window. Built-in schemes
cannot be edited: you can always come back to them.

In the editor:

- **the name** and “Rename” — the scheme file moves along with the name;
- **is it light** — this picks the stock look your colours are laid on top of;
- **paint the interface too** — while it is off, panels and buttons keep the stock look;
- **shading** — how dark the darkest face gets, how much a body colour is lifted;
- **colours by section** — window, grid, sketch, dimensions, selection, bodies, planes, previews,
  constraints, assembly, outlines, states, view cube, interface.

Your scheme is a **file** in the folder of schemes: **Open the folder of schemes** over the list of
schemes shows it. It can be sent as a single file: the file is named after the scheme, so it is
recognisable in the folder at a glance. A scheme someone sent you goes into that folder; it is listed
the next time the program starts.

An icon theme of your own is a folder or a `.qicons` file in the folder of icon themes: **Open the
folder of icon themes** under the list of themes shows it. A theme put there shows in the list by itself.

## Where the settings live

The path is shown in the window itself, with an “Open the folder” button next to it. Your colour
schemes and document templates live there too — as files you can share.

## The settings profile

The whole set is written to a file and read back: move it to another machine, give it to a colleague,
attach it to a bug report. A profile from another version of the program still loads — what is
missing is taken from the factory values.

## What applies at once and what does not

Almost everything applies at once. The exceptions are named in the window itself: the viewport engine, the graphics
adapter and **Antialiasing (GPU)** take effect the next time the program starts.

## The panel layout

The **Panels** section ticks the panels shown and lays a bar at the top or the bottom over the view; **Edit the layout**
lets you drag the panels by their tabs in the window itself. There too are the size of the buttons of the bar of tools,
its lines, where its buttons stand and its opacity. The buttons of each workbench's bar are arranged under **Buttons of
the bar**, one fold per workbench. More in [The layout of the panels](general/15-layout).

Only what you moved is remembered; everything else is taken as it comes, so a panel added in a later
version turns up in its own place instead of going missing.

If it comes out wrong, press **Restore the standard layout** and everything goes back.
