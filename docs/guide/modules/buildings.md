# Buildings (module)

English · [Español](../es/modules/buildings.md)

Edit buildings' 3D tags (Simple 3D Buildings) from a side view, split
them into parts, and see them in 3D. Turn it on in Settings → Modules →
Buildings.

## The building panel

Select a building (`building=*`) or a building part (`building:part=*`)
and the panel shows it from the side: its levels, its roof and its
height. Drag its top, eaves and start there. Below are its 3D tags:

- levels with − and +, height, levels below ground;
- roof shape, picked from drawings of every documented `roof:shape`;
  roof levels, height or angle, and which way it faces or runs;
- where a part starts (`building:min_level`, `min_height`);
- wall and roof colours and materials.

With several selected, a value goes to all of them. A building lists its
parts; a part says which building it belongs to.

![A building selected: its levels and height seen from the side, and the roof shapes to pick from](../images/buildings.jpg)

## Parts and drawing helps

In the building panel (also Ctrl+K / ⌘K):

- **Split into parts**: click inside a building to cut it in two (⇧ cuts
  along its long side). A line drawn across a building also cuts it
  (**Split into parts along a line**).
- **Make a part of its outline**, **Add a round part** (a tower),
  **Merge parts**, **Make parts of what is left**.
- **Height from its parts**, **Same 3D tags as the first**, **Paste its
  3D tags** (click others to give them the selected one's), **Group in a
  building relation** (for parts outside the outline).
- **Split into N houses** cuts a block into equal houses sharing walls.
- **Square to the street** turns the selected buildings to line up with
  the nearest street.

Tip: in building mode (B) the first two corners snap to a neighbour's
corner or wall and share it, so a new house leans on the one next door.
To grow a building instead (an annex, an L), put the two corners on its
wall and hold Alt (⌥) on the last click: it stays one building (inside
it, a notch). On a wall two buildings share, the one selected grows.

## 3D view

![Buildings with their parts and roofs in the 3D view, beside the Ebro](../images/buildings-3d.jpg)

The cube in the top bar (or Ctrl+K / ⌘K → "3D view") opens the
[3D view](3d-view.md) with the buildings around the selection as
solids with their roofs and parts, **Shaded**, in **Colour** or as
**Wireframe**. Drag to turn, right-drag to move, scroll to zoom; a click
selects.

Checks flag heights that don't fit their levels, parts outside any
building, misspelt roof shapes and parts that leave holes in 3D.
