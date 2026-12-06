# Lanes (module)

English · [Español](../es/modules/lanes.md)

Draw and tag a road's lanes as you see them from above: how many each
way, their turn arrows, bus and bike lanes, parking. Turn it on in
Settings → Modules. With one road selected, the properties panel shows
**Lanes**.

![A road selected: its lanes each way in the Lanes panel, drawn lane by lane on the map with bus lanes and turn arrows](../images/lanes.jpg)

## In the Lanes panel

The road is drawn as seen along the way (its arrows on the map).

- How many lanes each way: click the arrows at its sides, drag the
  number sideways or double-click it to type one. A checkbox adds a
  centre turn lane (`lanes:both_ways=1` and `turn:lanes:both_ways=left`,
  or `right` where traffic drives on the left). A road with no lane tags
  says **not set** until you give it a number (0 is `lanes=0`, a road
  without lane markings).
- **Click a lane** to give it turn arrows, make it a bus lane, say who
  else may use it, set its width, and whether it may be left **To the
  left** or **To the right**. **Whole road** (or a second click) goes
  back to the road's own fields.
- **Centre line** (two-way roads) and **The way runs along** (where on
  the road the way is drawn, `placement`).
- **Bike lanes and parking** for each side: none, a lane or a track;
  parking in a lane, a bay or on the kerb, how cars stand, and its
  restrictions.
- **Change lanes from here** cuts the road where you click, so the piece
  after it gets lanes of its own.
- **Snap kerbs to the road's edges** puts the kerbs of the road's
  crossings on the edges of the road as drawn.

It writes `lanes`, `lanes:forward|backward`, `turn:lanes`, `bus:lanes`,
`cycleway:left|right` and the parking keys; every usual form is read.

## Lane connections

Select a junction node where roads with lanes meet and the panel shows
**Lane connections**: a drawing of the junction with each road's lanes
numbered. Click the road you come in on, one of its lanes, then the
lanes it goes on to; clicking again cycles connected, connected by
changing lanes, not. This writes a `type=connectivity` relation. The
roads must end at the junction: **Split the roads here** splits those
going through.

## On the map

View → Roads with their lanes (on by default) draws roads with tagged
lanes, zoomed in, as wide as their lanes with their markings, turn
arrows, bus lanes in red and bike lanes in green, shaped into their
junctions. A lane that goes straight on has its arrow before the
road's end; one that turns has it again about every 50 m along the
road (another distance in the settings), so you see where the turn lane
starts. View → Zebra crossings
paints marked crossings on them.
Stop lines go where lanes come into a junction, and at a traffic signal,
stop or give way mapped on the road before it (dashed for a give way),
across the lanes of the traffic it is for: as its `direction` or
`traffic_signals:direction` says, else a one-way road's way, else the
way to a junction near on one side only. When that can't be told, none
is drawn.
Below them, **Opacity** (20 to 100 %) lets the imagery's markings show
through, to line lanes up with them or to click a road under them. V shows
and hides them (also **Roads with their lanes: show/hide** in the
command palette, Ctrl+K / ⌘K; another key in Settings > Keyboard and
mouse).

Tip: traffic drives on the right or left depending on the country; a
road's own `driving_side` tag wins, and Settings → Modules → Lanes can
set one side for everywhere.

Settings > Modules > Lanes also sets how they're drawn: from how close
(**Closer**, **Usual**, **Farther**: farther shows more roads with their
lanes and takes longer to draw), whether a turning lane's arrow repeats
along the road and how often (20 to 200 m), whether stop lines are drawn at signals, stops and give
ways along a road (those where lanes come into a junction always are),
and the colours of bus and bike lanes, as they're painted where you map.
