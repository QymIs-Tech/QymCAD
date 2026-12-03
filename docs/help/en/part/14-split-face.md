# Split faces

Click a plane, a datum or a face, set the offset, press Enter. The command cuts a **surface**, not
material: there was one face, now there are two in the same plane. The body stays whole and nothing
falls off.

![A block whose side faces are split along a plane: each became two faces in the same plane, and the body is still one.](img/part-split-face.png)

## What it is for

- Painting part of a surface a different colour or giving it a different finish.
- Setting a **machining region**: milling a piece of a plane rather than all of it.
- Getting a face for a draft or a shell where there were no edges.
- Giving a sketch or a joint an anchor exactly where it is needed.

## What cuts it

A plane, a datum or another flat face; a curved face is refused. With a base or a datum plane, also click the body.
A face of the body itself divides nothing at offset 0: type an offset. A plane that crosses none of the faces is
refused: "This plane does not divide the faces — offset it or pick another". The cut line stays tied to whatever cut
it: move the datum and the line follows.

## Do not confuse it with “split body”

[Split body](part/13-split-body) turns one body into two. Here there is one body and two faces: once
the part you wanted can be selected on its own, it is worked with like any other face.
