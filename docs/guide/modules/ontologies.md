# Ontologies (module)

English · [Español](../es/modules/ontologies.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

A pack can describe kinds of things (classes, such as Sidewalk ⊂
Footway) and what each should carry; Mapache checks objects against the
packs you turn on, in Settings > Packs (see
[Packs](../checking-and-uploading.md#packs)). This module, turned on in
Settings > Modules, adds what goes beyond checking: it converts
ontologies written in OWL + SHACL or JSON Schema into packs, shows an
object's classes, exports packs, rates accessibility, and makes packs
from the OSM wiki or the presets.

- **Get ontologies** from the catalog in Settings > Packs (OpenSidewalkMap's pathway
  ontology, the
  [OpenSidewalks Schema](https://github.com/OpenSidewalks/OpenSidewalks-Schema)…),
  from an address or a file, or make a pack from the OSM wiki or the presets.
  A pack whose licence isn't open is installed only once you accept it.
- **Build on a pack** for a project of your own: a pack can extend
  another (add classes, ask more or less of a class) without copying it,
  and keeps getting its updates. Settings shows what each pack extends;
  with both on, the base is checked inside the extension. How to write
  one: [`packs/README.md`](../../../packs/README.md). A pack
  added from a file is installed again each time you save that file, so
  you see each change while you write it.
- **Check an object**: the **Ontologies** panel shows its classes per pack
  and what doesn't fit, with the pack's reasons (a missing key, a value out
  of range, a crossing without kerbs…). It also names classes the
  object nearly belongs to and the tag each one misses (a footway with
  no `footway=sidewalk` isn't a sidewalk). For objects you edit, they also
  appear in the Issues tab, under the pack's name. Fixes are offered only where unambiguous, and
  nothing is written until you click.
- **Check an area**: with the [Analysis](analysis.md) module on, its tab
  measures all data, the view, the selection or what lies inside a
  boundary: per class, the objects that don't fit, those lacking keys,
  and the keys at fault. Click a number to select its objects.
- **Accessibility ratings**: OpenSidewalkMap's pack rates objects for a
  pedestrian, a wheelchair user, a blind or low-vision pedestrian and an
  older or reduced-mobility one. View → "Accessibility for" a profile
  colours ways and points by level. Ratings are never issues.

![A crossing selected: the Ontologies panel names its class in the pack](../images/ontologies.jpg)

A pack is a target schema: "doesn't fit" isn't "wrong", and no rating is
no proof that a way is fine. To write a pack, see
[`packs/README.md`](../../../packs/README.md).
