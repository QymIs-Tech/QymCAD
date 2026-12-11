# qymcad-cam

Layer: 4 modules

## Owns
The data of the Machining: what the CAM keeps of a document and the pure check and write of every change of it. A
`CamSection` holds the parts brought in, each a copy of a body of the CAD (`ImportedPart`): where it came from
(`PartSource`: the component and the body), the name of its part when it came, its `Fingerprint` (the recipe key of
the node that left the body and the digest of its exact shape), how many times it was brought in and where its part
stood in the world of the CAD when it last came (its copy is laid there). Its invariants -
one part per body of the CAD, ids never given twice, one side file per copy named by `copy_name` - are held by `apply`,
the one door that changes a section. An operation (`CamOp`: bring bodies in as one step, bring one in again, take one
out) is checked and applied purely and gives the change of the add-on's section of the document (its main bytes and
the side files it puts and drops), so the Machining runs it as one undo step. `drift` tells a part changed in the CAD
from one only rebuilt, from its fingerprint and what is seen of its source now. The main bytes of the section carry a
version of their own (`SECTION_VERSION`), so a change of the CAM's data never raises the schema of the document.
Every refusal is a `CamRefusal` said in words.

## Doors
- `CamSection`, `CamSection::parts`, `CamSection::part`, `CamSection::part_of`, `CamSection::next`, `PartEntry`, `ImportedPart`, `PartCopyId`, `PartCopyId::raw`, `PartSource`, `copy_name` - the section's data and the name of the side file of a copy
- `CamOp`, `ImportAsk`, `ReimportAsk`, `RemoveAsk`, `Bring`, `CopyHeld`, `check`, `apply`, `Applied` - the operations of the section, checked and applied purely into a change of the add-on's section; a copy not taken yet is judged by its sources and not applied
- `Fingerprint`, `Drift`, `Seen`, `drift` - whether a part changed in the CAD since it was copied, or was only rebuilt
- `read_section`, `write_section`, `SECTION_VERSION` - the main bytes of the section, with their own version
- `CamRefusal` - why, in words

## Must not
- depend on the kernel, the session, a workbench or the interface: the shape bytes come in as values, the refusals go
  out as phrases
- change a section other than through `apply`
- raise the schema of the document: the section's own version moves instead
