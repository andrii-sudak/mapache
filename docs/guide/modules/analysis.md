# Analysis (module)

English · [Español](../es/modules/analysis.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

Measures how complete and good the loaded data is, to find what to map
next. It only reads. Turn it on in Settings → Modules → Analysis; it adds
the **Analysis** tab to the left panel.

- Choose in the list beside **Analyse** what to measure: all data, the
  view, the selection or what lies inside an area (select a boundary, a
  multipolygon or a closed way). It runs in the
  background while you edit and shows an **Overview** (counts, errors and
  warnings, untagged objects, age of last edits), **Issues** by code
  (what the packs find counts on all the data, edited or not) and
  **Classes**: per class of the enabled ontology packs, its objects, those
  that don't fit the pack, those without every key they should carry, and
  the keys at fault. Each pack folds; the classes where all fit wait in
  a folded line of their own. Then the quality elements and the accessibility
  ratings. Every number selects its objects, and then lets you go
  through them one by one (previous and next, at the top of the tab):
  each is framed and selected, and the right panel says what it lacks.
- **Heatmap**, the button beside Export and Compare, turns on a grid
  under the data that shades one measure per tile
  (objects, share with problems, keys lacking, share that doesn't fit its
  class, untagged, median age…);
  darker means more to do. It follows your edits. Where it has cells, a
  click picks a cell, which selects its objects (Shift+click adds them);
  the objects under it can't be picked one by one there, and a drag
  moves the map. **Opacity** sets how much of the map shows through. A pack with
  accessibility ratings adds one choice per profile ("Unfavorable or
  worse: Wheelchair user"): the share of the objects that profile rates
  at level 2 or worse, or can't pass.
- **Coverage gaps** finds places probably not mapped yet, to check:
  residential areas without buildings, streets without addresses, streets
  with a side nothing says of (no sidewalk tag, no sidewalk drawn along
  it), features of an open reference layer with nothing in OSM near.
  They're marked on the map to go through one by one; the x clears them.
- **Export** saves what was measured (JSON, CSV or GeoJSON). Objects with
  their classes (GeoJSON) writes each object a pack says something about,
  with its classes, whether it fits, the keys at fault and its level per
  profile, to open in QGIS or share with a project.
- **Compare…** reads a JSON export made earlier of the same area and lists,
  above the overview, what changed since: objects, problems, issues per
  kind, and per class those that don't fit or are incomplete. Analyse again
  to see your work count; the x stops comparing.

![The Analysis tab after Analyse: the overview, the issues by kind, and the grid shading the map by how incomplete it is](../images/analysis.jpg)

Tip: Completeness needs the Ontologies module and a pack with such classes.
The catalog's **Mapping basics** covers streets, buildings, addresses,
shops and more, and only adds information, never warnings.
