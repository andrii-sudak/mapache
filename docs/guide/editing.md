# Editing

English · [Español](es/editing.md)

Mapache has no modes: what you do with the mouse decides whether you select,
move, draw or pan. Edits keep ways really connected (shared nodes), not just
touching.

![The main window: a road selected, the tools beside the map, its fields and tags on the right, the layers on the left](images/editing.jpg)

## The window

The **left panel** (Ctrl+B / ⌘B) has tabs for Layers, View, Issues, Changes and
History. In **Layers**, data, reference and imagery layers share one list: eye
to show or hide, double-click to rename, X to close (the file stays),
right-click for more. The **right panel** (Ctrl+Alt+B / ⌥⌘B) shows the selection's properties;
Ctrl+\\ / ⌘\\ toggles both. The tools that fit the selection stand in a column
at the map's top left; hovering one, there or in the radial menu, previews its
result. The **command bar** (Ctrl+K / ⌘K) searches actions, presets, places,
coordinates (`19.43, -99.13`), tag queries (`highway=residential name~mayor`)
and ids (`w123`, or an openstreetmap.org address; one not loaded opens
**Download Objects** with it).

### Tag queries

The same language selects in the command bar, in **Select by tags**, in
the map filters, in your own rules and in a pack's conditions. Terms
separated by spaces must all hold; ` | ` or `OR` between them are
alternatives.

| Term | Matches |
| --- | --- |
| `building`, `-name` | has the key / lacks it |
| `highway=residential`, `highway=*` | that value / any value |
| `highway=footway\|path` | one of these values |
| `name!=Main`, `name~main` | another value or none / a value containing it (any case) |
| `surface!=asphalt\|concrete` | none of these values, or no value |
| `name!~main`, `ref!~/^A/` | no value containing it / matching it (or no value) |
| `ref~/^A-?\d+$/`, `ref~/^a/i` | a value matching a regular expression (`i`: any case) |
| `maxspeed>100`, `width<=1.2m`, `\|incline\|>8%` | numbers compared, in the unit written (no space before it) |
| `type:way`, `closed`, `untagged` | a kind of object / a closed way / no tags at all |
| `only:type,name` | no keys but these |
| `in:way`, `in:relation`, `in:type=route`, `-in:way` | a node of a way / a member of a relation (of one where that holds) / not so |
| `modified`, `new` | edited here / created here |

Values with spaces go in quotes (`name="Main Street"`); a quoted value
is taken as it is (`turn:lanes="left|through"` is one value). A regular
expression may hold spaces (`name~/  /` finds double spaces): it ends at
a `/` followed by a space or the end.

## Selecting and moving around

