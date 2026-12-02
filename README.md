<p align="center">
  <a href="https://supporting.openstreetmap.org/"><img src="docs/images/donate-es.png" alt="Donate to OpenStreetMap" width="100%"></a>
  <br>
  <a href="https://supporting.openstreetmap.org/"><b>Donate to OpenStreetMap →</b></a>
</p>

---

<p align="center">
  <img src="logo/mapache_logo_round.png" alt="Mapache logo: a raccoon with glasses" width="140">
</p>

<h1 align="center">Mapache</h1>

<p align="center">English · <a href="README.es.md">Español</a></p>

A desktop OpenStreetMap editor that makes editing OSM more accessible,
with a focus on data quality and the user experience.

**[Download for macOS, Windows and Linux](https://github.com/oxcar/mapache/releases)** · [User guide](docs/guide/README.md)

> [!WARNING]
> **Mapache is in beta.** It works, but has some rough edges.
> Your feedback helps: [open an issue](https://github.com/oxcar/mapache/issues).

![Madrid](docs/images/madrid.webp)

![Mapache: a junction drawn lane by lane, with the selected road's sidewalks and lanes](docs/images/mapache.webp)

## Why Mapache

I built Mapache for my own mapping, and I'm sharing it in case it's useful
to someone else. As you map, it gives you feedback and tools that help you
make good data that follows the community's practices.

- **A modern, fast editor.** Native (it runs directly on your
  computer, not in a browser) and GPU-accelerated, so the map stays smooth
  as you pan and zoom.
- **Dark or light, in English or Spanish.** Pick the theme you like and use
  the whole interface in your language.

  ![The light theme](docs/images/light.webp)

- **All of iD's presets.** Its 1,700 presets and their fields are built in,
  so you can tag a café or a bus stop without remembering its keys. You can
  add JOSM presets files too.
- **One search box for everything.** Ctrl+K / ⌘K
  finds any command, preset, tag, place or coordinate, without digging
  through menus.
- **Undo any step.** Go back and forth through every edit of the session,
  one at a time or straight to any point in the edit history.

- **Handles large files.** `.osm`, `.osm.bz2` and `.osm.pbf`, extracts of
  small countries included, and stays smooth while you edit.
- **Catches mistakes before they reach OSM.** Checks run as you edit, many
  with a one-click fix. Before uploading you see every change on the map,
  and conflicts are yours to resolve. Add JOSM's rules, or write your own
  without MapCSS.
- **Modular features.** Streets lane by lane, sidewalks and crossings,
  turn restrictions, buildings in 3D, opening hours as a weekly calendar,
  bus routes. Each module stays off until you turn it on.
- **Your city in 3D.** (optional module) Walk around the OSM data on real terrain to see
  where information is missing, such as buildings without a height or a
  roof shape, and to preview how your edits will look. You can export it
  too.

  ![The 3D view: the Basílica del Pilar in Zaragoza, from OpenStreetMap data](docs/images/pilar-3d.webp)

  ![The 3D view: Akihabara, Tokyo, from OpenStreetMap data](docs/images/tokyo-3d.webp)

- **Safe to try.** It starts on the OSM development server. Nothing reaches
  openstreetmap.org until you switch.
- **JOSM Remote Control compatible.** The "Edit in JOSM" buttons of
  openstreetmap.org, Osmose, MapRoulette, the Tasking Manager and other
  tools open in Mapache. [How it works](docs/guide/remote-control.md).
- **Automate the boring stuff.** Every operation is an action you can run
  from a CLI (mapache-cli) or your own macros.
- **Map side by side with an AI agent.** Mapache has an MCP server. Once
  you connect your own AI agent, it sees what you see, the map, your selection and
  its issues. Ask it why the selected bus route has gaps, what's wrong
  with this junction, or which shops on screen have no opening hours, to
  check on your next walk. If it edits, it never uploads. You
  review everything and decide. [How to connect
  one](docs/guide/automation.md#ai-agents-mcp).

> [!IMPORTANT]
> **Automation makes big changes easy, and OpenStreetMap has rules for
> them.** Changing many objects at once (from a macro, a program or an AI
> agent) is an automated edit, and the community expects it to be agreed
> first. Careless automated edits are hard to undo, and are treated as
> vandalism. Before uploading changes like these:
>
> - Follow the [Automated Edits code of
>   conduct](https://wiki.openstreetmap.org/wiki/Automated_Edits_code_of_conduct).
>   Document what you plan on the wiki, discuss it with the community it
>   affects (the [OSM forum](https://community.openstreetmap.org), your
>   country's or your town's channels) and wait for agreement.
> - If the data comes from another source, the
>   [Import guidelines](https://wiki.openstreetmap.org/wiki/Import/Guidelines)
>   apply too, and its licence must be compatible with OpenStreetMap's.
> - Review every change before uploading. You're responsible for what you
>   upload, whoever made the edit, an AI agent included.
>
> Fixes you review one by one are normal mapping. When in doubt, ask
> first. See also [Good practice](https://wiki.openstreetmap.org/wiki/Good_practice).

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
