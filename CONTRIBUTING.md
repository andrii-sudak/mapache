# Contributing to Mapache

## Use it

The best way to support Mapache is to use it:
[download it](https://github.com/oxcar/mapache/releases), map with it, and
open an issue when something goes wrong or could be better.

- **A bug**: what you did, what you expected and what happened; the
  version (About Mapache), your system, and the data if you can share it
  (a small `.osm` file, or the place and the objects' ids).
- **An idea**: what you want to map or do, and what gets in the way today.

## Translations

The interface's texts are in [`crates/app/locales/`](crates/app/locales/),
one file per language: `de.po` (German), `es.po` (Spanish), `fr.po`
(French), `it.po` (Italian), `pt-BR.po` (Brazilian Portuguese), and
`mapache.pot`, the template with every text in English.

- Translate with [Poedit](https://poedit.net) or any text editor: each
  `msgid` is the English text, its `msgstr` the translation.
- Keep what is in braces as it is (`{name}`, `{n}`): Mapache fills it in.
- A text you aren't sure about can stay empty: the English one shows.
- For a language that isn't there yet, open an issue and it will be added.

A pull request with the translated file is welcome.

## Pull requests

For anything other than translations, I can't promise to review the pull
requests that come in. If you'd like to change something, open an issue
first and say what you'd like to do: we can see whether it fits the
project before you put work into it.

## Building from source

See [docs/building.md](docs/building.md).
