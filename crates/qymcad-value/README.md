# qymcad-value

Layer: 1 value

## Owns
What a number the person types means, and how a number is shown back. A `Formula` is parsed once into a private tree (numbers with units typed after them, names, constants, the four operations, powers and built-in functions) and every question on it works on that tree: its value against the names of a `Scope`, whether it is a plain number, the names it reads and whether it mentions one, renaming a name, whether the units typed fit the quantity of the field, and a formula moved by a number or turned to the other side with its names kept; `Formula::literal` is the one stored text of a number the program writes. It owns `Ident`, the one identifier rule (and the word at the caret for completion), `Code`, the one grammar of a stored code (a tool, a command, a slot, a field, a workbench, a key area) checked when made or when the program is built, the declared shape of a value field (`Quantity`, `NumberKind`, `ZeroRule`, `Range`, `ValueSpec`) with the one judge of a number against it, the `Limits` table of the program's sizes, the person's number style (the decimals of a length in millimetres and of an angle in degrees, the program having no unit to switch to, as released) with the one display of a number by its quantity, and the checked casts of a float to an integer for a coordinate grid and for a count. A function that reads, checks or shows a number the person sees comes here.

## Doors
- `Formula::parse`, `Formula::text` - formula text into a tree, once, and the text as typed (a stored text that does not read keeps the file open: it is kept and every evaluation answers its error); a comma between two digits with no parenthesis open is a decimal comma (`40,5` is 40.5), inside one it separates arguments
- `Formula::eval`, `Scope` - the value of a formula with its names read from a scope
- `Formula::as_literal`, `Formula::bare_number` - whether the formula is a plain number, and with no unit typed after it
- `Formula::names`, `Formula::mentions`, `Formula::renamed`, `Rename` - the names a formula reads, whether it reads a whole name, every name renamed
- `Formula::units_fit` - whether every unit typed measures what its place takes (a length, an angle in `sin`)
- `Formula::literal` - the one stored text of a number the program writes: at most four decimals, no trailing zeros, never `-0`
- `Formula::plus_literal`, `Formula::negated` - a formula moved by a number or turned to the other side, its names kept
- `Ident::new`, `Ident::readable`, `Ident::as_str`, `caret_word`, `CaretWord` - the one identifier rule shared by the tokenizer, mentions, renaming and completion, and the nearest readable name to a text the rule refuses (a name an old file held)
- `Code::new`, `Code::is_code`, `Code::fixed`, `code!`, `CODE_LIMIT` - the one grammar of a stored code, checked when made or when the program is built
- `ValueSpec::judge`, `ValueSpec`, `Quantity`, `NumberKind`, `ZeroRule`, `Range::new` - what a value field takes, declared once, and the one judge of a number against it
- `ValueSpec::held` - a number a gesture moves (a handle dragged, a step of a settings row) held to the spec: an end of the range, or zero where zero is a point
- `Limits` - the table of the program's size limits (formula, file and component depth, sketch length, pattern instances, thread turns, the depths and counts a file reader takes), each with the reason for its value
- `shown_value` - a number rounded as it is shown, by the rounding of `format_value`: what a number dragged into a field holds
- `clock_digits` - a time as a clock reads it (`2:05`, `1:02:05`): the one way a length of work is shown
- `format_value`, `DisplayNumber` - THE display of a number by its quantity in the person's style: the digits and the unit key
- `plain_digits` - the digits of a number of no quantity (a count in a message, a volume, a scale)
- `NumberStyle`, `unit_key`, `shown_per_stored` - the decimals of a length and of an angle; the unit written after a number of a quantity (mm, degrees, per cent, mm/min, turns per minute, seconds); how many shown units one stored unit holds (a hundred per cent in a share)
- `LengthUnit`, `LengthUnit::typed`, `Decimals::new` - a unit a length may be typed with after its number (`1in`), read into millimetres, and how many decimals a shown number has
- `grid_cell`, `CellSide` - the checked float -> integer cast of a coordinate to its cell of a grid
- `count_of`, `CountRange` - the checked float -> integer cast of a formula's value to a count
- `steps_of`, `Stride` - the fewest steps no wider than a step that cover a span: passes of a depth, pieces of an arc
- `real` - a count as a float, for a mean, a share or a step: the one integer -> float conversion of a count
- `count32` - a count or a place as a `u32`, held at `u32::MAX`: the one narrowing of a count for a record, a report or
  a buffer of the graphics card
- `ExprError`, `IdentError`, `CodeError`, `LimitError` - why a formula, a name, a code or a number was not taken; each says itself through `Said`

## Must not
- decide what a number means by `str::parse::<f64>` anywhere: callers use `Formula`
- write words for the person: every refusal (`ExprError`, `IdentError`, `LimitError`) says itself through `Said`
- depend on egui, eframe, wgpu, `qymcad-words` or a crate of a higher layer
- hold a global or start a thread
