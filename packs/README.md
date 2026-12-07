# Packs for Mapache

A pack holds checks: rules on tags, and kinds of things in OSM with
what each should carry. Mapache lists the packs here in Settings >
Packs, installs them on the user's computer, and checks data against
the ones the user turns on. Packs written as ontologies (OWL + SHACL,
or JSON Schema) are converted into packs by the Ontologies module,
while it is on; rule files in JOSM's validator MapCSS (`.mapcss`) and
JOSM presets files (`.xml`) always are.

Anyone can write a pack for a project of their own (a survey, a city's
guidelines, a mapping campaign), from nothing or by extending one of
these. This page says how: [Writing a pack](#writing-a-pack) and
[A first pack](#a-first-pack) to start, [The pack format](#the-pack-format)
for every field, [Extending a pack](#extending-a-pack) to build on
another.

Everything in this folder is compiled into Mapache. When the
repository's `main` can be reached, Mapache uses its catalog instead,
so packs change without a release.

**Default packs.** `mapache/` holds Mapache's own checks, and fields
for keys holding an address no other pack links (`url`,
`contact:email`); `id-tagging-schema/`, iD's presets: the kinds of
objects you pick when tagging, their fields, and the outdated tags;
`mapache-id/`, what Mapache adds to iD's presets (keys that hold several
values), as a pack extending it; `tag2link/`, where a key's value is
seen on another site (a website, a Wikipedia article, an id in an
outside service): the link under the value in the Tags table, one per
key, from tag2link (the links osm.org and JOSM make). Mapache installs them by itself: it downloads them from
this folder at its own version (the release's tag), turns them on the
first time, and updates them with Mapache as long as nobody changed
their files. Until they are downloaded, or while their files can't be
read, the copies built into Mapache run instead. They can be turned
off, not removed.

`id-tagging-schema/pack.json` is made from a copy of iD's tagging
schema kept in Mapache's source (`crates/presets/data/id-tagging-schema/`,
version 7.3.0, ISC licence), never by hand: after updating that copy,
`MAPACHE_UPDATE_ID=1 cargo test -p mapache-packs id_pack` writes it
again and prints what it couldn't keep. `tag2link/pack.json` is made
the same way from a copy of tag2link's `index.json`
(`crates/packs/data/tag2link/`, ISC licence): fields with a key and a
link, no presets; `MAPACHE_UPDATE_TAG2LINK=1 cargo test -p mapache-packs
tag2link` writes it again.

## Adding a pack to the catalog

1. Make a folder named by the pack's id (letters, digits, `-`, `_`,
   `.`). Put in it the pack (its folder's files, or one `.json`; an
   ontology as `.ttl` or `.owl`), a mapping file if it needs one, and a
   README naming its authors and licence.
2. Add an entry to `catalog.json`:

   ```json
   { "id": "my-ontology", "name": { "en": "…", "es": "…" }, "description": { "en": "…" },
     "licence": "CC0-1.0", "attribution": "…", "format": "turtle",
     "url": "my-ontology/ontology.ttl", "mapping": "my-ontology/mapping.json",
     "version": "1", "homepage": "…" }
   ```

   - `format`: `native` (the pack format), `turtle`, `owl-xml`,
     `jsonschema-osw`, `mapcss` or `josm-presets`.
   - `url` and `mapping` are paths in this folder, or addresses of an
     original kept elsewhere. A pack in folder form has a `url` ending
     in `/` (`"my-pack/"`) and lists its files in `files`
     (`["pack.json", "classes/bench.json"]`).
   - `default: true` makes it a default pack (only Mapache's own, iD's presets
     and tag2link).
   - `licence` and `version` must match the pack's own.
3. `cargo test -p mapache-packs catalog` checks that the catalog reads,
   lists every folder and file here, and agrees with the packs in the
   pack format; `cargo test -p mapache-mod-ontology repository_ontologies`
   that every ontology here converts with nothing left out and agrees
   with its entry.

Only packs whose licence allows passing them on, for any purpose
(CC0, CC BY, CC BY-SA, ODbL, MIT…; not CC BY-NC), are kept here. An
ontology whose licence forbids derivatives gets an entry pointing to its
original (as the OpenSidewalks Schema does). The user accepts that
licence before installing, and the converted copy stays on their
computer.

## Writing a pack

There are two ways to write one:

- **The pack format**: JSON, the format Mapache runs, in one file or
  a folder of them ([A pack as a folder](#a-pack-as-a-folder)). Every
  feature is there, nothing needs to be known beforehand, and Mapache
  reads it as it is. Start here.
- **OWL + SHACL in Turtle**, with a few `mapache:` terms for what
  neither says (the OSM tags of a class). For those who already write
  ontologies and want one that other tools read too. Mapache's
  Ontologies module converts it into a pack, and lists whatever it
  couldn't take.
  [Writing in Turtle](#writing-in-turtle-owl--shacl-with-mapache-terms)
  covers it, and assumes OWL and SHACL are known.

Any installed pack can be exported to Turtle, so starting in JSON
doesn't close that door ([Exporting](#exporting)).

**Installing it, and seeing each change.** Install your file once:
Settings > Packs > **Add a file…**, or `pack.install {path}`.
Packs start off: turn yours on in the same list. While Mapache is open,
each save of that file (or of its mapping file) installs it again. The
status bar says so, and the Issues tab, the Ontologies panel and the
Analysis tab use the new version. A save that can't be read, a
half-written file or a mistake, leaves the pack as it was, and Settings
shows why under the pack until the next save. Changing the `id` in the
file replaces the old pack, which stays on if it was.

**Changing an installed pack.** Installed packs are folders in
Mapache's settings folder, `packs/<id>/`.
Their files can be edited by hand: Mapache reads them as they are, and
says the pack was edited. **Restore** installs it again from where it
came from, over those changes. To build on a pack instead,
**Duplicate** makes a copy of your own under a new id (updates never
reach it), and **Extend** makes an empty pack that extends it
([Extending a pack](#extending-a-pack)), which its updates still
reach.

To see what a pack makes of an object, select it: the **Ontologies**
panel shows its classes, what doesn't fit, and the classes it nearly
belongs to with the tag each one misses ("Not Bench: needs
amenity=bench"). To see it over a whole area, turn on the Analysis
module and use its tab.

## A first pack

A walking group wants to survey the benches and drinking water along its
routes. Save this as `rest-and-water.json`:

```json
{ "format": "mapache-pack/1",
  "id": "rest-and-water",
  "name": { "en": "Rest and water", "es": "Descanso y agua" },
  "description": { "en": "Benches and drinking water along walking routes." },
  "version": "1",
  "licence": "CC0-1.0",
  "attribution": "My walking group",
  "properties": {
    "surveyed": { "type": "date", "need": "expected", "reason": { "en": "the survey records when each one was seen" } }
  },
  "classes": [
    { "id": "rest_stop", "abstract": true, "geometry": ["point", "vertex"],
      "properties": { "check_date": "surveyed" } },
    { "id": "bench", "parent": "rest_stop", "label": { "en": "Bench", "es": "Banca" },
      "match": ["amenity=bench"],
      "properties": {
        "backrest": { "need": "expected", "type": "boolean" },
        "seats": { "type": "integer", "min": 1, "max": 30 },
        "material": { "values": ["wood", "metal", "stone", "concrete", "plastic"], "open": true } } },
    { "id": "drinking_water", "parent": "rest_stop", "label": { "en": "Drinking water", "es": "Agua potable" },
      "match": ["amenity=drinking_water"],
      "properties": {
        "bottle": { "need": "expected", "type": "boolean" },
        "fee": { "need": "suspicious", "reason": { "en": "public fountains are free" } } } }
  ],
  "rules": [
    { "id": "water-by-a-bench", "near": { "class": "drinking_water", "of": "bench", "within": 50 },
      "severity": "info", "reason": { "en": "walkers rest where they drink" } }
  ]
}
```

What each part does:

- `rest_stop` is **abstract**: no object is one by itself, but its
  children inherit what it says. Both are points, or nodes of a way
  (`vertex`), and both should carry `check_date`.
- `check_date` refers to the **shared property** `surveyed`, defined
  once at the top: a date, expected, with its reason.
- `bench` takes objects tagged `amenity=bench` (its `match`). It
  expects `backrest` as yes or no, checks `seats` is a whole number from
  1 to 30, and suggests materials: `open` makes others information,
  not warnings.
- `drinking_water` expects `bottle`. A `fee` on it is **suspicious**:
  information to check, not an error.
- The **rule** reports drinking water with no bench within 50 m, as
  information.

Install it, turn it on, and select a bench tagged `seats=40` and
`material=bamboo`. The panel says the bench lacks `backrest` and
`check_date`, that `seats` is outside 1–30, and that bamboo isn't one of
the usual materials. Edit the file (raise `max` to 50), save, and the
`seats` issue goes.

To share it, send the file: anyone can add it the same way. To put it in
this catalog, see [Adding a pack to the catalog](#adding-a-pack-to-the-catalog).

## The pack format

A pack is a JSON object. Texts (`name`, `label`, `reason`…) are either
a string, taken as English, or one per language
(`{ "en": "Bench", "es": "Banca" }`); Mapache shows the user's language,
else English. A misspelt field in a class, key or rule is refused, so
mistakes don't pass silently. Unknown fields at the top are kept and
ignored (fields of later versions).

### The pack

| Field | |
| --- | --- |
| `format` | `"mapache-pack/1"` (required; `"mapache-ontology/1"`, the format's earlier name, is still read) |
| `id` | letters, digits, `-`, `_`, `.` (required) |
| `name` | its name (required) |
| `description` | what it is for |
| `version` | any text; shown, and compared by the catalog |
| `licence` | an SPDX id (`CC0-1.0`, `MIT`, `CC-BY-4.0`…) or text |
| `attribution` | who to credit; shown with the pack |
| `source`, `homepage` | where the original comes from, and its page |
| `extends` | the pack it builds on, by id or ontology IRI ([Extending a pack](#extending-a-pack)) |
| `iri` | its ontology's IRI, set when converted from one; another pack's `owl:imports` names it by this |
| `classes` | the kinds of things ([Classes](#classes)) |
| `properties` | shared key definitions, by id: classes name them instead of repeating them |
| `rules` | checks across classes ([Rules](#rules)) |
| `assessments` | ratings for kinds of people ([Assessments](#assessments)) |
| `mapcss` | rule files in JOSM's MapCSS it runs as they are: `{"file": "mapcss/<name>.mapcss", "rules": [ids]}`, the ids of the rules that run (Mapache's own, a hash of each rule's text). For the rules an importer couldn't turn into plain rules |
| `presets`, `fields`, `deprecated` | kinds of objects to pick when tagging, their fields, and outdated tags ([Presets and fields](#presets-and-fields)) |
| `checks` | settings of Mapache's checks in code, by their code (those Settings > Validation lists): `{ "crossing_ways": { "off": true }, "fixme": { "severity": "error" } }`. `off: false` turns on one that starts off. Checks that the data holds together (`degenerate_way`, `empty_relation`, `deleted_reference`, `multipolygon_unclosed`, `multipolygon_inner_outside`) are always on, at their own severity |

### Classes

| Field | |
| --- | --- |
| `id` | unique in the pack (required) |
| `label`, `description` | its name and what it is |
| `match` | the conditions an object meets to be one, all of them ([Conditions](#conditions)) |
| `parent` | a class it refines: it needs its parent's conditions too, and inherits its geometry and keys |
| `abstract` | `true`: only a parent, never matched by itself |
| `geometry` | where it goes: `point` (a node on its own), `vertex` (a node of a way), `line`, `area` (a closed way or a multipolygon), `relation`. Empty: its parent's, else anywhere |
| `properties` | per OSM key, what the class says about it ([Keys](#keys)), or the id of a shared property |
| `closed` | `true`: keys it doesn't list are reported |
| `same_as` | the id of a check (a module's or the validator's) that already reports its tags on the wrong geometry: its own geometry issue is skipped while that check runs |

An object belongs to every class whose conditions hold and whose
geometry fits, and to their parents. The most specific ones (the most
conditions, then the deepest) are the ones whose keys are checked: a
sidewalk is checked as a sidewalk, not also as a footway. Tags that fit
a class on another geometry (a sidewalk drawn as a point) are reported
as information.

A key in `properties` can name alternatives, any of which counts
(`addr:street|addr:place`), and each can be a prefix
(`sidewalk|sidewalk:*` takes `sidewalk:left=no`).

### Conditions

A condition is a term of Mapache's tag queries, the language of the
command bar and **Select by tags** ([Tag queries](../docs/guide/editing.md#tag-queries)):
a class's `match` is a list of terms that must all hold.

| Condition | Holds when the object… |
| --- | --- |
| `highway=footway` | has that value |
| `highway=footway\|path` | has one of those values |
| `kerb`, `-name` | has the key, any value / doesn't have it |
| `name!=Main`, `name~main` | has another value / a value containing that (any case) |
| `ref~/^A-?\d+$/`, `ref~/^a/i` | has a value matching a regular expression (`i`: any case) |
| `width>=1.5m`, `maxspeed<30km/h`, `lanes>2` | has a number over or under that (`>`, `>=`, `<`, `<=`), read in the unit written, with no space before it (`150cm` is 1.5 m); a value that isn't a number fails |
| `\|incline\|>8%` | the same, with the value's sign ignored (a slope up or down) |
| `type:way`, `closed`, `untagged` | is that kind of object / a closed way / has no tags |
| `only:highway,name` | has no keys but these |
| `in:way`, `in:type=route`, `-in:relation` | is a node of a way / a member of a relation where that holds / isn't |

Units in conditions: `m` (and `cm`, `mm`, `km`, `ft`, `in`, `mi`),
`km/h` (`mph`, `knots`), `t` (`kg`, `lbs`), `%`, `°`. A value with
spaces goes in quotes (`name="Main Street"`); a quoted value is taken
as it is (`turn:lanes="left|through"`).

### Keys

What a class says about one key. Every field is optional: a child class
sets only the ones it changes, over its parent's.

| Field | |
| --- | --- |
| `need` | `required`: a warning when absent. `expected`: information when absent. `optional`: nothing either way. `suspicious`: information when present ("may be fine, check"). `forbidden`: a warning when present. Without it, the key is optional |
| `values` | the values allowed: another is a warning. A value that differs only in case or spaces (`Asphalt`) gets a fix |
| `open` | `true`: `values` are suggestions, and another value is information |
| `type` | `text`, `number`, `integer`, `boolean` (yes or no), `date` (ISO 8601, partial allowed: `2024`, `2024-05`), `url`, `wikidata` (`Q42`), `list` (`;`-separated, each item checked) |
| `min`, `max` | the range, in `unit` |
| `unit` | `m`, `km/h`, `t`, `ratio` (`5%` is 0.05), `deg`: values are compared in it (`200 cm` is 2 m), never rewritten |
| `pattern` | a regular expression the whole value matches |
| `replace` | values to replace, each with the tags to use instead, offered as a fix: `{ "zebra": { "tags": ["crossing=uncontrolled", "crossing:markings=zebra"], "reason": "…" } }`. The key is removed unless those tags set it. A replacement's `same_as` names a check that covers that value: the replacement is skipped while that check runs |
| `replaced_by` | for a forbidden key, the key its value belongs in (the fix moves it) |
| `reason` | why, shown with the issue |
| `severity` | `error`, `warning` or `info`, over the one `need` gives. An error blocks uploads: use it rarely |
| `element` | its ISO 19157 element, when not the usual one ([Rules](#rules)) |
| `same_as` | the id of a module's check that says the same (`sw_surface`): skipped while that check runs |

Nothing is ever written to the data unless the user accepts a fix or
picks a value.

### Rules

Each rule is an object with exactly one of these, an `id` (required),
and any of `reason`, `severity`, `element` and `same_as`. The `id`
names the rule: an issue says which rule found it, and a pack that
extends this one replaces or drops the rule by it. In a pack of the
format's earlier name, `mapache-ontology/1`, rules without one get an
id from what they say (`disjoint-sidewalk-curb_ramp`, `when-3`) when it
is installed.

| Rule | Reports… |
| --- | --- |
| `"disjoint": ["a", "b"]` | an object of both classes (a warning) |
| `"implies": { "class": "a", "tags": ["oneway=yes"] }` | those tags written on an object of the class, which has them by definition (information) |
| `"older_than": { "class": "a", "years": 5 }` | objects of the class not edited in that many years (information) |
| `"nodes_of": { "class": "crossing", "node_class": "kerb", "min": 2, "at": "ends" }` | a way of the class with fewer nodes of the other class, at its ends (`"ends"`) or anywhere (`"any"`, the default) |
| `"on": { "class": "kerb", "way_class": "crossing" }` | a node of the class on no way of the other |
| `"connected": { "class": "sidewalk", "to": ["footway", "street"] }` | a way of the class that shares no node with a way of any of the others |
| `"inside": { "class": "bench", "area_class": "park" }` | an object of the class outside every area of the other (a closed way or a multipolygon) |
| `"near": { "class": "drinking_water", "of": "bench", "within": 50 }` | an object of the class with none of the other within that many metres |
| `"when": "highway maxspeed~/mph$/", "say": "{1.tag} in miles"` | an object the query holds on, with that message (a warning); no class needed |

A `when` rule is a query, ` | ` between alternatives, as in
[Conditions](#conditions); `say` is its message, a text or one per
language (`{ "en": "…", "es": "…" }`), where `{0.key}`, `{0.value}` and
`{0.tag}` (`key=value`) are those of the query's first term on the
object, `{1.…}` the second's, of the alternative that held; `reason`
shows under it.

A `when` rule can offer a fix, a button in the Issues tab that runs
only when the user clicks it:

```json
{ "id": "decimal-comma", "when": "height~/,/", "say": "{0.key} with a decimal comma",
  "fix": { "tags": { "{0.key}": "{0.value|replace(',', '.')}" } } }
```

`tags` sets those tags (`null` removes one); its button says the
changes (`height=7.5`) unless `label` says something else. Instead of
`tags`, `action` and `params` run any editor action that edits the data
(`edit.…`, `tool.…`, `relation.…`; see [Actions](../docs/guide/actions-and-mcp.md)),
with the issue's objects selected; then `label` is needed. Keys, values
and labels are filled from the object as messages are, and filters
after `|` work a value out, one after another:

| Filter | Gives |
| --- | --- |
| `replace(',', '.')` | the value with every `,` written `.` |
| `regex('^(\d+) ?mph$', '${1} mph')` | the value with what the regular expression matches replaced (`${1}`: its first group) |
| `lower`, `upper`, `trim` | the value in lower case, in upper case, without spaces around it |

Texts in filters go in single quotes; `\'` is a quote and `\\` a
backslash inside them.

`nodes_of`, `on`, `connected`, `inside` and `near` are warnings unless `severity` says otherwise. `implies`
and `older_than`, and `closed` on a class, are off until the user turns
them on in Settings > Validation; the Analysis tab's quality elements
always count them.

Issues are grouped by ISO 19157 data quality element. Each has a usual
one, and `element` changes it: `omission`, `commission`,
`conceptual_consistency`, `domain_consistency`,
`topological_consistency`, `non_quantitative_attribute`,
`classification_correctness`, `temporal_validity`.

### Presets and fields

The presets a pack holds are offered when tagging (Change type…, the
search) as long as the pack is on; iD's are a pack like any other. A
pack may hold only presets, only checks, or both.

A preset:

| Field | |
| --- | --- |
| `id` | its id; `/` groups them (`amenity/bench`) (required) |
| `name` | its name |
| `terms`, `aliases` | more words it is found by, a list per language (`{ "en": ["seat"], "es": ["asiento"] }`) |
| `geometry` | what it can be: `point`, `vertex` (a node of a way), `line`, `area`, `relation` |
| `tags` | the tags that make it (`*`: any value) |
| `add_tags`, `remove_tags` | written when it is chosen, and taken away when another is (both `tags` by default) |
| `fields`, `more_fields` | field ids: those shown, and those offered on demand |
| `match_score` | which preset wins when several fit (1 by default) |
| `searchable` | `false`: it recognises objects but isn't offered in the search |
| `roles` | a relation's member roles: `{"role": "stop", "label": {…}, "types": ["node"]}` |
| `icon`, `expected_vertices` | its icon's name; presets usual on its vertices, most usual first |
| `location_set` | where it is for, as a field's (below): elsewhere it doesn't name an object and isn't offered; none: everywhere |

A field:

| Field | |
| --- | --- |
| `id` | its id, as presets name it (required) |
| `key`, `keys` | the key it edits, or the keys (an address, access by mode) |
| `label`, `placeholder` | its name, and the hint in an empty box |
| `type` | `text`, `number`, `combo`, `check`, `multicombo`, `radio`, `textarea`, `url`, `tel`, `email`, `address`, `structure`, `checks`, `localized`, `wikidata`, `date`, `colour`, `identifier`, `access` |
| `options`, `option_labels`, `option_descriptions` | the values offered, with their names and descriptions by value |
| `key_labels` | the names of `keys` |
| `universal` | `true`: offered on every preset |
| `requires` | the tag it needs to make sense: `{"key": "oneway", "value": "yes"}` (`key`, and `value`, `value_not` or `key_not`) |
| `geometry` | the geometries it is for (`point`, `vertex`, `line`, `area`, `relation`); none: any |
| `location_set` | where it is for, as iD's `locationSet`: `{"include": ["it"]}`, `{"include": ["001"], "exclude": ["us"]}` (country and region codes, `001` the world); none: everywhere. Elsewhere it isn't offered, and where the place isn't known (a map of another world), the field for everywhere goes first |
| `pattern` | what a valid value looks like, a regular expression; a value that doesn't fit is flagged |
| `url_format` | the address of a value in its service (`https://…/{value}`), for **Open** |
| `separator`, `numbered` | the key holds several values split by this (`;`); `true`: `key:1`, `key:2`… are more values of it |

`deprecated` lists outdated tags, as iD writes them:
`{"old": {"amenity": "swimming_pool"}, "replace": {"leisure": "swimming_pool"}}`.
Every tag in `old` (`*`: any value) is replaced by `replace` (`*` keeps
the value there was; `$1` is the value `*` took). Objects with them are
flagged, with **Upgrade tags**.

## A pack as a folder

A pack can be one JSON file holding everything, or a folder, which is
how Mapache keeps installed packs and easier to read and change: one
file per class. Packs Mapache makes on your computer (from the OSM wiki,
from the presets, JOSM's rules) are kept as one `pack.json` instead:
they have thousands of classes, a file each would be slow to install
and to read, and they are made again rather than edited.

| File | Holds |
| --- | --- |
| `pack.json` | the pack's fields without its content (id, name, version, licence, `extends`…); it may hold content too |
| `classes/<id>.json` | one class, or a list of them; an id with `/` goes in a subfolder (`amenity/bench` in `classes/amenity/bench.json`) |
| `properties.json` | the shared key definitions |
| `rules.json`, or files in `rules/` | rules, each file one rule or a list |
| `assessments.json` | the assessments |
| `mapcss/<name>.mapcss` | the rule files `mapcss` names |
| `presets/<id>.json`, `fields/<id>.json` | one preset or field, or a list of them; an id with `/` goes in a subfolder |
| `deprecated.json` | the outdated tags |

Install a folder as a file (`pack.install {path}` with the folder's
path). Files with other names (a README, notes) are left alone.

## Extending a pack

A pack can build on another one (this catalog's, or any installed pack)
for a project of its own, without copying it. It keeps getting the
base's updates. Installing it brings its base from the catalog when the
base isn't installed. With both turned on, the base is checked inside
the extension, not a second time on its own.

What an extension can do:

- **Add classes.** A new class may be a child of one of the base's
  classes (`parent`).
- **Refine a base class.** A class with a base class's id adds keys,
  tightens or loosens them (`"need": "optional"` silences a key the
  base requires), and changes its label, description, `closed` or
  `same_as`. Each key's constraint is merged over the base's, field by
  field. A refinement can't change which objects belong to the class
  (`match`, `geometry`, `parent`, `abstract`): define a child class for
  that.
- **Replace or drop rules.** A rule with the `id` of a base rule
  replaces it; `"off": true` drops it (a rule of the base's `mapcss`
  files too, by its id there); one with only `id` and `severity`
  (`{ "id": "decimal-comma", "severity": "info" }`) keeps the base's
  rule with another severity. Assessment rules, profiles,
  levels and categories work the same, by `id`. This catalog's rules
  carry ids for that.
- **Add or refine presets and fields.** A preset or field with the id
  of one of the base's refines it: what it says replaces what the base
  said, the rest stays (`mapache-id/` gives iD's `panoramax` field a
  `separator` this way). Outdated tags are added to the base's.
- **Change the checks in code.** Its `checks` go over the base's, by
  code and field.

What you change in Settings > Validation (a rule turned off, another
severity, a check in code) is kept the same way, in an extension Mapache
makes for you: `local-<id>` in the packs folder, holding your changes to
pack `<id>` (to Mapache's own pack, `local-mapache`, for the checks in
code). It isn't listed as a pack: Settings > Packs counts your changes
under the pack, and Discard removes it. It runs with the pack, and over
the extension the pack runs inside; a change to a rule an update took
away is left aside. Ids starting with `local-` are kept for these.

### Example: a shop access survey

A neighbourhood group surveys step-free access to its shops, starting
from [Mapping basics](analysis-basics/pack.json):

```json
{ "format": "mapache-pack/1",
  "id": "shop-access",
  "name": { "en": "Shop access survey", "es": "Accesibilidad de comercios" },
  "version": "1",
  "licence": "CC0-1.0",
  "attribution": "My neighbourhood survey",
  "extends": "analysis-basics",
  "classes": [
    { "id": "shop",
      "properties": {
        "wheelchair": { "need": "required", "values": ["yes", "limited", "no"],
                        "reason": { "en": "the survey records step-free access of every shop" } },
        "opening_hours": { "need": "optional" } } },
    { "id": "supermarket", "parent": "shop", "label": { "en": "Supermarket", "es": "Supermercado" },
      "match": ["shop=supermarket"],
      "properties": { "toilets:wheelchair": { "need": "expected", "values": ["yes", "no"] } } },
    { "id": "entrance", "label": { "en": "Entrance", "es": "Entrada" },
      "match": ["entrance"], "geometry": ["vertex"],
      "properties": {
        "wheelchair": { "need": "expected", "values": ["yes", "limited", "no"] },
        "step_count": { "type": "integer", "min": 0 },
        "door": { "values": ["hinged", "sliding", "revolving", "no"], "open": true } } }
  ]
}
```

- `shop` has the base's id and no `match`: it **refines** the base's
  shop. `wheelchair` goes from optional to required, with its values,
  and `opening_hours`, which the base expects, becomes optional. The
  base's other keys (`name`, `website`…) stay as they were.
- `supermarket` is a **new child** of the base's shop: it takes
  `shop=supermarket`, and carries everything shop does plus
  `toilets:wheelchair`.
- `entrance` is a **new class** of its own.

Turn on `shop-access` (Mapping basics needn't be on: it runs inside).
A supermarket with no `wheelchair` is now a warning, with the survey's
reason. Every other class of Mapping basics (streets, buildings…) is
checked as before.

To see the whole pack as it runs, base included:
`pack.get {id: "shop-access", merged: true}`.

Dropping a rule works by its id. This one keeps OpenSidewalkMap's checks
but not its age rule for pathways:

```json
{ "format": "mapache-pack/1", "id": "my-sidewalks", "name": { "en": "My sidewalks" },
  "version": "1", "licence": "MIT", "extends": "oswm",
  "rules": [ { "id": "pathway-age", "off": true } ] }
```

`extends` names the base by pack id, or by its ontology's IRI.

### In Turtle

On the `owl:Ontology` node:

- `owl:imports <base ontology IRI>` names the base when an installed
  pack has that IRI (packs keep the IRI of the ontology they were
  converted from). `mapache:extends "pack-id"` names it by id, for
  bases that have no IRI (packs in the pack format, generated ones).
  Imports of anything else are ignored.
- Base classes are referred to by IRI, and their local name is the
  class id. `rdfs:subClassOf base:Sidewalk` makes a child. A class
  with a base class's IRI and no `mapache:osmTag` is a refinement, and
  the SHACL shapes that target it add or override its properties.
- `mapache:id` on a rule's blank node (`mapache:nodesOf [ … ]`,
  `mapache:near [ … ]`…) names it. `mapache:dropRule "id"` on the
  ontology drops a base rule. The rules written as plain statements on
  a class (`owl:disjointWith`, `mapache:implies`, `mapache:olderThan`)
  can't carry an id: they get one from what they say
  (`disjoint-sidewalk-curb_ramp`), which `pack.get` shows.

If the base later loses a class or rule the extension names, or is
removed, the extension stops being checked. Settings says why under
it. Mapache never guesses.

## Writing in Turtle: OWL + SHACL with `mapache:` terms

This section assumes OWL and SHACL are known. OWL describes the
classes. SHACL says what each class carries. The `mapache:` terms say
what neither can: which OSM tags make an object one of the classes,
and how strict each rule is. Each statement below becomes a field of
[the pack format](#the-pack-format), where its meaning is described.
[`example-pedestrian/ontology.ttl`](example-pedestrian/ontology.ttl)
uses all of it.

```turtle
@prefix mapache: <https://w3id.org/mapache/ontology#> .
@prefix key: <https://wiki.openstreetmap.org/wiki/Key:> .
```

**Classes (OWL)**

| Statement | In the pack |
| --- | --- |
| `a owl:Class` | a class, its id the IRI's local name |
| `rdfs:subClassOf` | its parent: a child needs its parents' tags too, and carries their constraints |
| `rdfs:label`, `rdfs:comment` (with language tags) | its name and description |
| `owl:disjointWith`, `owl:AllDisjointClasses` | classes that exclude each other |
| `mapache:osmTag "highway=footway"` (several: all of them) | the tags that make an object one of it, each a term of [Conditions](#conditions): `k=v`, `k=v1\|v2`, `k` (present), `-k` (absent), `width>=1.5m`, `\|incline\|>8%`, `ref~/^A/`… |
| Wikidata's `wdt:P1282 "Tag:highway=footway"` / `"Key:kerb"` | the same |
| `mapache:geometry "line"` (`point`, `vertex`, `line`, `area`, `relation`) | where it goes (else its parent's, or anywhere) |
| `mapache:abstract true` | only a parent, never matched itself |
| `mapache:closed true` (or `sh:closed` on its shape) | keys it doesn't list are reported (on request) |
| `mapache:sameAs "mismatched_geometry"` | the check (a module's or the validator's) that already reports its tags on the wrong geometry: its own geometry finding is skipped while that one runs |
| `mapache:implies "oneway=yes"` | tags it has by definition (listing them is reported, on request) |
| `mapache:olderThan 5` | objects not edited in that many years are reported (on request) |
| `mapache:nodesOf [ mapache:nodeClass :Kerb ; mapache:min 2 ; mapache:at "ends" ]` | a way of the class has at least that many nodes of the other class, at its ends (`"ends"`) or anywhere (`"any"`) |
| `mapache:onWay :Crossing` (or `[ mapache:class :Crossing ; … ]`) | a node of the class lies on a way of the other |
| `mapache:connectedTo :Path` (several: any of them; or `[ mapache:class :A, :B ; … ]`) | a way of the class shares a node with a way of one of the others |
| `mapache:inside :Park` (or `[ mapache:class :Park ; … ]`) | an object of the class lies inside an area of the other (a closed way or a multipolygon) |
| `mapache:near [ mapache:class :Bench ; mapache:within 15 ]` | an object of the class comes within that many metres of one of the other |
| `mapache:plainRules """[ { "id": "…", "when": "…", "say": "…" } ]"""` (on the ontology) | its plain rules (`when`), in the pack format's JSON: there is no RDF vocabulary for them |

The blank-node forms of the last five can carry `mapache:reason`,
`mapache:severity`, `mapache:element`, `mapache:sameAs` and
`mapache:id`, as a rule can.

OWL cardinality restrictions aren't read as required keys: OWL is
open-world (a missing value is unknown, not wrong). Say it in SHACL.

**What a class carries (SHACL)**

A node shape with `sh:targetClass`, or a class that is itself a
`sh:NodeShape`. Each `sh:property`:

| Statement | In the pack |
| --- | --- |
| `sh:path key:surface` | the OSM key: an IRI in the wiki's `Key:` namespace (percent-encoded: `key:sidewalk%3Aleft`). It can name alternatives, any of which counts (`addr:street\|addr:place`, encoded), each of which may be a prefix (`sidewalk:*`) |
| `sh:path :material` + `:material mapache:osmKey "material"` | the same, for a property of one's own |
| `sh:minCount 1` | required (a warning when absent) |
| `sh:maxCount 0` | forbidden (a warning when present) |
| `sh:in ( "asphalt" "concrete" )`, `sh:hasValue` | the values allowed |
| `sh:datatype` `xsd:integer`, `xsd:decimal`, `xsd:boolean` (yes/no), `xsd:date`, `xsd:anyURI` | the value's type |
| `sh:pattern` | a regular expression the whole value matches |
| `sh:minInclusive`, `sh:maxInclusive` | the range, in `mapache:unit` |
| `sh:severity` (`sh:Info`; others are warnings), `mapache:severity` (`error`, `warning`, `info`) | how strong (an error blocks uploads: use it rarely) |
| `sh:message`, `sh:description`, `mapache:reason` (languages) | why, shown with the issue |
| `mapache:need` | `required`, `expected` (information when absent), `optional`, `suspicious` (information when present), `forbidden` |
| `mapache:unit` | `m`, `km/h`, `t`, `ratio` (`5%` = 0.05), `deg`: values are compared in it (`200 cm` = 2 m), never rewritten |
| `mapache:open true` | the values are suggestions: others are only information |
| `mapache:type "list"` (`;`-separated), `"url"`, `"wikidata"` | types SHACL lacks |
| `mapache:replace [ mapache:value "zebra" ; mapache:tags "crossing=uncontrolled", "crossing:markings=zebra" ; mapache:reason "…" ]` | a value to replace, offered as a fix (`mapache:sameAs` inside it: the check that covers that value) |
| `mapache:replacedBy "key"` | where a forbidden key's value belongs (offered as a fix) |
| `mapache:element "omission"` | its ISO 19157 element, when not the usual one |
| `mapache:sameAs "sw_surface"` | the module check it duplicates: skipped while that check runs |

**The ontology itself**: `dcterms:title` (name), `dcterms:description`,
`owl:versionInfo`, `dcterms:license` (an SPDX or Creative Commons IRI),
`dcterms:creator`, `dcterms:source`, `foaf:homepage`. `mapache:id`
gives a pack id when the ontology isn't installed from the catalog.

Whatever Mapache doesn't take is listed when the ontology is installed
(Settings shows it under the pack; `pack.install` returns it).

## Assessments

A pack can also rate objects for kinds of people (accessibility),
without making issues: per profile, a level (0–4 by default, from "no
issue detected" to "critical") and whether it can't be passed at all.

```json
"assessments": {
  "profiles": [ { "id": "wheelchair", "label": { "en": "Wheelchair user" } } ],
  "rules": [ { "id": "steps", "when": ["highway=steps"],
               "effects": { "wheelchair": { "level": 4, "impact": { "en": "Step-free passage blocked" }, "impassable": true } } } ] }
```

A rule's `when` takes the [conditions](#conditions) above. `node_when`
lists conditions one of a way's nodes meets, all on the same node (a
crossing's kerb: `kerb=flush` with `tactile_paving=no`). `class` limits
a rule to a class; a rule needs at least one of the three. `effects`
says, per profile, the `level` (0–9), its `impact` and whether it is
`impassable`. Levels can be named and coloured (`levels`: `level`,
`label`, `description`, `colour` as `#rrggbb`), and rules grouped
(`categories`, with `category` on a rule), with `confidence` 0–100.

There is no RDF vocabulary for this. In Turtle it is the same JSON in
one literal on the ontology:

```turtle
: mapache:assessments """{ "profiles": [ … ], "rules": [ … ] }""" .
```

In a mapping file it goes in `pack` (`"pack": { "assessments": { … } }`),
as [`oswm/mapping.json`](oswm/mapping.json) does with OSWM's hazard
rules.

## Mapping files

An ontology that doesn't say its OSM tags can come with a mapping file.
OSM tags are usually missing from other people's ontologies, kept
elsewhere, or in OWL/XML from an editor. The file is JSON, put over the
converted ontology:

```json
{ "format": "mapache-ontology-mapping/1",
  "pack": { "licence": "MIT", "attribution": "…" },
  "classes": { "Sidewalk": { "match": ["highway=footway", "footway=sidewalk"], "geometry": ["line"],
                             "properties": { "surface": { "need": "required" } } } },
  "properties": { },
  "rules": [ { "nodes_of": { "class": "Crossing", "node_class": "Kerb", "min": 2, "at": "ends" } } ] }
```

Class fields are those of [the pack format](#classes) (`match`,
`geometry`, `parent`, `abstract`, `closed`, `label`, `properties`,
`same_as`). Classes the ontology lacks are added. Rules use the pack
format, graph rules (`nodes_of`, `on`, `connected`) included. `ignore`
lists statements the report should leave out, as the report names them
(an editor's own annotations: `"rdfs:domain"`,
`"http://example.com/IRI"`). [`oswm/mapping.json`](oswm/mapping.json)
uses all of it.

## Exporting

Any installed pack can be exported as OWL + SHACL in Turtle with these
terms, with the Ontologies module on: Settings > Packs (the pack's export button), or
`ontology.export {id, path}`. Its classes are
`https://w3id.org/mapache/ontologies/<pack id>#<class id>`, with ids and
keys percent-encoded. What is exported reads back into the same pack.
An extension is exported as it was written: it imports its base, and
the base's classes keep the base's namespace. With `merged: true` it is
exported whole, resolved over its base. Packs whose licence forbids
derivatives aren't exported.
