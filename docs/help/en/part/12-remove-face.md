# Remove face

A feature of the part — a hole, a boss, a pocket — is taken away with its faces, and the neighbouring faces extend and
meet each other.

![Before and after: the hole goes away with its face, and the neighbouring faces close up by themselves.](img/part-remove-face/)

## How to do it

1. Press **Remove face** and click the faces of the feature — all of them: for a hole the cylinder (and the bottom if it
   is blind), for a boss its side and top. Faces selected before the command are taken at once;
   the bar counts them, **Faces: N**.
2. **Enter** applies, **Esc** cancels.

## What it is for

Above all — to **simplify someone else's geometry**. A STEP file arrives with threads, tiny fillets
and manufacturing holes, and all you need is the envelope for layout. It has no history and nothing
to roll back: a detail can only be removed together with its faces.

The second use is taking away what should not be in the model: a hole for an old fastener, a pad from
a previous revision.

## If it did not work

- "After removing the faces the body could not be closed" - the neighbouring faces do not extend to meet. Remove a
  whole feature at once (a hole with its bottom, a boss with its top), or fewer faces.
- "No face was removed" - the body came back with as many faces as before. Select the faces again.
- The faces are held to one body: a face of another body starts nothing. Remove the faces of each body in an operation
  of its own.
