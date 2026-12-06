# 3D view (module)

English · [Español](../es/modules/3d-view.md)

See the data around you in 3D, to check heights, roofs, widths and
bridges at a glance. Turn it on in Settings → Modules → 3D view, then
open it with Ctrl+K / ⌘K → "3D view". It is the same window the
[Buildings](buildings.md) module opens.

![The 3D view in Colour mode: the Basílica del Pilar in Zaragoza with its towers and domes, the streets around and the Ebro](../images/3d-view.jpg)

## What it shows

The active layer's data around where it looks, 1 km by default (500 m to
3 km in the distance menu next to **Layers**; farther needs a better
GPU). The **Layers** menu turns on and off Ground, Water, Roads,
Railways, Barriers, Buildings (with roofs and parts when the Buildings
module is on), Trees and Places.

- **Imagery on the ground** lays the map's imagery under the view.
- **Terrain** (off by default: it downloads) lays everything on the
  ground's elevation; **Spain: IGN MDT** uses the IGN's finer bare-earth
  model there.
- **Below ground** shows tunnels and underground levels.
- **Show guesses** tints in orange what is drawn with a usual value (a
  building's or tree's height, a road's width, a bridge's layer), so you
  see what still needs mapping.

The view only reads: those usual values are never written.

## Moving around

Drag turns the scene, right-drag (or ⇧-drag) moves it, scroll zooms, F
frames the selection. **Select** (on by default): pointing at something
names it, a click selects it. **Follow the map** moves the view and the
2D map together: moving the map moves the view to its middle, and
walking or moving the view moves the map. **Walk** puts the eye at 1.7 m: drag to look around,
W A S D to move (⇧ faster).

Modes: **Shaded**, **Colour** or **Wireframe**.

## Window and export

The maximize button in its title bar makes it fill Mapache's window.
**Own window** moves it to a window of its own, for another screen;
there **Full screen** and **Into the main window** are offered.

**Export…** writes what the view shows to a `.glb` (glTF) or `.obj` file
for 3D software.
