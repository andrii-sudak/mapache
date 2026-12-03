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
duplicate nodes, unclosed areas, untagged objects. Click one to frame it;
**Fix** repairs it as an undoable edit. The eye button ignores a warning
(right-click: every one like it, or turn off its check for good); errors
can't be ignored. Settings > Validation lists what you ignored, to show
each one again. Problems of
one kind found more than once fold into a group with their count, and
the module or rule file they come from; its button selects them all.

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

**Sign in** opens your browser; no password passes through Mapache.
Settings > Services holds your accounts on each server; the one you pick
decides where downloads come from and uploads go, and switching to
openstreetmap.org asks first. **Your changesets** (File menu) lists your
recent changesets, to see their discussion, comment, upload into an open
one or close it.

Tip: to add a second account on the same server, sign out of the website
in your browser first, or it signs you in as the same account again.

## Validation rules of your own

Settings → Validation turns checks on and off and adds JOSM's tag-checker
rules (**Get JOSM's rules**, a file or a web address). **My rules** makes
a rule without writing MapCSS (which objects must or must not have which
tags), and **Try on the data** shows what it would flag. They're saved as
MapCSS, so JOSM can use them too.
