# The map: imagery, styles and settings

English · [Español](es/map.md)

The map shows your data over background imagery, in a style you choose, with
filters to hide what is in the way.

## Background imagery

Layers → Add offers OpenStreetMap Carto, Esri World Imagery and **Imagery for
this area…** (the aerial photos and maps covering the map's center, best
first). Imagery layers stack, each with its own opacity.

- **Offset:** click an imagery layer to shift it when it doesn't line up; the
  people button lists offsets other mappers measured nearby.
- **Keys:** Mapbox Satellite, Thunderforest, Bing Maps Aerial and Azure Maps
  need your key, in Settings → Map → Imagery keys.
- **From an address…** adds imagery of your own (a drone flight, a city's
  orthophoto) from a tile or WMS address.

Use only imagery whose terms allow mapping for OSM.

## View and filters

The **View** tab (eye icon, left) has filters that hide or dim what matches a
query (`building`, `-name`, `modified`), quick filters (buildings, roads,
**Only changes**, **Only fixme**…), levels to hide (the metro underground),
**Icons on points**, one-way arrows and the shading of areas not downloaded.
View → Wireframe switches to bare geometry and back. Zoomed out, small things
aren't drawn; a note at the bottom left says which.

![The View tab: what the map shows, icons by kind, levels and quick filters](images/map-view-tab.jpg)

## Styles and settings

- **Settings** (Ctrl+, / ⌘,): the interface in a dark or a light theme and in
  English or Spanish (Settings → Interface), the **keymap** (click a
  shortcut and press the new one; **Shortcuts like** Mapache or JOSM
  starts from JOSM's keys if you're used to them), your OSM account.
- Settings → Map: the map style (Dark, Light, Wireframe or a MapCSS file),
  the background at start, and **Point icons** to give some points another
  icon or none.
- **Get JOSM styles…** (Settings → Map) installs JOSM's map paint styles over
  the map style; **Style layers** turns them on and off and orders them.
