<div align="center">

<img src="assets/logo.png" width="112" alt="QymCAD">

# QymCAD

**A parametric associative CAD on a B-rep kernel**

Sketch → part → assembly. One program, one project file, no cloud and no subscription.

[cad.qymis.tech](https://cad.qymis.tech)

**English** | [Русский](README.ru.md) | [Українська](README.uk.md) | [Қазақша](README.kk.md)

<img src="docs/screenshots/01-assembly.png" width="900" alt="A CNC machine assembled in QymCAD: components, joints and their degrees of freedom">

</div>

## What it is

QymCAD is a desktop CAD for mechanical parts and assemblies: housings, brackets, mechanisms, printed
and milled work.

A sketch becomes a solid by extruding, revolving or sweeping; the solid takes holes, fillets, a shell,
patterns. Parts come together into an assembly through joints — revolute, slider, rigid. The model is
parametric: change a dimension in any operation and everything below it in the timeline rebuilds, the
assembly included.

The geometry is exact and solid (B-rep), computed by the [OpenCASCADE](https://dev.opencascade.org/)
kernel — the same one FreeCAD runs on. Hence precise surfaces instead of meshes, correct fillets and
exchange through STEP with other CAD systems.

The interface is available in English, Kazakh, Ukrainian and Russian.

## Status

A development build. The program works and is fit for real parts, but it is updated daily.

- **Documents of earlier versions open.** A file saved by 0.1.1 is brought forward to the current format
  when it is opened, and the program says so; a file saved by a newer version is refused with a message
  saying so.
- **There is no CNC (CAM) module in this version.**
- **The macOS build is not signed by Apple.** It is signed and whole, but with a certificate Apple did not
  issue, so on the first launch macOS says it cannot verify the app and refuses to open it. It is allowed
  once, with the "Open Anyway" button in System Settings -> Privacy & Security; the steps are in the notes
  beside the app.

## Features

**Sketching.** Lines, rectangles, arcs, circles, ellipses, splines, polygons, slots, points, text.
Constraints and dimensions are solved together; dimensions are parametric (`w/2`, `sin(a)`). Construction
geometry, the projection of a body's edges and faces into the sketch, mirror and linear, circular and
along-a-path patterns, corner fillets and chamfers, offset, trim, extend and break, move, copy and rotate.

**Parts.** Extrude, revolve, sweep, loft, fillet (including a variable radius set at vertices),
chamfer, shell, draft, holes (plain, counterbored, countersunk), thicken, patch, stitch, trim, split
of faces and of a body, face copy and face push, remove face, offset surface, linear and circular
patterns, mirror, booleans, and the primitives: box, cylinder, sphere, cone, torus, prism. Threads are
built from a real helical profile with run-outs. Datum planes, axes and points; a section view and a
measure tool; a mesh brought from a file can be turned into exact surfaces.

**Assemblies.** Parts and sub-assemblies, joints (rigid, revolute, slider, cylindrical, planar, ball,
pin-slot, parallel), limits and drives with the motion played over its range, degrees of freedom,
mates (midway between two walls, tangent, a group held in place), relations (gears, rack and pinion,
screw, linear), linear and circular patterns of components, mirror, an interference check. A sketch can be
placed on the face of a neighbouring part as an associative reference: change the neighbour and the
dependent part rebuilds.

**Exchange.** STEP and IGES (import and export), the meshes STL, OBJ, PLY, glTF/GLB, 3MF and AMF
(import and export), DXF and SVG (import and export of sketches). Either the whole project or a single
part or sub-assembly picked in the tree can be written out.

**A library of standard parts** in categories (motors, boards, extrusion profiles and more), and any
part can be saved into it.

## Installation

The builds are in [Releases](../../releases). No extra libraries are needed: OpenCASCADE and the
dependencies are inside the package.

**Windows 10/11 x64** — the installer `qymcad-*-x64.msi`, or the portable `qymcad-*-win64.zip`: unpack it
anywhere and run `qymcad.exe`.

**Linux** — `qymcad-*.AppImage`, a single file. Requires glibc 2.35 or newer: Ubuntu 22.04+,
Debian 12+, Fedora 36+, Arch.

```bash
chmod +x qymcad-*.AppImage
./qymcad-*.AppImage
```

**Nix (community-supported)** — run QymCAD directly from the repository:

```bash
nix run github:QymIs-Tech/QymCAD
```

Install it into the current profile with `nix profile install github:QymIs-Tech/QymCAD`. The `packages.qymcad`
output can also be added to a NixOS or Home Manager flake configuration.

**macOS 12+** — for Apple Silicon (M1 and later) `qymcad-*-macos-arm64.dmg`, for Intel
`qymcad-*-macos-x86_64.dmg`. Open the disk image and drag QymCAD onto Applications. The first launch is refused
once, because the build is not signed by Apple: press "Open Anyway" in System Settings -> Privacy & Security.
The `README` folder beside the app walks through it step by step, in every language of the program.

## Help

The built-in help opens with **F1** or from the Help menu, in the program or in the browser as the
settings say. The articles, with illustrations, live in [`docs/help`](docs/help).

## Project files

A document is saved as `.qcad`, a part of the library as `.qpart`. The file carries the number of its
format: a document of an earlier version is brought forward step by step when it is opened (saving it
writes the current format), and a document of a newer version is refused with a message rather than
read wrong.

## Building from source

With Nix, `nix develop` provides Rust, OpenCASCADE and the tools used to check the Nix code.

Linux — `just pkg-linux`, Docker required. Windows — MSVC with the kernel built from source. macOS — the
kernel from source as well, then `packaging/macos/bundle.sh`. The details are in
[`packaging/README.md`](packaging/README.md).

The kernel is our fork of OCCT 8.0.1 ([QymIs-Tech/OCCT](https://github.com/QymIs-Tech/OCCT): OCCT with the
patches QymCAD needs), built from source with the `cmake` line given in
[`packaging/README.md`](packaging/README.md#the-kernel). A package of OCCT from a system differs in ways that matter: it
lacks our patches; another version (the program is written and tested against the fork; another version gets a warning
at the build);
`BUILD_RELEASE_DISABLE_EXCEPTIONS` left at `ON` (OCCT's own checks are compiled out, and a degenerate input is no longer
refused); signals not converted (`OCC_CONVERT_SIGNALS`; a fault inside OCCT then closes the program instead of being
refused).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

The code is distributed under [AGPL-3.0-or-later](LICENSE): a fork and any derived build stay under
the same licence with open sources.

The OpenCASCADE kernel comes under LGPL-2.1 with an exception and is linked dynamically; the fonts
and the icons come under licences of their own. All of it is listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), and that file is placed beside the program in every
package.

---

**QymIs Tech** — [qymis.tech](https://qymis.tech). Author: Denis Kazachenkov.
