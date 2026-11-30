# Ontologies for Mapache

Ontologies here describe kinds of things in OSM and what each should
carry. Mapache's ontology module offers them in Settings → Modules →
Ontologies, converts them into packs on the user's computer, and checks
data against the ones the user turns on.

Everything in this folder is compiled into Mapache. When the
repository's `main` can be reached, Mapache uses its copy instead, so
ontologies change without a release.

## Adding an ontology

1. Make a folder named by the ontology's id (letters, digits, `-`, `_`,
   `.`). Put in it the ontology (`.ttl` or `.owl`), a mapping file if it
   needs one, and a README naming its authors and licence.
2. Add an entry to `catalog.json`:

   ```json
   { "id": "my-ontology", "name": { "en": "…", "es": "…" }, "description": { "en": "…" },
     "licence": "CC0-1.0", "attribution": "…", "format": "turtle",
     "url": "my-ontology/ontology.ttl", "mapping": "my-ontology/mapping.json",
     "version": "1", "homepage": "…" }
   ```

   - `format`: `turtle`, `owl-xml`, `jsonschema-osw` or `native`.
   - `url` and `mapping` are paths in this folder, or addresses of an
     original kept elsewhere.
   - `licence` and `version` must match the ontology's own.
3. `cargo test -p mapache-ontology catalog` checks that every ontology
   here converts with nothing left out, and that the catalog and the
   ontology agree.

Only ontologies whose licence allows passing them on, for any purpose
(CC0, CC BY, CC BY-SA, ODbL, MIT…; not CC BY-NC), are kept here. An
ontology whose licence forbids derivatives gets an entry pointing to its
original (as the OpenSidewalks Schema does). The user accepts that licence before installing, and the
converted copy stays on their computer.

## Writing one: OWL + SHACL with `mapache:` terms

OWL describes the classes. SHACL says what each class carries. The
`mapache:` terms say what neither can: which OSM tags make an object one
of the classes, and how strict each rule is.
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
`mapache:severity`, `mapache:element` and `mapache:sameAs`, as a rule
can.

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
| `mapache:replace [ mapache:value "zebra" ; mapache:tags "crossing=uncontrolled", "crossing:markings=zebra" ; mapache:reason "…" ]` | a value to replace, offered as a fix |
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

An ontology can also rate objects for kinds of people (accessibility),
without making issues: per profile, a level (0–4 by default, from "no
issue detected" to "critical") and whether it can't be passed at all.
There is no RDF vocabulary for this. In Turtle it is the
pack format's JSON in one literal on the ontology:

```turtle
: mapache:assessments """{ "profiles": [ { "id": "wheelchair", "label": { "en": "Wheelchair user" } } ],
  "rules": [ { "id": "steps", "when": ["highway=steps"],
               "effects": { "wheelchair": { "level": 4, "impact": { "en": "Step-free passage blocked" }, "impassable": true } } } ] }""" .
```

In a mapping file it goes in `pack` (`"pack": { "assessments": { … } }`),
as [`oswm/mapping.json`](oswm/mapping.json) does with OSWM's hazard
rules. A rule's `when` takes the conditions above. `node_when` lists
conditions one of a way's nodes meets, all on the same node (a
crossing's kerb: `kerb=flush` with `tactile_paving=no`). `class`
limits a rule to a class. Levels can be named and coloured (`levels`),
and rules grouped (`categories`), with `confidence` 0–100.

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

Class fields are those of Mapache's pack format (`match`, `geometry`,
`parent`, `abstract`, `closed`, `label`, `properties`, `same_as`). Classes the
ontology lacks are added. Rules use the pack format, graph rules
(`nodes_of`, `on`, `connected`) included. `ignore` lists statements the
report should leave out, as the report names them (an editor's own
annotations: `"rdfs:domain"`, `"http://example.com/IRI"`).
[`oswm/mapping.json`](oswm/mapping.json) uses all of it.

## Exporting

Any installed pack can be exported as OWL + SHACL in Turtle with these
terms: Settings → Modules → Ontologies (the pack's export button), or
`ontology.export {id, path}`. Its classes are
`https://w3id.org/mapache/ontologies/<pack id>#<class id>`, with ids and
keys percent-encoded. What is exported reads back into the same pack.
Packs whose licence forbids derivatives aren't exported.
