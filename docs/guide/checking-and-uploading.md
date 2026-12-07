# Checking and uploading

English · [Español](es/checking-and-uploading.md)

Mapache checks your edits as you make them and shows you everything an
upload would send before it goes. Uploads go to the OSM *development
server* (a sandbox for testing) by default, until you pick
openstreetmap.org in Settings > Services. The development server holds only
scattered test data: to work on your area's real data, switch to
openstreetmap.org first.

## Issues

The Issues tab (⚠ on the left) lists problems in what you created or
modified: crossings without a junction, outdated tags, likely typos,
duplicate nodes, unclosed areas, untagged objects, values that don't fit
their field (a Panoramax picture id that isn't one). Click one to frame it;
**Fix** repairs it as an undoable edit. The eye button ignores a warning
(right-click: every one like it, or turn off its check or its pack's
rule for good); errors
can't be ignored. Settings > Validation lists what you ignored, to show
each one again. Problems of
one kind found more than once fold into a group with their count, and
the module or pack they come from; its button selects them all.

![The Issues tab with an outdated tag, its Fix button beside it](images/issues.jpg)

## Review & Upload

**Review & Upload** (cloud button, Ctrl+⇧+U / ⇧⌘U) lists the created, modified and
deleted objects, highlighted on the map, with the validator's verdict
(errors block the upload) and a suggested changeset comment. Under
**Source** it offers the imagery shown while you edited (not maps drawn
from OSM data): click one to add it. **Export
.osc** saves the changes as a file instead. A file from another editor
that doesn't say which server its objects are from can't be uploaded
until **Check it against** that server finds them there at the same
versions. **Upload Selection…** (File
menu) sends only the selected objects' changes.

In that list, and in the Changes to upload tab, point at a modified
object to see on the map what you changed in it: how it was (dashed),
vertices you added (green), removed (red ✕) and moved (orange, with a line
from where they were).

When 10 objects or more were changed at once (with Find and Replace in
Tags or a macro), the review says so: that's an automated edit, and the
[code of
conduct](https://wiki.openstreetmap.org/wiki/Automated_Edits_code_of_conduct)
asks for the changeset to be marked as such. **Mark as mechanical** adds
`mechanical=yes` and a `description` tag, where you put the link to the
wiki page that documents it. Nothing is added unless you click it. See
also [Automation](automation.md).

If the connection drops and Mapache can't tell whether an upload arrived,
it stops further uploads until you **Check the changeset again**:
uploading blindly could create objects twice.

![Review changes: three new objects, no problems found, the suggested changeset comment](images/review.jpg)

## Accounts and changesets

Settings > Services lists your accounts, on any server, as many as you
use (one for your own mapping, another for an import, say). Each row
says its server (the development server is marked **Test**) and whether
it is signed in. To add one, pick its server, type its user name and
click **Add account**; then **Sign in…** on its row opens your browser,
so no password passes through Mapache. **Sign out** keeps the account in
the list; ✕ takes it out. The account you pick is the one in use: its
server is where downloads come from and uploads go, and switching to
openstreetmap.org asks first. With more than one signed in on a server,
**Upload as** in Review changes picks which one uploads.

The browser signs in as whoever is signed in to the site there. If that
isn't the account on the row, Mapache doesn't keep it and says so: sign
out of the site (the link beside the message), then sign in again.

**Your changesets** (File menu) lists your recent changesets, to see
their discussion, comment, upload into an open one or close it.

## Validation rules of your own

Settings > Validation turns each check on and off and gives it another
severity (Error, Warning, Info, or Default: its own). Checks that the
data holds together (a way with fewer than two nodes, a reference to a
deleted object, a broken multipolygon, an empty relation) are always on.
**Packs' rules** lists the rules of each pack turned on: turn one off,
or give it another severity. Your changes are kept apart from the pack,
so an update of it keeps them; Settings > Packs counts them under the
pack, and **Discard** puts the pack's own back.

In Settings > Packs, under Other packs, **Get JOSM's rules** downloads
JOSM's tag checks and makes them a pack on your computer, JOSM's rules.
**Add a file…** and the address field do the same with any rule file
in JOSM's MapCSS (`.mapcss`): each becomes a pack, turned on. Like every pack, they
check what you edit. Most rules become plain rules; those that need
more than a search (another object, an expression) run as JOSM wrote
them, and the pack's notes list them. **My rules** makes
a rule without writing MapCSS: which objects (a search, as in the search
box: `highway -surface`), what to say of them, how serious it is, and
optionally a fix (`surface=asphalt -surface:note`). **Try on the data**
shows what it would flag. **My MapCSS** keeps rules you write in
MapCSS. Your rules are a pack of their own, My rules, listed in
Settings > Packs, where you can turn them all off at once.

## Packs

Checks also come in **packs**: rules on tags, and kinds of things with
what each should carry. Settings > Packs lists them; turn each on or
off.

- **Default packs**: Mapache's own checks, **iD's presets** (the kinds
  of objects you pick when tagging, their fields and the outdated tags)
  and **Mapache for iD's presets** (what Mapache adds to them) are
  installed and kept up to date by Mapache. Until they are downloaded,
  the copies built into Mapache run. You can turn them off, not remove
  them. Mapache for iD's presets runs iD's inside it: with both off, the
  editor offers no presets but those of other packs.
- **Get more** from the catalog, from a web address, or from a file
  (**Add a file…**). Packs start off; rule files and JOSM presets
  files become packs turned on. A pack whose licence isn't open is
  asked about before it is installed. A pack added from a file is
  installed again each time you save that file. Ontologies in OWL +
  SHACL or JSON Schema need the [Ontologies](modules/ontologies.md)
  module, which converts them.
- **Change one**: each pack is a folder in Mapache's settings folder,
  `packs/<id>/`. Its files can be edited by hand, and the
  pack then says **Edited**; **Restore** puts it back as it came.
  **Duplicate** makes a copy of your own that updates never reach, and
  takes the pack's place. **Extend** makes an empty pack over it, for
  your changes, while the pack's updates still arrive.

How to write a pack: [`packs/README.md`](../../packs/README.md).
