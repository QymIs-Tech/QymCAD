# Thread

![An M30×3.5 thread over 40 mm: a real cut profile, not a drawn spiral.](img/part-thread.png)

A real helical groove is built: it shows in a section, it goes out to STEP and STL, a pair can be checked for fitting
together. The price is rebuild time — so a thread usually goes last.

## How to do it

1. Press **Thread** and click a round face - the outside of a shaft or the wall of a hole; a click on the rim edge
   works too. **Kind** in the bar sets itself by the face: **External** on a shaft, **Internal** in a hole.
2. In the bar choose the **Standard**: **M** (metric ISO, 60°), **Tr** (trapezoidal, 30°), **ACME** (29°), **Rd**
   (round, DIN 405), **Stop** (buttress, 7°/45°) - the full name shows under the pointer - or **Custom**.
3. Set the **Nominal Ø** - to match the face - the **Pitch** (0 takes the pitch of the standard) and the **Length**.
   The bar shows what the standard makes of it - pitch, d2, d3, depth - and the diameter the geometry really has. A
   **Custom** thread also takes the **Profile angle** and the **Thread depth**.
4. If needed: **Fit clearance**, **Starts**, **Left-hand**; in the section **Roundings** - **Crest fillet** and
   **Root fillet**; in the section **The ends** - **Lead-in run-out** and **Lead-out run-out**.
5. **Enter** applies, **Esc** cancels.

The hint at the bar names the counterpart thread: the same standard, size, pitch, starts, hand and fit - only the
side differs. The fit is one value for the pair: it thins the external thread and thickens the internal one.

## Auger - the same button, another mode

**Auger** in the bar builds a **helical flight on a shaft** - the one that is welded on, not a groove that is cut: a
thread takes material away, an auger adds it. At the geometry you set the **Outer Ø**, **Pitch**, **Length**, **Flight
thickness**, **Edge fillet**, **Taper at the start** and **Taper at the end**, and in the bar **Starts** and
**Left-hand**. Conveyors and extruders are made so. A double click on an auger in the timeline opens it in this tool.

## If it did not work

The program refuses in words before **Enter**:

- "A thread ... mm long is longer than the cylinder" - shorten the thread to the length of the face.
- "A thread of ... does not fit a face of ..." - choose the size by the face, or the face by the size.
- "Thread depth ... is at or beyond the radius" - the pitch is too coarse for such a diameter.
- "An inner thread is cut in a hole" - an internal thread was asked on a shaft: click the face of a hole, or choose
  **External**.
- "A clearance of ... does not fit this pitch" - the clearance was cut down to what the pitch holds; take a coarser
  pitch, or turn the shaft down by the rest.
- "The groove is ... wide and the pitch is only ..." - the turns overlap: reduce the depth or raise the pitch, as the
  words say.
- "The outer diameter ... is not larger than the shaft" - an auger's flight must stand out of the shaft.
- "The helical feature could not be built" names the step that failed: change the pitch, the depth or the profile.
