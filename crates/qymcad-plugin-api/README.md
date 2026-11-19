# qymcad-plugin-api

Layer: 7 plugins

## Owns
The WIT package `qymcad:plugin@0.1.0`: the one description of what a plugin may ask of the program and what it may
answer. No Rust code: the host (`qymcad-plugin-host`) and the guest SDK (`qymcad-plugin-sdk`) both generate their side
from this folder, so the two sides cannot disagree.

## Doors
- `wit/worlds.wit` - the world `plugin`: every interface a plugin may import and the three it exports
- `wit/types.wit` - the shapes every interface shares: codes, geometry, ids of records, phrases, refusals, values
- `wit/requests.wit` - the changes of the document a plugin may ask for, a stable subset of the program's requests
- `wit/doc-read.wit` - reading the document (the document-read grant)
- `wit/doc-ops.wit` - changing the document (the document-write grant): one request as one undo step
- `wit/ui-types.wit`, `wit/ui.wit` - what a plugin puts on screen, as data: tools, commands, panels, cards (the ui grant)
- `wit/hooks.wit` - the exports: `lifecycle` (start, wake, stop), `tools` (the tool hooks), `bench` (a workbench's hooks)
- `wit/words.wit` - turning phrases into the person's words (the words grant)
- `wit/net.wit` - HTTP to the network and to the local machine (the net and net-local grants)
- `wit/log.wit` - writing to the program's diagnostic journal (the log grant)

## Must not
- hold code: a type or a function written in Rust beside these files is a second description of the package
- hand a plugin a door to the kernel, the window or the files of the person outside the grants above
