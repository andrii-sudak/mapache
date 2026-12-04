# Sidewalks (module)

English · [Español](../es/modules/sidewalks.md)

Map a street's sidewalks and crossings, tagged on the street or drawn as
ways of their own. Off until turned on in Settings → Modules.

## A street's sidewalks

Select a street and the panel shows **Sidewalks**: the street seen
across, left and right as seen along the way. Click a side (or the road,
for both) and say whether it has a sidewalk (Sidewalk / None / Drawn
apart / Unknown), its surface, width and state. This writes the street's
`sidewalk:both|left|right` tags and their `:surface`, `:width` and
`:smoothness`.

A side whose sidewalk is drawn apart lists the sidewalk ways running
along it: click one to select it. Under each, what this module's checks
find on it and, with the [Ontologies](ontologies.md) module on, what
the enabled packs still expect of it (a key lacking, a sidewalk not
joined to the crossings…).

**Create sidewalk way** draws a side's sidewalk as a `footway=sidewalk`
way, at the **Distance from street** and **Distance from buildings** you
set; pointing at the button previews it on the map. With **With
crossings over the streets** it also draws crossings where the sidewalk
stops, kind left to review.

![A street selected: its sidewalks each side in the Sidewalks panel, and the crossings diagram](../images/sidewalks.jpg)

## Crossings

Select a junction of streets (or a crossing) and **Crossings** shows its
roads with the crossing over each. Pick one and choose None / Unmarked /
Marked / Traffic lights, its markings, its kerbs and tactile paving. A
new crossing is drawn as a `footway=crossing` way across the road with
`barrier=kerb` nodes at its edges.

## A sidewalk drawn apart

Select it and **Sidewalk** shows how far it is from its street, with
buttons to move it (keeping its connections), **Free move**, **Parallel
to the street** and **Split by facades** (one piece per building).

## Many streets at once

Select several streets (⇧ + drag a box) and **Create sidewalk ways**
draws sidewalks on each side not tagged `no`, crossings at the
junctions and rounded corners: a connected network in one undo step.
Generated crossings have no kind yet; review them.

## Tips

- View tab → **Color sidewalks by surface** shows sidewalks and
  crossings in their surface's color (magenta: not mapped yet).
- With a photo layer on, the street's panel lists Mapillary and
  Panoramax photos within 20 m, to check the sidewalks from street level.
- Checks flag crossings of unknown kind or without kerbs, and
  sidewalks without `surface`.
- Surfaces suggested elsewhere (e.g. an AI classifier such as Deep
  Pavements, as GeoJSON points with a `surface` property) come in as a
  reference layer: click its row in Layers to copy that property to the
  ways nearby that have none.
