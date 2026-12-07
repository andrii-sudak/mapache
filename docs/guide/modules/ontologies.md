# Ontologies (module)

English · [Español](../es/modules/ontologies.md)

> [!NOTE]
> **Early development.** This module works, but is still evolving and
> may change. Check what it does before you upload.

Packs can define feature classes (for example, `Sidewalk ⊂ Footway` —
meaning every sidewalk is a specialized kind of footway) and the tags
expected for each class. Mapache checks your objects against any packs
you turn on in **Settings → Packs** (see
[Packs](../checking-and-uploading.md#packs)).

Enabling the **Ontologies** module in **Settings → Modules** adds
everything beyond basic rule checking: converting ontologies written in
OWL + SHACL or JSON Schema into packs, inspecting an object's classes,
exporting packs, visualizing accessibility ratings, and generating packs
from the OSM wiki or presets.

## Getting and extending ontologies

- **Install from the catalog, a URL, or a file**: open **Settings →
  Packs** to install catalog ontologies (such as OpenSidewalkMap's
  pathway ontology or the
  [OpenSidewalks Schema](https://github.com/OpenSidewalks/OpenSidewalks-Schema)),
  load one from a URL or local file, or generate a pack from presets or
  from the OSM wiki (generating from the wiki requires downloading the
  offline wiki first in **Settings → Tagging → Tagging help**). Packs
  with non-open licenses require your confirmation before installing.
- **Extend an existing pack**: tailor a pack for your project without
  copying it — an extension pack can add classes, tighten or relax
  requirements on existing classes, and still receive updates from its
  base pack. **Settings → Packs** shows which pack each extension builds
  on; when both are enabled, the base runs inside the extension. Any
  pack loaded from a local file reinstalls automatically each time you
  save it, so you can see changes immediately while authoring. See
  [`packs/README.md`](../../../packs/README.md) to write your own.

## Inspecting objects, areas, and accessibility

- **Single objects**: the **Ontologies** panel in the right sidebar
  shows the selected object's classes in each enabled pack along with
  any unmet requirements (a missing key, an out-of-range value, a
  crossing without curbs, etc.). It also highlights *near misses* —
  classes the object almost qualifies for and the missing tag (for
  example, a footway without `footway=sidewalk`). For objects you edit,
  pack findings also appear in the **Issues** tab under the pack's name.
  Automatic fixes are offered only when unambiguous, and nothing is
  written until you click.
- **Whole areas**: with the [Analysis](analysis.md) module enabled, its
  tab summarizes conformance, completeness, and missing keys per class
  across all loaded data, the current view, the selection, or a
  boundary. Click any number to select those objects.
- **Accessibility ratings**: packs with accessibility profiles (such as
  OpenSidewalkMap) rate ways and points for pedestrians, wheelchair
  users, blind or low-vision pedestrians, and older or reduced-mobility
  pedestrians on a scale from optimal to impassable. Choose a profile
  under **View → Accessibility for** to color ways and points by rating
  (dashed where impassable). Ratings are informational and never appear
  as validator issues.

![A crossing selected: the Ontologies panel names its class in the pack](../images/ontologies.jpg)

A pack describes a target schema rather than universal OSM law: "doesn't
fit" doesn't automatically mean "wrong", and an unrated feature is not
proof that a way is accessible. To write or extend a pack, see
[`packs/README.md`](../../../packs/README.md).