| Gesture | Effect |
| --- | --- |
| Click / ⇧ + click | Select / add to the selection |
| Drag on an object | Move it (or the whole selection) |
| Drag on empty | Box select, or pan (see below) |
| ⇧ + drag / Alt + drag (⌥ on macOS) on empty | Box select adding to the selection / lasso select |
| Right or middle drag, Space + drag, arrow keys | Pan |
| Wheel, two-finger scroll, pinch | Zoom at the cursor (two fingers can pan instead, see below) |
| + / − (= too) | Zoom in / out one level on the middle of the map |
| F / Home / Z | Frame the selection / all data / a rectangle you drag |
| Right click | Radial menu with the tools for what is under the pointer (a tool's name shows beside it; a click elsewhere, moving the map or Esc closes it) |

In Settings > Keyboard and mouse > Mouse and trackpad you choose what a drag on empty map
does: select with a box (the default) or move the map, as in iD. With Move
the map, a drag also moves the map while you draw a way, and ⇧ + drag
still selects. Two fingers on a trackpad can move the map too, instead of
zooming; then you zoom by pinching, or with Ctrl / ⌘ + scroll. The first time
two fingers zoom the map, Mapache offers this at the bottom of the map. Without
data, or with the layer hidden, a drag always moves the map.

Scrolling moves or zooms the map the way your system scrolls (on macOS,
System Settings > Trackpad > Natural scrolling). **Reverse the direction
on the map**, in the same place, turns it the other way for the map
alone, with two fingers, a wheel or Ctrl / ⌘ + scroll; pinching isn't
reversed.

## Drawing

- **Double-click** on empty map starts a way (double-click a way's end to
  continue it). Clicks add nodes, snapping to nodes and ways; **Enter**, **Esc**
  or the last node finishes, the first node closes it.
- While drawing, **⇧** turns in 15° steps and **typing a length** in
  meters places the next node that far. With your last two nodes on an
  existing way, **F** adds that way's next node (Follow line).
- **Drag a node** onto another to merge them, onto a way to make a junction;
  **Alt / ⌥** places it freely, **⇧** slides it along its way. Drag the dot
  mid-segment of a selected way to add a node.
- **Improving a way's shape** (as JOSM's Improve Way Accuracy, without
  leaving the selection): with the way selected, **Alt / ⌥ + click** on one
  of its nodes takes it out, and **Ctrl / ⌘ + click** on one of its
  segments adds a node there. Holding the key, the map shows what the
  click would do. A node other ways use only leaves this way; a node with
  tags of its own (a `source` or a `note` don't count) or in a relation
  isn't taken out, and the map says why. Some Linux desktops keep
  Alt + click for moving windows; there you can change it in the
  desktop's settings.
- **Buildings**: B, then click a corner, the next corner and the width.

## Working on an area

- **Download Area… (D; on macOS ⇧⌘D in the menu):** drag a rectangle, Enter
  downloads. The bar chooses the server (the development server by default, or
  OpenStreetMap) and **Whole relations**. Downloads merge into the active layer
  without overwriting your edits; the map is hatched outside them.
- **Download with a query** (File menu, Layers → Add): only what matches, such
  as `highway=bus_stop` or `building -addr:housenumber`, selected once it
  comes. Overpass QL works too: `{{bbox}}` stands for the area (and
  overpass-turbo's `{{center}}` and `{{geocodeArea:…}}`), and it ends with
  `out meta;` so the objects can be edited. **Count** says how much a query
  would bring; **Recent** and **Saved** keep your queries; **Update Data**
  runs the layer's queries again. If Overpass is slow, pick another instance
  in Settings > Services (**Test the instances** shows which answers fastest).
  When the instance you chose is busy, Mapache sends the query to the other
  public instances; to keep your queries on the one you chose, turn off **If
  it's busy, try the other public instances** there.
- **Download Objects** (File menu, Layers → Add): objects by their ids, as
  you paste them: `n123, w45, r6`, `way/45` or openstreetmap.org addresses,
  each with its type. It shows what it understood before downloading, and
  can bring relations with their members (and, under **Sublevels of
  member relations**, how many levels of member relations come with
  their own members too, ∞ for all of them: a relation of relations
  whole), the ways and
  relations that use
  the objects, and put them in a new layer. The window stays open while
  they come, with how it's going and a **Cancel** button; if some don't, it says which: deleted on the server (with
  their last version and a **History** button) or never there. The rest
  still come, selected. Correct the list and download again, or close it.
- **Update Data** / **Update Selection** (File menu) fetch newer versions of
  what you haven't touched; **Download Parent Ways and Relations** what uses
  the selection, before editing at the edge of the downloaded area.
- **Reference layers (Ctrl+⇧+O / ⇧⌘O):** GeoJSON, KML, KMZ or Shapefile. Click a
  polygon for **Download OSM data inside**, a line for **Download along**.
- A layer uploads only to the server its data came from. Right-click a layer
  → **Merge into the active layer** to combine two.

**Copy and paste:** Ctrl+C / ⌘C copies the selected objects and their tags;
Ctrl+V / ⌘V pastes them as new objects at the pointer, Ctrl+Alt+V / ⌥⌘V where
they were (to move data between layers). Ctrl+⇧+C / ⇧⌘C copies only the tags
(those the selected objects share), and Ctrl+⇧+V / ⇧⌘V pastes them onto the
selection; the Tags section has a button for each. Tags copied in another
program as `key=value` lines paste the same way. Pasting adds the tags and
replaces the value of a key the object already has; it removes none.

## Tools

- **Connecting:** Join at crossings (⇧J), Extend to next way (X), Trim
  overshoot (⇧T), Connect loose ends, Merge nodes, Disconnect (G).
- **Shapes:** Parallel way, Simplify way, Rotate, Scale, Mirror horizontally
  and vertically, Create circle, Extrude, Distribute nodes, Make
  perpendicular, Duplicate (⇧D).
- **Areas:** Join areas, Split area, Create multipolygon (⇧M), Update
  multipolygon.
- **Other:** split, combine, Extract point (E), Purge (drops objects from the
  layer without deleting them on OSM).
- **Merge into…** puts the selected object's tags onto another one you click
  on the map (Esc cancels), which takes its place in its relations, and the
  selected object goes: a shelter mapped as a point, drawn again as its
  outline. If the merge would do more than add tags (values that change,
  another type, new issues from the active validation rules around it), it
  asks first. A point or a way can be merged; a node of a way or a relation
  can't, but anything can be merged into. A point already on
  openstreetmap.org merged into a newly drawn outline isn't deleted: it
  becomes the outline's corner nearest to it, without its tags, so its
  history goes on.

They are in the tool column, the radial menu, the Tools menu and Ctrl+K / ⌘K.
Those with settings run at once with the last values; the **Adjust** panel
under the scale bar changes them and redoes the tool live.

## Relations and history

- **Relations**, under each data layer in Layers, lists them as a tree: click
  to select, double-click to frame, the focus button to show only that one. A
  selected relation lists its members (edit roles, reorder, **Sort members**;
  click one to pick it in the list, its place in the line on the left to
  zoom the map to it, double-click to select it),
  gaps marked in red (orange where the route goes on along a way not split
  there, and the mark offers to split it); with the pointer on either end of
  a gap in that line, the map draws it as a dashed red line; click a warning above the
  members to go to its next mark, in the list and on the map. **Member of** lists the
  relations of the selection, several objects too: how many of them are in
  each, ✕ to take them out of it, + to add the others. Under it, **Add to
  relation** finds a relation (the nearby ones are offered before you
  type) and adds the selected objects not in it yet, ways of a route
  where they join it. Right-click a
  member for **Sort from here**: those above stay as they are, the rest
  follow on from them (where a route crosses itself, put the right way in
  place and sort from the next). **Reverse**, next to **Sort**, puts all
  the members in the opposite order (a route's stops stay in front; roles
  don't change).
- To work on several members, click them in the list (Shift for a range,
  Ctrl / ⌘ to add or take out one); they show in amber on the map. A bar
  above the list moves them up or down or to the top or the bottom,
  reverses their order, gives them a role, zooms to them, selects them on
  the map or removes them. With the list in use, the arrow keys
  go through it (Shift to select along), Alt / ⌥ + arrows move the
  selected members, Ctrl+Alt / ⌥⌘ + arrows to the top or the bottom,
  Delete removes them, Enter edits the role and Esc clears the selection.
- To reorder, drag a member in the list to where it goes (a line shows
  where); dragging one of the selected members moves them all, together.
  Near the panel's edge the list scrolls; Esc cancels.
- To build a relation on the map, turn on the pointer button in the
  Members header: each click on an object adds it and each click on a
  member takes it out. A new member goes after the member picked in the
  list (and the pick moves onto it, so the next goes after it); with none
  picked, a way goes where it joins the route's ways, anything else at the
  end. Backspace undoes the last click, Enter or Esc ends. A route has the
  public transport module's own way of doing this while that module is on.
- **Edit history** (left panel, clock tab): this session's edits; click one
  to go back or forward to it. **History** (H): every version of the selected
  object on openstreetmap.org.
- The properties' header shows the type (**Mixed types** when they
  differ), how many objects are selected, length, area and perimeter, or
  coordinates. **Focus on this object** above it (or View > Focus on the
  Selection) leaves only the selection on the map, to work with it. While
  in focus mode, the top of the right panel says how many objects are in
  focus, with **Select all**, and **Focus mode off** to leave it.
  The validator is in [Checking and uploading](checking-and-uploading.md).
