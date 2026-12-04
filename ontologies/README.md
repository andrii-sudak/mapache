# Ontologies for Mapache

Ontologies here describe kinds of things in OSM and what each should
carry. Mapache's ontology module offers them in Settings > Modules >
Ontologies, converts them into packs on the user's computer, and checks
data against the ones the user turns on.

Anyone can write a pack for a project of their own (a survey, a city's
guidelines, a mapping campaign), from nothing or by extending one of
these. This page says how: [Writing a pack](#writing-a-pack) and
[A first pack](#a-first-pack) to start, [The pack format](#the-pack-format)
for every field, [Extending a pack](#extending-a-pack) to build on
another.

Everything in this folder is compiled into Mapache. When the
repository's `main` can be reached, Mapache uses its copy instead, so
ontologies change without a release.

## Adding an ontology to the catalog

1. Make a folder named by the ontology's id (letters, digits, `-`, `_`,
   `.`). Put in it the ontology (`.json`, `.ttl` or `.owl`), a mapping
   file if it needs one, and a README naming its authors and licence.
2. Add an entry to `catalog.json`:

   ```json
   { "id": "my-ontology", "name": { "en": "…", "es": "…" }, "description": { "en": "…" },
     "licence": "CC0-1.0", "attribution": "…", "format": "turtle",
     "url": "my-ontology/ontology.ttl", "mapping": "my-ontology/mapping.json",
     "version": "1", "homepage": "…" }
   ```

   - `format`: `native` (the pack format), `turtle`, `owl-xml` or
     `jsonschema-osw`.
   - `url` and `mapping` are paths in this folder, or addresses of an
     original kept elsewhere.
   - `licence` and `version` must match the ontology's own.
3. `cargo test -p mapache-mod-ontology catalog` checks that every
   ontology here converts with nothing left out, and that the catalog
   and the ontology agree.

Only ontologies whose licence allows passing them on, for any purpose
(CC0, CC BY, CC BY-SA, ODbL, MIT…; not CC BY-NC), are kept here. An
ontology whose licence forbids derivatives gets an entry pointing to its
original (as the OpenSidewalks Schema does). The user accepts that
licence before installing, and the converted copy stays on their
computer.

## Writing a pack

There are two ways to write one:

- **The pack format**: one JSON file, the format Mapache runs. Every
  feature is there, nothing needs to be known beforehand, and Mapache
  reads it as it is. Start here.
- **OWL + SHACL in Turtle**, with a few `mapache:` terms for what
  neither says (the OSM tags of a class). For those who already write
  ontologies and want one that other tools read too. Mapache converts it
  into a pack, and lists whatever it couldn't take.
  [Writing in Turtle](#writing-in-turtle-owl--shacl-with-mapache-terms)
  covers it, and assumes OWL and SHACL are known.

Any installed pack can be exported to Turtle, so starting in JSON
doesn't close that door ([Exporting](#exporting)).

**Installing it, and seeing each change.** Install your file once:
Settings > Modules > Ontologies > **Add a pack file…**, or
`ontology.install {path}`. Packs start off: turn yours on in the same
list. While Mapache is open, each save of that file (or of its mapping
file) installs it again. The status bar says so, and the Ontologies
panel, the Issues tab and the Analysis tab use the new version. A
save that can't be read, a half-written file or a mistake, leaves the
pack as it was, and Settings shows why under the pack until the next
save. Changing the `id` in the file replaces the old pack, which stays
on if it was.

To see what a pack makes of an object, select it: the **Ontologies**
panel shows its classes, what doesn't fit, and the classes it nearly
belongs to with the tag each one misses ("Not Bench: needs
amenity=bench"). To see it over a whole area, turn on the Analysis
module and use its tab.

## A first pack

A walking group wants to survey the benches and drinking water along its
routes. Save this as `rest-and-water.json`:

```json
{ "format": "mapache-ontology/1",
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
this catalog, see [Adding an ontology to the catalog](#adding-an-ontology-to-the-catalog).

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
| `format` | `"mapache-ontology/1"` (required) |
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

| Condition | Holds when the object… |
| --- | --- |
| `highway=footway` | has that value |
| `highway=footway\|path` | has one of those values |
| `kerb` | has the key, any value |
| `-name` | doesn't have the key |
| `width>=1.5 m`, `maxspeed<30 km/h`, `lanes>2` | has a number over or under that (`>`, `>=`, `<`, `<=`), read in the unit written (`150 cm` is 1.5 m); a value that isn't a number fails |
| `\|incline\|>8%` | the same, with the value's sign ignored (a slope up or down) |

Units in conditions: `m` (and `cm`, `mm`, `km`, `ft`, `in`, `mi`),
`km/h` (`mph`, `knots`), `t` (`kg`, `lbs`), `%`, `°`.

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

Each rule is an object with exactly one of these, plus any of `id`,
`reason`, `severity`, `element` and `same_as`. An `id` lets a pack that
extends this one replace or drop the rule.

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

The last five are warnings unless `severity` says otherwise. `implies`
and `older_than`, and `closed` on a class, are off until the user turns
them on in Settings > Validation; the Analysis tab's quality elements
always count them.

Issues are grouped by ISO 19157 data quality element. Each has a usual
one, and `element` changes it: `omission`, `commission`,
`conceptual_consistency`, `domain_consistency`,
`topological_consistency`, `non_quantitative_attribute`,
`classification_correctness`, `temporal_validity`.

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
  replaces it; `"off": true` drops it. Assessment rules, profiles,
  levels and categories work the same, by `id`. This catalog's rules
  carry ids for that.

### Example: a shop access survey

A neighbourhood group surveys step-free access to its shops, starting
from [Mapping basics](analysis-basics/pack.json):

```json
{ "format": "mapache-ontology/1",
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
`ontology.get {id: "shop-access", merged: true}`.

Dropping a rule works by its id. This one keeps OpenSidewalkMap's checks
but not its age rule for pathways:

```json
{ "format": "mapache-ontology/1", "id": "my-sidewalks", "name": { "en": "My sidewalks" },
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
  can't carry an id. To change one, write the extension in the pack
  format.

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
| `mapache:osmTag "highway=footway"` (several: all of them) | the tags that make an object one of it: `k=v`, `k=v1\|v2`, `k` (present), `-k` (absent), `k>n` / `k>=n` / `k<n` / `k<=n` with a unit (`width>=1.5 m`, `\|incline\|>8%`) |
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
(Settings shows it under the pack; `ontology.install` returns it).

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
terms: Settings > Modules > Ontologies (the pack's export button), or
`ontology.export {id, path}`. Its classes are
`https://w3id.org/mapache/ontologies/<pack id>#<class id>`, with ids and
keys percent-encoded. What is exported reads back into the same pack.
An extension is exported as it was written: it imports its base, and
the base's classes keep the base's namespace. With `merged: true` it is
exported whole, resolved over its base. Packs whose licence forbids
derivatives aren't exported.
