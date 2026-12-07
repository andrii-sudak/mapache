# Presets and tags

English · [Español](es/presets-and-tags.md)

Presets give each kind of feature a name and a form, so you can tag a café or
a bus stop without remembering its keys. All of iD's presets and fields come
with Mapache, as a pack (**iD's presets**, in Settings > Packs).

## Presets

**Change type…** in the properties lists your starred presets and the ones
used lately; typing searches them, favorites first. The star next to a preset
adds or removes it. Presets that fit only another geometry show greyed, so you
see why one is missing (Building for a point: an area only).

On a node of a line or area, it also offers what is usual there, as iD's
presets list it: towers and poles on a power line, an entrance on a house's
wall. These come first when you type too, so `t` on a power line finds the
tower first. Where the node joins several ways, what more of them list comes
first.

Some presets and fields are made for some countries only, as iD has them: a
Blue Plaque in Britain and Ireland, the CAI hiking scale in Italy, the way
Germany tags crossing markings. Mapache offers them where the object is, from
the country borders it comes with. On a map of another world (OpenGeofiction)
there are no countries, so all of them may show, and where a key has a field
for everywhere and one for some countries, the one for everywhere. Fields
also follow the object's geometry: Elevation on a peak, not on a hiking
route.

![Searching with Ctrl+K / ⌘K: the bakery preset among the results, the selected shop's fields on the right](images/presets-search.jpg)

The fields help with common cases: yes/no lists (payment types, fuels…) as
chips with "+ Add"; names in each language with "+ Language"; Wikidata fields
that search Wikidata and show the item by its label; "Today" on date fields.
Fields for an id in another service (a Panoramax picture, an Instagram
account) link to it with **Open**, or say when a value doesn't look like
one. A key that holds several values gets a link for each (`panoramax=a;b`:
**Open 1**, **Open 2**), and `panoramax:1`, `panoramax:2`… show under the
field with theirs. A key no field shows gets its line under its row in the
Tags table.

A website, an email or a phone has its **Open** too: the website in your
browser (`example.com` opens as `https://example.com`), the email in your
mail program, the phone in the program your system uses for calls. Two in one
tag (`phone=+34 600 000 000;+34 911 000 000`) get one link each. Many other
keys link under their row in the Tags table to where their value is seen
(`wikipedia` to its article, `mapillary` to its picture), as osm.org and JOSM
link them: those links come from tag2link, a default pack in Settings >
Packs, which you can turn off. Only web addresses, emails and phones open.

The panel's sections (Fields, Tags, Member of, Members and the modules'
panels) fold with a click on their title. To change their order, drag
one by the grip at the right of its title; the order is kept.

**JOSM presets:** presets come from the packs turned on in Settings >
Packs (iD's by default), and Settings > Tagging > Presets lists them. To
add a JOSM tagging presets file (`.xml`, like those on the JOSM wiki),
use **Add a file…** or the address field in Settings > Packs, under
Other packs: it becomes a pack, turned on, with its texts in each
language the file has. Turn it off or remove it there, like any pack.

## Tags and the tag wiki

![The wiki card of highway=residential: its status, where it goes, how much it is used and what goes with it](images/tag-wiki.jpg)

- Keys and values are suggested as you type, from the open data, taginfo
  (with counts) and the presets. Ctrl+C / ⌘C and Ctrl+V / ⌘V copy and paste tags
  as `key=value` lines.
- In the table, tags you added in this session are green and values you
  changed are orange; point at one to see what it was.
- Outdated tags are flagged above the table, with **Upgrade tags**.
- The book icon on a tag row (or a field's label) shows the OSM wiki's card
  for it: description, status, usage, what it goes on, what it implies and
  is often used with, and **Open in the wiki**. Ctrl+K / ⌘K → `highway=residential`
  does the same.
- Settings > Tagging > Tagging help turns the online lookups off (free text
  such as names is never sent), and has **Download the wiki for offline
  use**. With it the table also notes implied tags and lists **Often with**
  tags to add in a click.
