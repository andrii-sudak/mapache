# Editing

English · [Español](es/editing.md)

Mapache has no modes: what you do with the mouse decides whether you select,
move, draw or pan. Edits keep ways really connected (shared nodes), not just
touching.

![The main window: a road selected, the tools beside the map, its fields and tags on the right, the layers on the left](images/editing.jpg)

## The window

The **left panel** (⌘B) has tabs for Layers, View, Issues, Changes and
History. In **Layers**, data, reference and imagery layers share one list: eye
to show or hide, double-click to rename, trash to delete, right-click for
more. The **right panel** (⌥⌘B) shows the selection's properties; ⌘\\ toggles
both. The tools that fit the selection stand in a column at the map's top
left; hovering one, there or in the radial menu, previews its result. The
**command bar** (⌘K) searches actions, presets, places, coordinates
(`19.43, -99.13`), tag queries (`highway=residential name~mayor`) and ids
(`w123`, downloaded if not loaded).

## Selecting and moving around

| Gesture | Effect |
| --- | --- |
| Click / Shift+click | Select / add to the selection |
| Drag on an object | Move it (or the whole selection) |
| Drag on empty / Alt + drag on empty | Box select / lasso select |
| Right or middle drag, Space + drag, arrow keys | Pan |
| Wheel, two-finger scroll, pinch | Zoom at the cursor |
| F / Home / Z | Frame the selection / all data / a rectangle you drag |
| Right click | Radial menu with the tools for what is under the pointer |

## Drawing

- **Double-click** on empty map starts a way (double-click a way's end to
  continue it). Clicks add nodes, snapping to nodes and ways; **Enter**, **Esc**
  or the last node finishes, the first node closes it.
- While drawing, **Shift** turns in 15° steps and **typing a length** in
  meters places the next node that far. With your last two nodes on an
  existing way, **F** adds that way's next node (Follow line).
- **Drag a node** onto another to merge them, onto a way to make a junction;
  **Alt** places it freely, **Shift** slides it along its way. Drag the dot
  mid-segment of a selected way to add a node.
- **Buildings**: B, then click a corner, the next corner and the width.

## Working on an area

- **Download Area… (D; ⇧⌘D in the menu):** drag a rectangle, Enter downloads.
  The bar chooses the server (the development server by default, or
  OpenStreetMap) and **Whole relations**. Downloads merge into the active
  layer without overwriting your edits; the map is hatched outside them.
- **Download with a query** (File menu, Layers → Add): only what matches, such
  as `highway=bus_stop` or `building -addr:housenumber`.
- **Update Data** / **Update Selection** (File menu) fetch newer versions of
  what you haven't touched; **Download Parent Ways and Relations** what uses
  the selection, before editing at the edge of the downloaded area.
- **Reference layers (⌘⇧O):** GeoJSON, KML, KMZ or Shapefile. Click a polygon
  for **Download OSM data inside**, a line for **Download along**.
- A layer uploads only to the server its data came from. Right-click a layer
  → **Merge into the active layer** to combine two.

**Copy and paste:** ⌘C copies the selected objects and their tags; ⌘V pastes
them as new objects at the pointer, ⌥⌘V where they were (to move data between
layers), ⇧⌘V only the tags onto the selection.

## Tools

- **Connecting:** Join at crossings (Shift+J), Extend to next way (X), Trim
  overshoot (Shift+T), Connect loose ends, Merge nodes, Disconnect (G).
- **Shapes:** Parallel way, Simplify way, Rotate, Scale, Mirror, Create
  circle, Extrude, Distribute nodes, Make perpendicular, Duplicate (⇧D).
- **Areas:** Join areas, Split area, Create multipolygon (⇧M), Update
  multipolygon.
- **Other:** split, combine, Extract point (E), Purge (drops objects from the
  layer without deleting them on OSM).

They are in the tool column, the radial menu, the Tools menu and ⌘K. Those
with settings run at once with the last values; the **Adjust** panel under the
scale bar changes them and redoes the tool live.

## Relations and history

- **Relations**, under each data layer in Layers, lists them as a tree: click
  to select, double-click to frame, the focus button to show only that one. A
  selected relation lists its members (edit roles, reorder, **Sort members**),
  gaps marked in red; any object offers **Add to relation…**.
- **Edit history** (left panel, clock tab): this session's edits; click one
  to go back or forward to it. **History** (H): every version of the selected
  object on openstreetmap.org.
- The properties' header shows length, area and perimeter, or coordinates.
  The validator is in [Checking and uploading](checking-and-uploading.md).
