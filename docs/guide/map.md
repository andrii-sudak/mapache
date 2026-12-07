# The map: imagery, styles and settings

English · [Español](es/map.md)

The map shows your data over background imagery, in a style you choose, with
filters to hide what is in the way.

## Background imagery

Layers → Add offers OpenStreetMap Carto, Esri World Imagery and **Imagery for
this area…** (the aerial photos and maps covering the map's center, best
first). Imagery layers stack, each with its own opacity.

- **Order:** point at an imagery layer and use its up and down arrows. To
  flip between imagery (an older and a newer one), **Cycle imagery layers**
  in the command palette puts the top one under the others; with Shortcuts
  like JOSM it is the key left of 1.
- **Maps made from OSM** (OpenStreetMap Carto and the like) are dimmed
  where you have data downloaded, so your data stands out over the same
  streets and names; aerial photos are left as they are. **View > Dim OSM
  Maps Under the Data** (or the View tab) turns that off, and the View
  tab's **Strength** sets how much (10 to 90 %).
- **Offset:** click an imagery layer to shift it when it doesn't line up; the
  people button lists offsets other mappers measured nearby.
- **Keys:** Mapbox Satellite, Thunderforest, Bing Maps Aerial and Azure Maps
  need your key, in Settings > Services > Imagery keys.
- **From an address…** adds imagery of your own (a drone flight, a city's
  orthophoto) from a tile or WMS address.
- **Closer than the imagery goes:** where a layer has no imagery at the
  zoom you are at, the closest zoom that has some is shown enlarged.

Use only imagery whose terms allow mapping for OSM.

## View and filters

The **View** tab (eye icon, left) has filters that hide or dim what matches a
query (`building`, `-name`, `modified`), quick filters (buildings, roads,
**Only changes**, **Only fixme**…), levels to hide (the metro underground),
**Icons on points**, one-way arrows and the shading of areas not downloaded.
A selected way shows the way it is drawn with arrows along it (what `forward`
and `backward` refer to), on two-way streets too; one-way arrows say where
traffic goes.
A selected closed way (a building, an area) marks with a small square each
corner of exactly 90°, as Orthogonalize leaves them (allowing only the
centimetre coordinates are stored to); **Show right angles of the selected
way** in View turns this off.
A point with a direction (`direction`, `camera:direction`, `light:direction`…)
shows where it faces with a cone under its icon, or a fan for a span such as
`0-90`. A stop sign with `forward` on its way is for the traffic going the way
the way is drawn, so its cone faces that traffic, back along the way
(`backward`, the other way). To set one, the direction field in the panel has a compass (click or
drag it; Shift goes by 45°) and a crosshair button: then click on the map where
the point faces, its cone following the pointer.
View → Wireframe switches to bare geometry and back. Zoomed out, small things
aren't drawn; a note at the bottom left says which. Points stay where there
are few of them around the view, so a quiet area doesn't look empty, and
in focus mode what is in focus shows at any zoom.

![The View tab: what the map shows, icons by kind, levels and quick filters](images/map-view-tab.jpg)

## Styles and settings

- **Settings** (Ctrl+, / ⌘,): the interface in a dark or a light theme and in
  your language (**Help us translate Mapache**, under the languages, shows
  how to translate it into yours), and the blue tag at the top of the map that says what
  to do in a map mode (drawing, building mode, a module's tool), on or off
  (Settings > General), what a drag and two fingers do
  and the **shortcuts** (Settings > Keyboard and mouse: click a shortcut
  and press the new one; **Shortcuts like** Mapache or JOSM starts from
  JOSM's keys if you're used to them), your OSM account (Settings >
  Services).
- Settings → Map: the map style (Dark, Light, Wireframe or a MapCSS file),
  the background at start, and **Point icons** to give some points another
  icon or none.
- **Get JOSM styles…** (Settings → Map) installs JOSM's map paint styles over
  the map style; **Style layers** turns them on and off and orders them.
