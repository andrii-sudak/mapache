<p align="center">
  <img src="logo/mapache_logo_round.png" alt="Mapache logo: a raccoon with glasses" width="140">
</p>

# Mapache

English · [Español](README.es.md)

A desktop OpenStreetMap editor that makes editing OSM more accessible,
with a focus on data quality and the user experience.

**[Download for macOS, Windows and Linux](https://github.com/oxcar/mapache/releases)** · [User guide](docs/guide/README.md)

**Beta**: Mapache works, but expect rough edges. Your feedback helps:
[open an issue](https://github.com/oxcar/mapache/issues).

![Madrid](docs/images/madrid.webp)

![Mapache: a junction drawn lane by lane, with the selected road's sidewalks and lanes](docs/images/mapache.webp)

## Why Mapache

- **A modern, fast editor.** Native and GPU-accelerated, dark or light,
  in English and Spanish. Find any of iD's 1,700 presets, a tag or a
  command with ⌘K, and undo any step.

  ![The light theme](docs/images/light.webp)

- **Handles large files.** `.osm`, `.osm.bz2` and `.osm.pbf`, extracts of
  small countries included, and stays smooth while you edit.
- **Catches mistakes before they reach OSM.** Checks run as you edit, many
  with a one-click fix. Before uploading you see every change on the map,
  and conflicts are yours to resolve. Add JOSM's rules, or write your own
  without MapCSS.
- **Maps the details.** Streets lane by lane, sidewalks and crossings,
  turn restrictions, buildings in 3D, opening hours as a weekly calendar,
  bus routes. Each module stays off until you turn it on.
- **Your city in 3D.** Walk around the OSM data on real terrain, and
  export it.

  ![The 3D view: the Basílica del Pilar in Zaragoza, from OpenStreetMap data](docs/images/pilar-3d.webp)

  ![The 3D view: Akihabara, Tokyo, from OpenStreetMap data](docs/images/tokyo-3d.webp)

- **Shows where the gaps are.** Shades the map by how complete the data
  is, and points out places that still need mapping.
- **Safe to try.** It starts on the OSM development server. Nothing reaches
  openstreetmap.org until you switch.
- **Map side by side with an AI agent.** Mapache is an MCP server. Once
  you let it, an AI agent sees what you see, the map, your selection and
  its issues. Ask it why the selected bus route has gaps, what's wrong
  with this junction, or which shops on screen have no opening hours, to
  check on your next walk. If it edits, it never uploads. You
  review everything and decide. [How to connect
  one](docs/guide/automation.md#ai-agents-mcp).
- **Automate anything.** Every operation is an action you can run from a
  CLI or your own scripts. "Edit in JOSM" links open in Mapache.

## Download

Mapache for macOS, Windows and Linux is on the
[Releases](https://github.com/oxcar/mapache/releases) page; [Getting
started](docs/guide/getting-started.md) has the first steps.

## Documentation

- [User guide](docs/guide/README.md): getting started, editing, presets,
  the map, checking and uploading, modules, automation, and a reference of
  every action and MCP tool.

## Issues and pull requests

Issues are welcome: bugs (with steps to see them, and the data if you can
share it) and ideas. I can't promise to review pull requests: before
working on a change, open an issue saying what you'd like to do, to see
whether it fits the project ([CONTRIBUTING.md](CONTRIBUTING.md)).

## License

Mapache is free software: you can redistribute it and/or modify it under
the terms of the [GNU General Public License](LICENSE), version 3 or (at
your option) any later version. Fonts, icons, presets and what is fetched
from other services keep their own licenses: see
[THIRD_PARTY.md](THIRD_PARTY.md). Map data © OpenStreetMap
contributors (ODbL).
