# Automation

English · [Español](es/automation.md)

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

Everything the UI does is an action, and the same actions run without a
window: from an AI agent, from the command line or from a program of your
own. `mapache-cli actions` lists them all. None of them ever uploads: only
you do, from the app.

`mapache-cli` comes with Mapache. On Linux and Windows it is beside
`mapache`; on macOS it is inside the app, at
`/Applications/Mapache.app/Contents/MacOS/mapache-cli`. Use its full path,
or put its folder on your `PATH`.

## AI agents (MCP)

`mapache-cli mcp` is a [Model Context Protocol](https://modelcontextprotocol.io)
server, so any MCP client can work with Mapache. Settings > Automation
(also Automation > AI Agents…), under **Connect an MCP client**, gives you
what to put in the client's config, with the full path to
`mapache-cli` on your computer and the access you choose: as JSON, or as a
command and its arguments for clients that ask for those. Copy it into
the client's config and restart the client. The JSON looks like this:

```json
{"mcpServers": {"mapache": {"command": "mapache-cli", "args": ["mcp", "--allow", "files"]}}}
```

In the same place you:

- turn agents on or off (off, an agent that connects is told so, and
  where to turn them on);
- choose what they may do besides working on the open data: open and
  save files, use the network. When an agent needs something it wasn't
  given, Mapache asks you there and then;
- choose whether Mapache asks before letting each one in. When it asks,
  you can tell it not to ask again for that client;
- see the agents connected, each with **Disconnect** (the status bar
  shows them too), and, under **Recent activity**, what they did lately.

With Mapache open, the agent works on the data you have open. Its edits
show on the map as it makes them and are marked as its own in History.
In Changes to upload, each agent's go in a group of their own, below
yours, with **Undo its changes**; a person icon marks what you both
changed, and the review tells you an agent made some of them. With
Mapache closed, it works on a session of its own.

Everything an agent can do, and every action, is in [Actions and MCP
tools](actions-and-mcp.md).

## Lists of actions

`mapache-cli do` runs a list of actions, one after the other. This one
saves the shops with no opening hours as GeoJSON, to check them on your
next walk:

```sh
mapache-cli do file.open '{"path":"city.osm.pbf"}' \
               selection.query '{"query":"shop -opening_hours"}' \
               data.export_geojson '{"path":"to-visit.geojson"}'
```

The app keeps lists like this too, as macros. Automation → Save Steps as
Macro… lists what you did in the session and saves the steps you tick;
opening and saving files and downloads are left out unless you tick them,
so the macro works on whatever is open where it runs. Automation → Run
Macro… shows what a macro does and whether it opens files or uses the network
before you run it, then how it went; its edits are one step you can
undo. When a macro changes 10 objects or more, it reminds you that's an
automated edit, and the review before uploading offers to mark the
changeset as one ([Checking and uploading](checking-and-uploading.md)).

## For programmers (serve)

`mapache-cli serve` reads one action per line on stdin and answers one
line on stdout, keeping the session between lines. Unlike a list, your
program sees each answer before it decides the next step. To only read
OSM data, Python has libraries of its own (pyosmium, osmnx); `serve` is
for what Mapache knows: its validator (with your rules), its editing
tools, the presets and brands, the modules. This writes every issue the
validator finds to a CSV, with the fix Mapache offers for each:

```python
import csv, json, subprocess
p = subprocess.Popen(["mapache-cli", "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(action, **params):
    p.stdin.write(json.dumps({"action": action, "params": params}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["ok"]
call("file.open", path="city.osm")
with open("issues.csv", "w", newline="") as f:
    out = csv.writer(f)
    out.writerow(["severity", "message", "objects", "fix"])
    for i in call("data.validate", scope="all"):
        fix = i["fix"]["label"] if i["fix"] else ""
        out.writerow([i["severity"], i["message"], " ".join(i["ids"]), fix])
```

When a program you didn't write drives it, give it only the access it
needs: `--allow files,network`, or `--allow none`.

## mapache-cli commands

| Command | What it does |
| --- | --- |
| `mapache-cli actions [words]` | Lists the actions (those with the words in their id, name or category) with their params and the access they need |
| `mapache-cli describe <action>` | One action in full: what it does, its params, what it reaches |
| `mapache-cli do <action> [json] …` | Runs actions in order |
| `mapache-cli macro <file.json>` | Runs a macro saved from the app (a list of actions) |
| `mapache-cli serve [--allow …]` | One action per line, for your programs |
| `mapache-cli mcp [--allow …]` | The MCP server for AI agents |
| `mapache-cli login`, `logout`, `whoami` | Your OSM accounts, shared with the app |
| `mapache-cli stats <file>…` | Measures how long files take to load |

`mapache-cli` with no command prints this list.

## If something doesn't work

- **The agent says AI agents are turned off.** Turn them on in
  Settings > Automation.
- **The agent works but you see nothing on the map.** Mapache wasn't open
  when it started, so it works on a session of its own. Open Mapache; its
  next call goes to the app.
- **It says "AI agents connect to the other Mapache window".** Only one
  window serves agents: the first one opened. Close the other one, or use
  it.
- **A call needs files or the network.** Mapache asks you when it
  happens. To stop being asked, tick them in Settings > Automation.
- **macOS won't run `mapache-cli` from the Terminal.** As with the app the
  first time, allow it in System Settings → Privacy & Security.
- **The Automation Guide link doesn't open.** It is on the project's
  page on GitHub; this page is the same guide.
