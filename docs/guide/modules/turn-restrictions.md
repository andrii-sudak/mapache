# Turn restrictions (module)

English · [Español](../es/modules/turn-restrictions.md)

Shows and edits what is allowed at a junction. Turn it on in Settings →
Modules, then select a junction node (three roads or more, or one with
restrictions); selecting a restriction also shows its junction.

The **Turns** panel draws the roads around it. Pick the road traffic comes
from (the round handle at its end), then click a turn: allowed (green) →
forbidden (red, `no_*`) → the only one (blue, `only_*`) → allowed. Turns
one-way streets rule out are grey. Changing a turn writes the restriction
relation, splitting a road that runs through the junction where needed.

![A junction selected: the Turns panel with the way traffic comes from and its turns, one restriction listed](../images/turn-restrictions.jpg)

- Restrictions for some vehicles or hours (`restriction:hgv`,
  `restriction:conditional`, `except`) are shown but left as they are.
- On the map, restrictions show as small signs at the junction (red ring:
  forbidden; blue: the only way; orange: some vehicles or hours).
- The validator reports broken, unknown or contradicting restrictions.
