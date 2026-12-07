# Analysis (module)

English · [Español](../es/modules/analysis.md)

> [!NOTE]
> **Early development.** This module works, but is still evolving and
> may change.

Measure the quality and completeness of your loaded data to spot where
mapping effort is most needed. The module is read-only and never alters
your data. Enable it in **Settings → Modules → Analysis** to add the
**Analysis** tab to the left panel.

## Running an analysis

Choose a scope beside **Analyze** — all loaded data, the current view,
the selection, or everything inside a selected area (a boundary
relation, multipolygon, or closed way). Analysis runs in the background
while you continue editing and reports:

- **Overview**: object counts, errors and warnings, untagged objects,
  and edit age distribution.
- **Issues**: validator and pack issues grouped by code across all
  loaded data (not just objects you edited).
- **Classes**: for each class defined by your enabled
  [ontology packs](ontologies.md), shows total objects, objects that
  violate the pack's rules, objects missing expected keys, and which
  keys are missing. Each pack collapses cleanly, and fully conforming
  classes fold into their own summary line.
- **Quality elements and accessibility ratings**: per-element quality
  summaries and accessibility breakdowns by user profile (from level 0
  optimal through level 4 impassable).

Clicking any count selects those objects so you can step through them
one by one using the previous/next buttons at the top of the tab — each
object is framed on the map while the right panel shows what it lacks.

## Heatmap and coverage gaps

- **Heatmap**: click the button beside **Export** and **Compare** to
  overlay a grid shaded by any metric (object count, share with issues,
  missing keys, share violating class rules, untagged objects, median
  age, etc.) — darker cells indicate more work remaining. The grid
  updates live as you edit. Clicking a cell selects its objects
  (`⇧` + click adds another cell); while active, dragging pans the map.
  Use **Opacity** to see the map beneath. Packs with accessibility
  ratings add one metric per profile (such as *Unfavorable or worse:
  Wheelchair user* — the share rated level 2 or worse, or impassable).
- **Coverage gaps**: highlights places likely missing from OSM for you
  to inspect (never flagged as validator errors): residential areas
  without buildings, streets without addresses, streets with a side
  lacking any sidewalk information, and features in an open reference
  layer with no nearby matching OSM object. Step through them on the
  map; click `×` to clear.

## Exporting and comparing

- **Export**: saves results as JSON, CSV, or GeoJSON. Exporting *Objects
  with their classes (GeoJSON)* writes every object evaluated by active
  packs along with its classes, conformance status, missing/failing
  keys, and per-profile accessibility ratings — ready to open in QGIS or
  share with a mapping project.
- **Compare…**: loads an earlier JSON export of the same area and shows
  what changed since then above the overview (object counts, issues by
  type, and per-class conformance and completeness). Run **Analyze**
  again as you map to watch your progress; click `×` to clear the
  comparison.

![The Analysis tab after Analyze: the overview, the issues by kind, and the grid shading the map by how incomplete it is](../images/analysis.jpg)

> [!TIP]
> Completeness metrics require the [Ontologies](ontologies.md) module
> and a pack defining classes and expected tags. The catalog's **Mapping
> basics** pack covers streets, buildings, addresses, shops, crossings,
> and bus stops — and only reports informational completeness, never
> warnings.
