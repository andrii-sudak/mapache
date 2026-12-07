# Lanes (module)

English · [Español](../es/modules/lanes.md)

Draw and tag a road's lanes from a top-down diagram: lane counts in each
direction, turn arrows, bus and bike lanes, and curbside parking. Enable
the module in **Settings → Modules**; selecting a road adds the
**Lanes** panel in the right sidebar.

![A road selected: its lanes each way in the Lanes panel, drawn lane by lane on the map with bus lanes and turn arrows](../images/lanes.jpg)

## In the Lanes panel

The diagram shows the road looking along its drawn direction (matching
its direction arrows on the map):

- **Lane counts**: click the side arrows, drag the number sideways, or
  double-click it to type a count. Check **Center turn lane** to add a
  shared center lane (`lanes:both_ways=1` with
  `turn:lanes:both_ways=left`, or `right` in left-hand traffic). Roads
  without lane tags show **not set** until you set a number (`0` writes
  `lanes=0` for an unmarked road).
- **Per-lane attributes**: **click a lane** to edit its turn arrows,
  mark it as a bus lane, set additional vehicle access, enter its width,
  or allow lane changes **To the left** or **To the right**. Click
  **Whole road** (or click the lane again) to return to road-level
  fields.
- **Center line and placement**: set the **Center line** style on
  two-way roads and **The way runs along** (`placement`) to align the
  centerline with adjacent segments.
- **Bike lanes and parking**: for each side, choose none, a painted bike
  lane, or a separated bike track; configure parking (lane, bay, half on
  curb, or on curb), orientation, and parking restrictions.
- **Change lanes from here**: splits the road where you click so the
  next section can carry different lane tags.
- **Snap curbs to the road's edges**: aligns `barrier=kerb` nodes on
  the road's crossings to the outer edges of its drawn lanes.

The panel writes standard OSM tags (`lanes`, `lanes:forward|backward`,
`turn:lanes`, `bus:lanes`, `cycleway:left|right`, and `parking:*`) and
reads all common tagging variants.

## Lane connections

Select a junction node where roads with lane tags meet to open **Lane
connections**, a diagram showing numbered lanes on every approach. Click
an incoming road, pick one of its lanes, and then click the outgoing
lanes it connects to; clicking an outgoing lane again cycles through
connected, connected via lane change, and disconnected. This writes a
`type=connectivity` relation. Roads must terminate at the junction —
click **Split the roads here** to split any way passing straight
through.

## On the map

- **Lane rendering (`V`)**: **View → Roads with their lanes** (on by
  default) draws lane-tagged roads at their lane width when zoomed in,
  complete with lane markings, turn arrows, red bus lanes, green bike
  lanes, and smooth junction geometry. Straight lanes show their arrow
  before the end of the road; turning lanes repeat their arrow roughly
  every 50 m (configurable) so you can see where the turn lane begins.
  **View → Zebra crossings** draws marked crossings on top.
- **Stop lines**: drawn where lanes enter a junction, and at traffic
  signals, stop signs, or give-way signs mapped before a junction
  (dashed for give-way). Mapache determines which traffic direction a
  sign applies to from `direction` or `traffic_signals:direction`; if
  absent, it uses the road's one-way direction, or the direction toward
  a single nearby junction. If the direction is ambiguous, no stop line
  is drawn.
- **Opacity and quick toggle**: use the **Opacity** slider (20 to 100%)
  below the option to see underlying aerial imagery markings or click
  features beneath the lanes. Press `V` (or run **Roads with their
  lanes: show/hide** in `Ctrl+K` / `⌘K`; customizable in **Settings →
  Keyboard and mouse**) to toggle the overlay.

## Validator checks

The Lanes module checks for:

- Mismatched lane counts in `turn:lanes`, `bus:lanes`, or access lane
  tags.
- Forward and backward lane counts that don't add up to `lanes`.
- Unknown turn arrow values.
- Directional lane keys used on a one-way road, or bare `turn:lanes` on
  a two-way road.
- Crossing curb nodes that are out of line with the crossing (with a
  one-click fix to snap curbs to the road's edges).
- Legacy `parking:lane` tags (with a one-click migration to
  `parking:*`) and parking orientation tagged without parking.

## Settings

> [!TIP]
> Left- or right-hand traffic is detected automatically from the
> country, with a road's own `driving_side` tag taking precedence. You
> can override the driving side globally in **Settings → Modules →
> Lanes**.

In **Settings → Modules → Lanes**, you can also configure:

- **Detail distance** (**Closer**, **Usual**, **Farther** — farther
  shows more lane-rendered roads at lower zooms, at a higher drawing
  cost).
- **Repeating turn arrows** (toggle and spacing, 20 to 200 m).
- **Mid-block stop lines** at traffic signals, stop signs, and give-way
  signs (junction stop lines are always shown).
- **Bus and bike lane colors**, to match local road markings.
