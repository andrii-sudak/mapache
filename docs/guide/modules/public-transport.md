# Public transport (module)

English · [Español](../es/modules/public-transport.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

For bus routes in the PTv2 scheme (`public_transport:version=2`). Turn it
on in Settings → Modules → Public transport; its tools are under Tools →
Public transport, and its panels show when you select a route, a line or a
stop area.

- **New route** (also from the radial menu on a stop) makes a PTv2 route
  with a small form for the vehicle, number (`ref`), network, operator and
  colour, and starts **Edit on the map**.
- **Edit on the map**: click stops or platforms in order and the route is
  traced between them along streets the vehicle may drive; click a street
  beside the route to send it that way. Backspace undoes the last click;
  Enter or Esc finishes.
- A selected route shows a summary (do the ways connect, are the stops in
  order, are roles right, are one-ways respected), its **Stops** and
  **Ways**, and on the map arrows, numbered stops and gaps in red.
- **Fill gaps** closes gaps by the shortest path the vehicle may use;
  **Reverse** turns the route around; **Sort members** and **Fix route
  roles** tidy its members.
- A **line** (`type=route_master`) lists its routes and whether they agree.
  **Create line** makes one from a route; **Create return route** copies a
  route the other way round into it.
- A **stop area** shows its stops, platforms and the routes calling there.

![A bus route selected: its stops numbered on the map, its checks and its stops in the panel](../images/public-transport.jpg)

The validator reports gaps, stops out of order, wrong roles, ways buses
can't use and missing tags. PTv1 routes are left alone.
