# GPS traces, photos and notes

English · [Español](es/traces-photos-notes.md)

Bring in what you gathered on the ground and what others reported, and keep
your whole work in a session file. Photos and notes are layers added from
Layers → Photos and notes → +.

## Traces and photos

- **GPX** files open as reference layers. **Convert to data** (right-click the
  layer, or the bar of a selected line) copies its lines and points into the
  data layer as new, simplified ways and nodes, ready to tag. Only with
  sources whose license allows it in OSM.
- **Your GPS traces on OpenStreetMap**: Layers → Reference → + → **Your GPS
  traces…** lists the traces you uploaded (private ones too); **Open** puts
  one on the map as a reference layer. The first time, Mapache asks you to
  sign in again to allow reading your traces.
- **GPS traces in view**: in the same menu, every public trace on
  OpenStreetMap in the view, together as one reference layer. Traces whose
  owner made them identifiable show as lines; the rest come as loose dots
  (OSM sends their points out of order, so no one's route can be read), and
  still show which streets people walk.
- **Panoramax photos** and **Mapillary photos** (needs a client token in
  Settings > Services): click a dot to see the photo. When a source's
  photos don't load, why shows under its layer until they do. Panoramax
  photos come from api.panoramax.xyz, the catalog of every Panoramax
  server; if your network blocks it, give another server (such as
  explore.panoramax.fr) in Settings > Services > Street photos.
- **Your photos…**: the JPEGs of a folder, placed by their GPS position and
  facing their direction.

![Panoramax street photos and OSM notes as layers over the data, in the Photos and notes group](images/photos-notes.jpg)

## OSM notes

The **OSM notes** layer shows the area's notes, grouped under it as **My
notes**, **Open** and **Resolved**. Signed in with the notes permission, you
can comment, resolve, reopen and create them (N, or the note button in the
top bar while the layer is on).

## Sessions

**File → Save Session… / Open Session…** (also Ctrl+O / ⌘O) keep the whole work
in one `.mapache` file, as JOSM's .joz: layers with their edits, imagery, the
view and the open panels, but not the undo history. **New Session** (File menu)
starts again from nothing. **Autosave** keeps unsaved edits every minute and
offers them back after a crash. `.osc` files open as pending edits, ready to
upload.

Quitting (Ctrl+Q / ⌘Q, closing the window, or the Dock, logging out) or
starting a new session with edits not saved or uploaded asks first: **Save**
each layer to its file, **Save Session…**, **Review & Upload Changes…**, or go
on without them. If the system ends Mapache anyway, the edits are autosaved
once more and offered back next time.
