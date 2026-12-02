# Analysis (module)

English · [Español](../es/modules/analysis.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

Measures how complete and good the loaded data is, to find what to map
next. It only reads. Turn it on in Settings → Modules → Analysis; it adds
the **Analysis** tab to the left panel.

- **Analyse** all data, the view, the selection or what lies inside an area
  (select a boundary, a multipolygon or a closed way). It runs in the
  background while you edit and shows an **Overview** (counts, errors and
  warnings, untagged objects, age of last edits), **Issues** by code and
  **Completeness**: per class of the enabled ontology packs, how many
  objects carry the keys they should. Every number selects its objects.
- **On the map**, a grid under the data shades one measure per tile
  (objects, share with problems, keys lacking, untagged, median age…);
  darker means more to do. It follows your edits.
- **Coverage gaps** finds places probably not mapped yet, to check:
  residential areas without buildings, streets without addresses, features
  of an open reference layer with nothing in OSM near.
- **Export** saves what was measured (JSON, CSV or GeoJSON).

![The Analysis tab after Analyse: the overview, the issues by kind, and the grid shading the map by how incomplete it is](../images/analysis.jpg)

Tip: Completeness needs the Ontologies module and a pack with such classes.
The catalog's **Mapping basics** covers streets, buildings, addresses,
shops and more, and only adds information, never warnings.
