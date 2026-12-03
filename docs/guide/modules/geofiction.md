# OpenGeofiction (module)

English · [Español](../es/modules/geofiction.md)

> [!NOTE]
> **Early development.** This module works, but much is still missing and
> it may change. Check what it does before you upload.

[OpenGeofiction](https://opengeofiction.net) is a shared fictional world,
mapped with the same software as OpenStreetMap. This module lets Mapache
edit it. Turn it on in Settings > Modules > OpenGeofiction. Nothing of it
shows while it is off.

## OpenGeofiction mode

Turning the module on doesn't change anything by itself: it makes
OpenGeofiction available. Choosing it as the server in use in
Settings > Services turns on **OpenGeofiction mode**. Mapache asks
first, and says what changes:

- A new session starts: every layer closes, and the clipboard and the
  history empty. If you have unsaved edits, Mapache asks what to do with
  them first, as on quitting.
- Downloads, uploads, notes and place search go to OpenGeofiction.
- What is made for real places is turned off (see below).
- Only OpenGeofiction's data comes in: files and sessions saved from
  OpenStreetMap's data don't open, and "Edit" links from other sites are
  refused. An autosave of the other mode stays, to recover after
  switching back.

Each server keeps its own recent files, recent downloads and work to
pick up again: the start window shows those of the server in use only.

While it lasts, "OpenGeofiction mode" shows at the top of the window,
and the start window says where uploads go.
Choosing the development server or openstreetmap.org again in
Settings > Services goes back to normal mode, with a new session too.
So does turning the module off while OpenGeofiction is in use.

## Using it

- **Settings > Services** gets an OpenGeofiction box. Sign in there and
  pick it as the server in use.
- **Its maps**, OpenGeofiction Carto and OpenGeofiction Topo, are among the
  imagery while OpenGeofiction is in use (never on OpenStreetMap). Carto is the background while OpenGeofiction is in use, unless
  you chose another one to start with. While it is in use, imagery of real
  places isn't shown: switching to it takes away what was open, and it
  can't be added from the menu, the imagery browser or a link. Its maps
  and imagery you added by its address still can.
- **Large areas, polygons and queries** come from its own Overpass, never
  from OpenStreetMap's.
- **"Edit" links** ("Edit with Remote Control" on opengeofiction.net, its
  wiki and its overpass turbo) load OpenGeofiction's data. In normal mode,
  such a link asks to turn on OpenGeofiction mode first, and is carried
  out once in it. In OpenGeofiction mode, a link from another site asks
  to go back to normal mode the same way (the development server stays
  the one in use; the link's data comes from openstreetmap.org into a
  layer of its own). With the module off, a link from OpenGeofiction's
  sites only says to turn it on. Some browsers don't say which site sent
  a link: in OpenGeofiction mode it is taken as OpenGeofiction's, and in
  normal mode, with the module on, Mapache asks which map it is for.
- The Download Area bar offers only OpenGeofiction while in its mode,
  and only OpenStreetMap's servers in normal mode.

## Its data and OpenStreetMap's

> [!IMPORTANT]
> OpenGeofiction's rules forbid copying OpenStreetMap's data, real-world
> geography, or real companies and brands into it, and you can be blocked
> for it. See its [site
> policies](https://wiki.opengeofiction.net/index.php/OpenGeofiction:Site_policies).

Mapache keeps the two maps apart:

- A layer belongs to the server its data came from. It can't be uploaded
  to the other map, not even the objects you drew in it.
- Objects copied from a layer of one map can't be pasted into a layer of
  the other. Pasted into a new layer, they tie it to their map.
- A busy Overpass never hands a query to another map's Overpass.

What Mapache can't see is up to you: text pasted from other programs,
files that don't say where their data came from, and imports. An `.osm`
file saved from an OpenGeofiction layer remembers its server only for
Mapache: another editor, such as JOSM, may offer to upload it wherever it
is set to.

## Good to know

- In OpenGeofiction mode, Settings hides what belongs to real places
  (OpenStreetMap's Overpass instances, imagery keys, street-level
  photos), and the Brands module says it doesn't work on this map.
- Signing in needs this build to have an app registration on
  OpenGeofiction. Without one, the box says so.
- OpenGeofiction's sign-in doesn't let apps read your GPS traces, so
  **Your GPS traces…** doesn't work there.
- Features made for real places are off on OpenGeofiction's data, and
  say so where they would show: brand suggestions and their checks,
  Wikidata (its field is plain text, its items aren't checked),
  street-level photos, the 3D view's terrain (the ground is flat), and
  imagery of the Earth (Add imagery offers OpenGeofiction's maps and your
  own). Traffic drives on the right unless a road says otherwise or
  Settings > Modules > Lanes picks a side.
- OpenGeofiction's place search is refreshed weekly: new names can take a
  few days to be found.
