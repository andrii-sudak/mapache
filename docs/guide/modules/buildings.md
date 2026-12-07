# Buildings (module)

English · [Español](../es/modules/buildings.md)

Edit 3D building tags (Simple 3D Buildings) from an interactive side
elevation, divide buildings into parts, and preview them in 3D. Enable
the module in **Settings → Modules → Buildings**.

In the Simple 3D Buildings schema, the building outline (`building=*`)
represents the overall footprint and total height, while optional
`building:part=*` areas inside it describe sections with different
heights, roof shapes, or materials.

## The building panel

Select a building (`building=*`) or building part (`building:part=*`) to
see its side elevation — levels, roof, and total height — in the right
panel. Drag the top, eaves, or base directly in the diagram, or edit its
3D tags below:

- **Levels and height**: above-ground levels (`−` and `+`), height in
  meters, and underground levels.
- **Roof**: choose from visual previews of every documented `roof:shape`,
  set roof levels, height, or angle, and set orientation or direction.
- **Floating or elevated parts**: set where a part starts
  (`building:min_level`, `min_height`).
- **Appearance**: wall and roof colors and materials.

When multiple buildings or parts are selected, edits apply to all of
them. A building lists all of its parts; a part links back to its parent
building.

![A building selected: its levels and height seen from the side, and the roof shapes to pick from](../images/buildings.jpg)

## Parts and drawing tools

Available in the building panel and via `Ctrl+K` / `⌘K`:

- **Split into parts**: click inside a building to divide it into two
  parts across its short axis (hold `⇧` to cut along its long axis). You
  can also draw a line across a building and run **Split into parts
  along a line**.
- **Building parts**: **Make a part of its outline** duplicates the
  outline as a `building:part=yes` base; **Add a round part** inserts a
  circular tower or column; **Merge parts** combines adjacent parts into
  one; **Make parts of what is left** creates parts for any uncovered
  portions of the outline so nothing disappears in 3D.
- **Copying and organizing**: **Height from its parts** updates the
  outline's height and levels to match its tallest part; **Same 3D tags
  as the first** copies the first selected object's 3D tags onto the
  rest; **Paste its 3D tags** lets you click other buildings or parts to
  stamp the selected one's 3D tags onto them; **Group in a building
  relation** creates a `type=building` relation when parts extend
  outside the outline.
- **Split into N houses**: divides a row-house block into equal houses
  with shared walls.
- **Square to the street**: rotates selected buildings to align with the
  nearest street.

> [!TIP]
> In building mode (`B`), the first two corners snap to a neighbor's
> corner or wall and share its nodes, so adjacent row houses join
> cleanly. To extend an existing building instead (an annex or L-shape),
> place the first two corners along its wall and hold `Alt` (`⌥`) on the
> final click — it stays a single building (drag inward to carve a
> notch). On a wall shared by two buildings, the selected one is
> extended.

## 3D view

![Buildings with their parts and roofs in the 3D view, beside the Ebro](../images/buildings-3d.jpg)

Click the cube icon in the top bar (or run `Ctrl+K` / `⌘K` → **3D
view**) to open the [3D view](3d-view.md) showing buildings around your
selection as solid models with roofs and parts in **Shaded**, **Color**,
or **Wireframe** mode. Drag to orbit, right-drag to pan, scroll to zoom,
and click any building or part to select it.

## Validator checks

The Buildings module flags heights that don't match their level count,
`building:part` areas outside any building, misspelled or unknown roof
shapes, invalid color or material values, and incomplete building parts
that leave missing volumes in 3D.
