# Ontologies (module)

English · [Español](../es/modules/ontologies.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

An **ontology pack** describes kinds of things (classes, such as Sidewalk ⊂
Footway) and what each should carry; Mapache checks objects against the
packs you turn on. Turn it on in Settings → Modules → Ontologies, where its
packs are managed too (each starts off).

- **Get packs** from the catalog (Mapping basics, OpenSidewalkMap's pathway
  ontology, the
  [OpenSidewalks Schema](https://github.com/OpenSidewalks/OpenSidewalks-Schema)…),
  from an address or a file, or make one from the OSM wiki or the presets.
  A pack whose licence isn't open is installed only once you accept it.
- **Check an object**: the **Ontologies** panel shows its classes per pack
  and what doesn't fit, with the pack's reasons (a missing key, a value out
  of range, a crossing without kerbs…). For objects you edit, they also
  appear in the Issues tab, under the pack's name. Fixes are offered only where unambiguous, and
  nothing is written until you click.
- **Check an area**: the **Conformance** tab (left panel) checks all data,
  the view or the selection: per class, the share that fits and the keys at
  fault. Click a number to select its objects.
- **Accessibility ratings**: OpenSidewalkMap's pack rates objects for a
  pedestrian, a wheelchair user, a blind or low-vision pedestrian and an
  older or reduced-mobility one. View → "Accessibility for" a profile
  colours ways and points by level. Ratings are never issues.

![A crossing selected: the Ontologies panel names its class in the pack](../images/ontologies.jpg)

A pack is a target schema: "doesn't fit" isn't "wrong", and no rating is
no proof that a way is fine. To write a pack, see
[`ontologies/README.md`](../../../ontologies/README.md).
