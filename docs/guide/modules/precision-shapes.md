# Precision shapes (module)

English · [Español](../es/modules/precision-shapes.md)

Design areas on a plane in metres (exact sides,
lined-up vertices, symmetry, holes), then place them on the map. Turn it
on in Settings → Modules, then press the compass button in the top bar
(or Ctrl+K / ⌘K → **Precision shapes**).

![The Precision shapes window with a building opened from the map: its sides and angles measured, its size and turn as numbers](../images/precision-shapes.jpg)

## Drawing

- Add a rectangle A × B or a regular polygon of N sides, or draw a shape
  corner by corner, with holes inside it. Several shapes make one design.
- Click a vertex to set its coordinates, the side after it and the angle
  inside by numbers; a double click on a side adds a vertex.
- **Level**, **Plumb** and **Spread** line up and space selected
  vertices; **Mirror** flips the shape picked.
- The shape picked can be set as a whole (place, size, turn, slant), as
  in a drawing program.
- **Dimensions** shows sides, angles and sizes; **Symmetry** keeps a
  vertex and its mirror moving together.
- **Axes** turns the axes the shapes are measured in.

The window has its own undo (Ctrl+Z / ⌘Z, Ctrl+⇧+Z / ⇧⌘Z with the pointer over it).

## Tracing

**Under it** lays the map's imagery and, with **Photo…**, a plan of yours
under the plane. **Calibrate** sizes the photo from two points a known
distance apart.

## Placing and editing areas on the map

**Place with a click on the map** or **Place in the middle of the map**
puts each shape on the map as an untagged closed way (a multipolygon if
it has holes); choose its type after.

Select closed ways or multipolygons on the map and press the compass
button to open them. **Put back on the map** writes your changes where
they were, as one step, keeping their tags. **Make it a new design**
forgets where it came from.

Tip: a hole can't be added to an area drawn as one way; make it a
multipolygon first.
