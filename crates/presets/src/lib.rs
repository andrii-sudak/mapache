//! Presets: typed descriptions of map features ("Building", "Bus
//! stop") that tell the UI how to show and edit a set of tags.
//!
//! Presets come in *packs* (modules) that can be enabled per user or
//! project. The JSON format is Mapache's own, close to iD's
//! `id-tagging-schema` so an importer is straightforward; JOSM's XML
//! presets are read too (`josm`). Whether a closed way is an area
//! (`geometry_of`) is decided as iD decides it, from the built-in iD
//! presets (`area`, ADR 0023).

use std::collections::BTreeMap;

use mapache_core::{DataSet, Prim};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Geometry {
    /// A node on its own.
    Point,
    /// A node that is part of a way.
    Vertex,
    Line,
    Area,
    Relation,
}

impl Geometry {
    pub fn label(self) -> &'static str {
        match self {
            Geometry::Point => "point",
            Geometry::Vertex => "vertex",
            Geometry::Line => "line",
            Geometry::Area => "area",
            Geometry::Relation => "relation",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Text,
    Number,
    /// One value from `options` (free text allowed).
    Combo,
    /// yes / no / unset.
    Check,
    /// Several values from `options`, stored `a;b;c`.
    #[serde(rename = "multicombo")]
    MultiCombo,
    /// Few options shown as buttons.
    Radio,
    Textarea,
    Url,
    Tel,
    Email,
    /// Several `addr:*` keys (see `Field::keys`).
    Address,
    /// One of a few yes/no keys at most (bridge, tunnel, embankment…: see
    /// `Field::keys`), as iD's structure field.
    Structure,
    /// Several yes/no keys, each on or off: `keys` (iD's manyCombo:
    /// `male`, `female`, `unisex`), or `key` as a prefix and `options` as
    /// what follows it (iD's multiCombo: `payment:` + `cash`, `cards`…).
    Checks,
    /// A name and the same name in other languages (`name`, `name:fr`…).
    Localized,
    /// A Wikidata item (`wikidata`, `brand:wikidata`…), with its
    /// Wikipedia key in `keys` (`[wikidata, wikipedia]`).
    Wikidata,
    /// A date (`check_date`, `start_date`…).
    Date,
    /// A colour name or `#rrggbb` (`colour`, `roof:colour`…).
    Colour,
    /// An id in an outside service (`contact:instagram`, `ref:vatin`…),
    /// with its `pattern` and `url_format`.
    Identifier,
    /// Who may go: `keys` are for everyone (`access`) and each mode
    /// (`foot`, `motor_vehicle`, `bicycle`, `horse`), each one value from
    /// `options`; their names in `key_labels` (iD's access field).
    Access,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    /// For fields that edit several keys (addresses).
    #[serde(default)]
    pub keys: Vec<String>,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: FieldKind,
    #[serde(default)]
    pub options: Vec<String>,
    /// Human labels for option values.
    #[serde(default)]
    pub option_labels: BTreeMap<String, String>,
    /// What an option value means, where the presets say (`dismount`:
    /// "Access allowed but rider must dismount").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub option_descriptions: BTreeMap<String, String>,
    /// Names of `keys` (an access field's modes: All, Foot, Bicycles…).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub key_labels: BTreeMap<String, String>,
    #[serde(default)]
    pub placeholder: String,
    /// Offered on every preset (address, phone, website, wheelchair…).
    #[serde(default)]
    pub universal: bool,
    /// Shown only with this tag (iD's prerequisiteTag): a tunnel's name
    /// only on a tunnel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<Requires>,
    /// Made for some countries only (iD's `locationSet` without the whole
    /// planet): a variant of a field for everywhere else, on the same key.
    /// Where a preset has both, the one for everywhere is shown (the
    /// object's country isn't known here), so the key appears once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub regional: bool,
    /// Where a value is seen (`https://instagram.com/{value}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_format: Option<String>,
    /// What a valid value looks like (a regular expression).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
}

/// The tag a field needs to make sense: `key` there (and not `no`), with
/// `value` or other than `value_not` when given; or `key_not` absent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Requires {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub value_not: Option<String>,
    #[serde(default)]
    pub key_not: Option<String>,
}

/// One field per key (and keys): a regional variant gives way to the one
/// for everywhere; otherwise the first stays.
fn once_per_key(fields: Vec<&Field>) -> Vec<&Field> {
    let same = |a: &Field, b: &Field| a.key == b.key && a.keys == b.keys;
    let mut out: Vec<&Field> = Vec::with_capacity(fields.len());
    for f in fields {
        match out.iter().position(|g| same(g, f)) {
            Some(i) if out[i].regional && !f.regional => out[i] = f,
            Some(_) => {}
            None => out.push(f),
        }
    }
    out
}

impl Field {
    /// The address where a value is seen (`url_format` with it).
    pub fn link(&self, value: &str) -> Option<String> {
        let v: String = value
            .trim()
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() || b"-_.~:@/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
        Some(self.url_format.as_ref()?.replace("{value}", &v))
    }

    /// Whether a value looks right (`pattern`); true when the field says
    /// nothing or its pattern can't be read.
    pub fn valid(&self, value: &str) -> bool {
        match self.pattern.as_deref().map(regex::Regex::new) {
            Some(Ok(r)) => r.is_match(value.trim()),
            _ => true,
        }
    }

    /// The id in an address of the field's service, when one was pasted
    /// (`https://www.instagram.com/foo/` → `foo`).
    pub fn id_in_url(&self, value: &str) -> Option<String> {
        let bare = |s: &str| {
            let s = s.trim();
            let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
            s.strip_prefix("www.").unwrap_or(s).to_string()
        };
        let prefix = bare(self.url_format.as_ref()?.strip_suffix("{value}")?);
        let v = bare(value);
        let id = v.strip_prefix(&prefix)?.trim_end_matches('/');
        (!id.is_empty() && !id.contains('/') && id != value.trim()).then(|| id.to_string())
    }

    /// A Checks field's keys: (key, option) for each of its options, and
    /// for each of `present` (the object's keys) under its prefix that no
    /// option names (`payment:bizum`).
    pub fn check_keys<'a>(&self, present: impl Iterator<Item = &'a str>) -> Vec<(String, String)> {
        if !self.keys.is_empty() {
            return self.keys.iter().map(|k| (k.clone(), k.clone())).collect();
        }
        let mut out: Vec<(String, String)> = self.options.iter().map(|o| (format!("{}{o}", self.key), o.clone())).collect();
        if !self.key.is_empty() {
            for k in present {
                if let Some(rest) = k.strip_prefix(self.key.as_str())
                    && !rest.is_empty()
                    && !out.iter().any(|(ok, _)| ok == k)
                {
                    out.push((k.to_string(), rest.to_string()));
                }
            }
        }
        out
    }

    /// Whether an object with these keys has a value for the field: one
    /// of its keys, or (a Checks field's prefix) any key under it.
    pub fn in_use<'a>(&self, mut present: impl Iterator<Item = &'a str>) -> bool {
        let prefix = self.kind == FieldKind::Checks && self.keys.is_empty() && !self.key.is_empty();
        let localized = self.kind == FieldKind::Localized && !self.key.is_empty();
        present.any(|k| {
            (!self.key.is_empty() && k == self.key)
                || self.keys.iter().any(|x| x == k)
                || (prefix && k.len() > self.key.len() && k.starts_with(self.key.as_str()))
                || (localized && k.strip_prefix(self.key.as_str()).and_then(|r| r.strip_prefix(':')).is_some_and(languages::is_language_code))
        })
    }

    /// Whether to show the field for an object with these tags (`tag`
    /// gives a key's value): always when one of its keys has a value,
    /// else when what it requires is there.
    pub fn applies<'a>(&self, tag: impl Fn(&str) -> Option<&'a str>) -> bool {
        if (!self.key.is_empty() && tag(&self.key).is_some()) || self.keys.iter().any(|k| tag(k).is_some()) {
            return true;
        }
        let Some(r) = &self.requires else { return true };
        if let Some(k) = &r.key_not {
            return tag(k).is_none();
        }
        match tag(&r.key) {
            None => false,
            Some(v) => match (&r.value, &r.value_not) {
                (Some(want), _) => v == want,
                (None, Some(not)) => v != not,
                (None, None) => v != "no",
            },
        }
    }

    pub fn option_label<'a>(&'a self, value: &'a str) -> &'a str {
        self.option_labels.get(value).map(String::as_str).unwrap_or(value)
    }
}

/// A valid role for relation members (e.g. `stop`, `platform`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Role {
    pub role: String,
    pub label: String,
    /// Allowed member types: "node", "way", "relation". Empty = any.
    #[serde(default)]
    pub types: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub terms: Vec<String>,
    pub geometry: Vec<Geometry>,
    /// Tags that identify the preset. Value `*` matches any value.
    pub tags: BTreeMap<String, String>,
    /// Tags written when applying; defaults to `tags` (with `*` → `yes`).
    #[serde(default)]
    pub add_tags: BTreeMap<String, String>,
    /// Field ids from the pack's `fields`.
    #[serde(default)]
    pub fields: Vec<String>,
    /// Less common fields, offered on demand.
    #[serde(default)]
    pub more_fields: Vec<String>,
    /// Tags removed when changing away from this preset (default: `tags`).
    #[serde(default)]
    pub remove_tags: BTreeMap<String, String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// False: used to recognise objects but not offered in search.
    #[serde(default = "yes")]
    pub searchable: bool,
    #[serde(default = "one")]
    pub match_score: f32,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(default)]
    pub icon: Option<String>,
    /// Presets usual on this one's vertices (a power line's towers, a
    /// house's entrance), by id in the same pack, most usual first: iD's
    /// `related.expectedVertices`. Suggestions, not rules.
    #[serde(default)]
    pub expected_vertices: Vec<String>,
}

fn yes() -> bool {
    true
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub fields: BTreeMap<String, Field>,
    pub presets: Vec<Preset>,
}

/// The id of the pack Mapache comes with (iD's tagging schema).
pub const BUILT_IN: &str = "id-tagging-schema";

impl Pack {
    /// The pack Mapache comes with (iD's tagging schema).
    pub fn is_built_in(&self) -> bool {
        self.id == BUILT_IN
    }

    /// Its name beside each of its presets: short for the built-in one
    /// ("iD"), else the pack's own.
    pub fn short_name(&self) -> &str {
        if self.is_built_in() { "iD" } else { &self.name }
    }

    pub fn from_json(s: &str) -> Result<Pack, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
}

/// Built-in packs shipped with Mapache: iD's community tagging schema.
/// (`packs/examples/` shows the native pack format for custom packs.)
pub fn builtin_packs() -> Vec<Pack> {
    builtin_packs_in("en")
}

/// Languages the built-in presets come in.
pub const LANGUAGES: &[&str] = &["en", "es"];

/// The built-in packs with names and labels in `lang` ("en", "es"; others
/// fall back to English).
pub fn builtin_packs_in(lang: &str) -> Vec<Pack> {
    let local = match lang {
        "es" => Some(include_str!("../data/id-tagging-schema/es.min.json")),
        _ => None,
    };
    vec![idschema::import_localized(
        include_str!("../data/id-tagging-schema/presets.min.json"),
        include_str!("../data/id-tagging-schema/fields.min.json"),
        include_str!("../data/id-tagging-schema/en.min.json"),
        local,
    )
    .expect("bundled iD tagging schema is valid")]
}

pub mod area;
pub mod idschema;
pub mod languages;
pub mod josm;

/// Reference to a preset inside an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PresetRef {
    pub pack: usize,
    pub preset: usize,
}

#[derive(Default)]
pub struct PresetIndex {
    packs: Vec<(Pack, bool)>,
    /// Tag key → presets that require it, for fast matching.
    by_key: std::collections::HashMap<String, Vec<PresetRef>>,
    /// Language of the names ("en", "es").
    pub lang: String,
}

pub fn geometry_of(ds: &DataSet, p: Prim) -> Geometry {
    match p {
        Prim::Node(n) => {
            if ds.is_standalone(n) {
                Geometry::Point
            } else {
                Geometry::Vertex
            }
        }
        // A closed way with a tag that makes it an area, as iD decides.
        Prim::Way(w) => {
            if ds.way(w).is_closed() && area::tag_suggesting_area(ds.tag_pairs(p)).is_some() {
                Geometry::Area
            } else {
                Geometry::Line
            }
        }
        // A multipolygon is an area (as in iD): `landuse=forest` on one is
        // a forest.
        Prim::Relation(_) if ds.tag(p, "type") == Some("multipolygon") => Geometry::Area,
        Prim::Relation(_) => Geometry::Relation,
    }
}

/// The geometries whose presets an object can take: its own, and for a
/// closed way that isn't an area yet (untagged, or a line feature drawn
/// round), areas too: a building is drawn as a closed way before it has
/// its tags.
pub fn geometries_for(ds: &DataSet, p: Prim) -> Vec<Geometry> {
    let g = geometry_of(ds, p);
    match p {
        Prim::Way(w) if g == Geometry::Line && ds.way(w).is_closed() && ds.tag(p, "area") != Some("no") => vec![Geometry::Line, Geometry::Area],
        _ => vec![g],
    }
}

/// Whether presets for `preset` geometries apply to an object of
/// geometry `geom`: a multipolygon (an area) takes relation presets too
/// (the generic Multipolygon one).
fn fits(preset: &[Geometry], geom: Geometry, p: Prim) -> bool {
    preset.contains(&geom) || (geom == Geometry::Area && matches!(p, Prim::Relation(_)) && preset.contains(&Geometry::Relation))
}

pub use mapache_core::text::fold;

impl PresetIndex {
    pub fn new(packs: Vec<Pack>) -> Self {
        let mut idx = PresetIndex { packs: packs.into_iter().map(|p| (p, true)).collect(), by_key: Default::default(), lang: "en".into() };
        idx.reindex();
        idx
    }

    fn reindex(&mut self) {
        let mut by_key: std::collections::HashMap<String, Vec<PresetRef>> = Default::default();
        for r in self.all() {
            // Index under the preset's first key: every candidate must
            // have all its keys, so one is enough to find it.
            if let Some(k) = self.get(r).tags.keys().next() {
                by_key.entry(k.clone()).or_default().push(r);
            }
        }
        self.by_key = by_key;
    }

    pub fn builtin() -> Self {
        Self::new(builtin_packs())
    }

    /// The built-in presets in a language (see `LANGUAGES`).
    pub fn builtin_in(lang: &str) -> Self {
        let mut idx = Self::new(builtin_packs_in(lang));
        idx.lang = lang.into();
        idx
    }

    pub fn packs(&self) -> impl Iterator<Item = (&Pack, bool)> {
        self.packs.iter().map(|(p, e)| (p, *e))
    }

    pub fn set_enabled(&mut self, pack_id: &str, enabled: bool) {
        for (p, e) in &mut self.packs {
            if p.id == pack_id {
                *e = enabled;
            }
        }
        self.reindex();
    }

    /// Take a pack out (false if there was none with that id).
    pub fn remove_pack(&mut self, pack_id: &str) -> bool {
        let before = self.packs.len();
        self.packs.retain(|(p, _)| p.id != pack_id);
        self.reindex();
        self.packs.len() != before
    }

    pub fn add_pack(&mut self, pack: Pack) {
        self.packs.retain(|(p, _)| p.id != pack.id);
        self.packs.push((pack, true));
        self.reindex();
    }

    pub fn get(&self, r: PresetRef) -> &Preset {
        &self.packs[r.pack].0.presets[r.preset]
    }

    pub fn pack_of(&self, r: PresetRef) -> &Pack {
        &self.packs[r.pack].0
    }

    pub fn find(&self, id: &str) -> Option<PresetRef> {
        self.all().find(|&r| self.get(r).id == id)
    }

    /// The presets usual on vertex `n`, from the presets of its ways (a
    /// way without tags in a multipolygon: the multipolygon's), as their
    /// `expected_vertices` list them: those more of them list first, then
    /// by their place in the lists (as iD's schema asks). Only searchable
    /// vertex presets. With the presets whose lists gave some.
    pub fn expected_vertices(&self, ds: &DataSet, n: mapache_core::NodeIdx) -> (Vec<PresetRef>, Vec<PresetRef>) {
        let mut parents: Vec<PresetRef> = Vec::new();
        for w in ds.parent_ways(n) {
            let way = Prim::Way(w);
            let owner = if ds.tags(way).is_empty() {
                ds.relations_of(way).iter().map(|&r| Prim::Relation(r)).find(|&r| ds.tag(r, "type") == Some("multipolygon"))
            } else {
                Some(way)
            };
            // The same preset twice (a line split there) counts once.
            if let Some(r) = owner.and_then(|o| self.match_prim(ds, o)).filter(|r| !parents.contains(r)) {
                parents.push(r);
            }
        }
        // (preset, how many parents list it, its best place in a list)
        let mut found: Vec<(PresetRef, usize, usize)> = Vec::new();
        let mut on = Vec::new();
        for &parent in &parents {
            let pack = &self.packs[parent.pack].0;
            for (place, id) in self.get(parent).expected_vertices.iter().enumerate() {
                let Some(i) = pack.presets.iter().position(|p| &p.id == id) else { continue };
                let (r, p) = (PresetRef { pack: parent.pack, preset: i }, &pack.presets[i]);
                if !p.searchable || !p.geometry.contains(&Geometry::Vertex) {
                    continue;
                }
                if !on.contains(&parent) {
                    on.push(parent);
                }
                match found.iter_mut().find(|e| e.0 == r) {
                    Some(e) => {
                        e.1 += 1;
                        e.2 = e.2.min(place);
                    }
                    None => found.push((r, 1, place)),
                }
            }
        }
        found.sort_by_key(|&(_, parents, place)| (std::cmp::Reverse(parents), place));
        (found.into_iter().map(|e| e.0).collect(), on)
    }

    /// Fields of a preset, resolved from its pack: each key once (see
    /// `Field::regional`).
    pub fn fields(&self, r: PresetRef) -> Vec<&Field> {
        let pack = self.pack_of(r);
        once_per_key(self.get(r).fields.iter().filter_map(|f| pack.fields.get(f)).collect())
    }

    /// The preset's extra fields plus the universal ones, excluding those
    /// already in `fields`.
    pub fn more_fields(&self, r: PresetRef) -> Vec<&Field> {
        let pack = self.pack_of(r);
        let p = self.get(r);
        let mut out: Vec<&Field> = p.more_fields.iter().filter_map(|f| pack.fields.get(f)).collect();
        for (id, f) in &pack.fields {
            if f.universal && !p.fields.contains(id) && !p.more_fields.contains(id) {
                out.push(f);
            }
        }
        out.retain(|f| !p.fields.iter().filter_map(|id| pack.fields.get(id)).any(|g| g.key == f.key && g.keys == f.keys));
        once_per_key(out)
    }

    /// Number of presets in enabled packs.
    pub fn len(&self) -> usize {
        self.all().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn all(&self) -> impl Iterator<Item = PresetRef> + '_ {
        self.packs
            .iter()
            .enumerate()
            .filter(|(_, (_, enabled))| *enabled)
            .flat_map(|(pi, (p, _))| (0..p.presets.len()).map(move |i| PresetRef { pack: pi, preset: i }))
    }

    /// Best preset for a primitive, like iD: every preset tag must match;
    /// exact values score 1, wildcards 0.5; times `match_score`.
    pub fn match_prim(&self, ds: &DataSet, p: Prim) -> Option<PresetRef> {
        self.best_match(ds, p, true).map(|(_, r)| r)
    }

    /// Best preset by tags; with `same_geometry`, only presets for the
    /// object's geometry.
    fn best_match(&self, ds: &DataSet, p: Prim, same_geometry: bool) -> Option<(f32, PresetRef)> {
        let geom = geometry_of(ds, p);
        let mut best: Option<(f32, PresetRef)> = None;
        let candidates = ds.tag_pairs(p).filter_map(|(k, _)| self.by_key.get(k)).flatten().copied();
        for r in candidates {
            let preset = self.get(r);
            if (same_geometry && !fits(&preset.geometry, geom, p)) || preset.tags.is_empty() {
                continue;
            }
            let mut score = 0.0;
            let mut ok = true;
            for (k, v) in &preset.tags {
                match ds.tag(p, k) {
                    Some(_) if v == "*" => score += 0.5,
                    Some(val) if val == v => score += 1.0,
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            score *= preset.match_score;
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, r));
            }
        }
        best
    }

    /// Known values for a key, from the fields of enabled packs.
    pub fn options_for_key(&self, key: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (pack, on) in &self.packs {
            if !on {
                continue;
            }
            for f in pack.fields.values() {
                if f.key == key {
                    out.extend(f.options.iter().cloned());
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// When the tags fit a preset for another geometry better than any for
    /// this one (a building drawn as a point): that preset.
    pub fn geometry_mismatch(&self, ds: &DataSet, p: Prim) -> Option<PresetRef> {
        let (any_score, any) = self.best_match(ds, p, false)?;
        let geom = geometry_of(ds, p);
        if fits(&self.get(any).geometry, geom, p) {
            return None;
        }
        match self.best_match(ds, p, true) {
            Some((s, _)) if s >= any_score => None,
            _ => Some(any),
        }
    }

    /// Search by name and terms, prefix matches first.
    pub fn search(&self, query: &str, geometry: Option<Geometry>) -> Vec<PresetRef> {
        let q = fold(query.trim());
        let mut hits: Vec<(u8, PresetRef)> = Vec::new();
        for r in self.all() {
            let p = self.get(r);
            if !p.searchable || geometry.is_some_and(|g| !p.geometry.contains(&g)) {
                continue;
            }
            let name = fold(&p.name);
            let rank = if q.is_empty() {
                Some(2)
            } else if name.starts_with(&q) {
                Some(0)
            } else if name.contains(&q) || p.terms.iter().chain(&p.aliases).any(|t| fold(t).contains(&q)) {
                Some(1)
            } else if p.tags.iter().any(|(k, v)| fold(&format!("{k}={v}")).contains(&q)) {
                Some(2)
            } else {
                None
            };
            if let Some(rank) = rank {
                hits.push((rank, r));
            }
        }
        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| self.get(a.1).name.cmp(&self.get(b.1).name)));
        hits.into_iter().map(|(_, r)| r).collect()
    }

    /// Tag changes to turn a primitive currently matching `old` into `new`:
    /// removes the old preset's identifying tags, adds the new ones.
    pub fn apply_changes(&self, old: Option<PresetRef>, new: PresetRef) -> Vec<(String, Option<String>)> {
        let mut changes: Vec<(String, Option<String>)> = Vec::new();
        if let Some(old) = old {
            let o = self.get(old);
            let remove = if o.remove_tags.is_empty() { &o.tags } else { &o.remove_tags };
            // A multipolygon stays one whatever area it becomes (iD's
            // Multipolygon preset removes nothing).
            for (k, _) in remove.iter().filter(|&(k, v)| !(k == "type" && v == "multipolygon")) {
                changes.push((k.clone(), None));
            }
        }
        let p = self.get(new);
        let add = if p.add_tags.is_empty() { &p.tags } else { &p.add_tags };
        for (k, v) in add {
            let v = if v == "*" { "yes".to_string() } else { v.clone() };
            changes.retain(|(kk, _)| kk != k);
            changes.push((k.clone(), Some(v)));
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::{LatLon, Meta, Tags};

    #[test]
    fn usual_presets_on_a_vertex() {
        use mapache_core::testkit::Builder;
        let idx = PresetIndex::builtin();
        let ids = |v: &[PresetRef]| v.iter().map(|&r| idx.get(r).id.clone()).collect::<Vec<_>>();
        // A power line split at node y (one preset, counted once), with a
        // minor line joining there or not; a house with a node on its
        // wall; a multipolygon house whose outer way has no tags; a road.
        let build = |minor_line: bool| {
            let mut b = Builder::new();
            let (x, y, z, m) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.0, 0.002), b.point(0.001, 0.001));
            b.way(&[x, y], &[("power", "line")]);
            b.way(&[y, z], &[("power", "line")]);
            if minor_line {
                b.way(&[y, m], &[("power", "minor_line")]);
            }
            let (h1, h2, h3, wall) = (b.point(0.01, 0.0), b.point(0.01, 0.001), b.point(0.011, 0.001), b.point(0.0105, 0.0));
            b.way(&[h1, wall, h2, h3, h1], &[("building", "house")]);
            let (o1, o2, o3, edge) = (b.point(0.02, 0.0), b.point(0.02, 0.001), b.point(0.021, 0.001), b.point(0.0205, 0.0));
            let outer = b.way(&[o1, edge, o2, o3, o1], &[]);
            b.rel(&[(Prim::Way(outer), "outer")], &[("type", "multipolygon"), ("building", "house")]);
            let (lone, end) = (b.point(0.03, 0.0), b.point(0.03, 0.001));
            b.way(&[lone, end], &[("highway", "residential")]);
            (b.done(), y, wall, edge, lone)
        };
        let (ds, y, wall, edge, lone) = build(false);
        // On the line: its list as it is, towers first.
        let (on_line, by) = idx.expected_vertices(&ds, y);
        assert_eq!(ids(&on_line)[..3], ["power/tower", "power/portal", "power/pole"]);
        assert_eq!(ids(&by), ["power/line"]);
        // A house's wall, and a multipolygon house's untagged outer way.
        assert_eq!(ids(&idx.expected_vertices(&ds, wall).0), ["entrance"]);
        assert_eq!(ids(&idx.expected_vertices(&ds, edge).0), ["entrance"]);
        // A road lists none (yet): nothing.
        let (none, by) = idx.expected_vertices(&ds, lone);
        assert!(none.is_empty() && by.is_empty());
        // A minor line joins: what both list comes before what one does
        // (the switch only on the line, the street lamp only on the
        // minor line), each once.
        let (ds, y, ..) = build(true);
        let (both, by) = idx.expected_vertices(&ds, y);
        let both = ids(&both);
        assert_eq!(by.len(), 2);
        let at = |id: &str| both.iter().position(|x| x == id).unwrap();
        for shared in ["power/tower", "power/pole", "power/transformer", "power/portal"] {
            assert!(at(shared) < at("power/switch") && at(shared) < at("highway/street_lamp"), "{both:?}");
        }
        // The pole, first on the minor line, ahead of the portal, second
        // on the line.
        assert!(at("power/pole") < at("power/portal"), "{both:?}");
        assert_eq!(both.iter().filter(|x| *x == "power/pole").count(), 1, "each once");
    }

    #[test]
    fn builtin_packs_parse_and_reference_valid_fields() {
        let idx = PresetIndex::builtin();
        for (pack, _) in idx.packs() {
            for p in &pack.presets {
                for f in &p.fields {
                    assert!(pack.fields.contains_key(f), "{}: unknown field {f}", p.id);
                }
            }
        }
    }

    #[test]
    fn fields_of_several_yes_no_keys() {
        let idx = PresetIndex::builtin();
        let field = |id: &str| idx.packs().find_map(|(p, _)| p.fields.get(id).cloned()).unwrap();
        // A prefix and its options (payment:cash=yes…), and the object's
        // own keys under it.
        let pay = field("payment_multi");
        assert_eq!((pay.kind, pay.key.as_str()), (FieldKind::Checks, "payment:"));
        let keys = pay.check_keys(["payment:cash", "payment:bizum", "name"].into_iter());
        assert!(keys.contains(&("payment:cash".into(), "cash".into())));
        assert!(keys.contains(&("payment:bizum".into(), "bizum".into())));
        assert!(!keys.iter().any(|(k, _)| k == "name"));
        // A list of keys (gender: male, female, unisex), no longer dropped.
        let gender = field("gender");
        assert_eq!(gender.kind, FieldKind::Checks);
        assert_eq!(gender.check_keys(std::iter::empty()).len(), 3);
        // In use (shown with the main fields) with any key under it.
        assert!(pay.in_use(["payment:bizum"].into_iter()) && !pay.in_use(["name"].into_iter()));
        assert!(gender.in_use(["unisex"].into_iter()));
        // A name and its languages.
        let name = field("name");
        assert_eq!(name.kind, FieldKind::Localized);
        let official = field("official_name");
        assert!(official.in_use(["official_name:eu"].into_iter()) && !official.in_use(["official_name:etymology"].into_iter()));
        // A Wikidata item, with its Wikipedia key.
        // Ids of outside services: their address, what they look like,
        // and the id of a pasted address.
        let insta = field("contact/instagram");
        assert_eq!(insta.kind, FieldKind::Identifier);
        assert_eq!(insta.link("museo guggen").as_deref(), Some("https://instagram.com/museo%20guggen"));
        assert_eq!(insta.id_in_url("https://www.instagram.com/guggenheimbilbao/").as_deref(), Some("guggenheimbilbao"));
        assert_eq!(insta.id_in_url("guggenheimbilbao"), None);
        let fhrs = field("fhrs/id-GB");
        assert!(fhrs.valid("12345") && !fhrs.valid("abc"));
        assert_eq!(field("check_date").kind, FieldKind::Date);
        assert_eq!(field("colour").kind, FieldKind::Colour);
        let wd = field("wikidata");
        assert_eq!((wd.kind, wd.key.as_str()), (FieldKind::Wikidata, "wikidata"));
        assert_eq!(wd.keys, ["wikidata", "wikipedia"]);
        // Shown on the presets that list them.
        let toilets = idx.find("amenity/toilets").unwrap();
        assert!(idx.fields(toilets).iter().chain(idx.more_fields(toilets).iter()).any(|f| f.keys.contains(&"unisex".to_string())));
    }

    #[test]
    fn spanish_presets_with_english_fallback_and_both_search_terms() {
        let idx = PresetIndex::builtin_in("es");
        let (ds, w) = ds_with(&[("building", "yes")], true);
        let r = idx.match_prim(&ds, w).unwrap();
        assert_eq!(idx.get(r).name, "Edificio");
        let name = &idx.pack_of(r).fields["name"];
        assert_eq!(name.label, "Nombre");
        // Either language finds it.
        for q in ["edificio", "building"] {
            assert!(idx.search(q, None).iter().any(|&h| idx.get(h).id == "building"), "{q}");
        }
    }

    #[test]
    fn a_closed_way_not_yet_an_area_takes_area_presets_too() {
        let geoms = |tags: &[(&str, &str)], closed: bool| {
            let (ds, p) = ds_with(tags, closed);
            geometries_for(&ds, p)
        };
        // Just drawn round: a building (an area preset) is offered too.
        assert_eq!(geoms(&[], true), [Geometry::Line, Geometry::Area]);
        assert_eq!(geoms(&[("highway", "pedestrian")], true), [Geometry::Line, Geometry::Area]);
        // Open, an area already, or said not to be one: its own only.
        assert_eq!(geoms(&[], false), [Geometry::Line]);
        assert_eq!(geoms(&[("building", "yes")], true), [Geometry::Area]);
        assert_eq!(geoms(&[("area", "no")], true), [Geometry::Line]);
    }

    fn ds_with(tags: &[(&str, &str)], closed: bool) -> (DataSet, Prim) {
        let mut ds = DataSet::new();
        let m = |id| Meta { id, ..Default::default() };
        let a = ds.load_node(m(1), Tags::default(), LatLon::from_degrees(0.0, 0.0));
        let b = ds.load_node(m(2), Tags::default(), LatLon::from_degrees(0.0, 0.001));
        let c = ds.load_node(m(3), Tags::default(), LatLon::from_degrees(0.001, 0.0));
        let t = ds.make_tags(tags.iter().copied());
        let nodes = if closed { vec![a, b, c, a] } else { vec![a, b] };
        let w = ds.load_way(m(10), t, nodes);
        ds.finish_load();
        (ds, Prim::Way(w))
    }

    #[test]
    fn matches_most_specific() {
        let idx = PresetIndex::builtin();
        let (ds, w) = ds_with(&[("building", "house")], true);
        assert_eq!(idx.get(idx.match_prim(&ds, w).unwrap()).id, "building/house");
        let (ds, w) = ds_with(&[("building", "yes")], true);
        assert_eq!(idx.get(idx.match_prim(&ds, w).unwrap()).id, "building");
        let (ds, w) = ds_with(&[("highway", "residential")], false);
        assert_eq!(idx.get(idx.match_prim(&ds, w).unwrap()).id, "highway/residential");
    }

    #[test]
    fn building_parts_are_areas() {
        let idx = PresetIndex::builtin();
        let (ds, w) = ds_with(&[("building:part", "yes")], true);
        assert_eq!(geometry_of(&ds, w), Geometry::Area);
        assert_eq!(idx.get(idx.match_prim(&ds, w).unwrap()).id, "building_part");
    }

    #[test]
    fn search_folds_accents() {
        let idx = PresetIndex::builtin();
        let r = idx.search("building", Some(Geometry::Area));
        assert!(!r.is_empty());
        let r2 = idx.search("bus stop", None);
        assert!(r2.iter().any(|&x| idx.get(x).id == "public_transport/platform/bus_point"));
        assert_eq!(fold("Vía Pública"), "via publica");
        assert_eq!(fold("São Paulo, Łódź, Straße, Œuvre"), "sao paulo, lodz, strasse, oeuvre");
    }

    #[test]
    fn fields_that_need_a_tag_and_structure() {
        let idx = PresetIndex::builtin();
        let fields = idx.fields(idx.find("highway/residential").unwrap());
        let tunnel_name = fields.iter().find(|f| f.key == "tunnel:name").unwrap();
        let tags = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(pk, _)| *pk == k).map(|(_, v)| *v);
        assert!(!tunnel_name.applies(tags(&[("highway", "residential")])), "no tunnel, no tunnel name");
        assert!(tunnel_name.applies(tags(&[("tunnel", "yes")])));
        assert!(!tunnel_name.applies(tags(&[("tunnel", "no")])));
        assert!(tunnel_name.applies(tags(&[("tunnel:name", "Túnel")])), "a value shows it anyway");
        let structure = fields.iter().find(|f| f.kind == FieldKind::Structure).unwrap();
        assert!(structure.keys.contains(&"bridge".to_string()) && structure.keys.contains(&"tunnel".to_string()));
        assert_eq!(structure.option_label("bridge"), "Bridge");
        // Access: everyone and each mode, each its own value (iD's).
        let access = fields.iter().find(|f| f.kind == FieldKind::Access).expect("an access field");
        assert_eq!(access.keys, ["access", "foot", "motor_vehicle", "bicycle", "horse"]);
        assert_eq!(access.key_labels.get("bicycle").map(String::as_str), Some("Bicycles"));
        assert!(access.options.contains(&"dismount".to_string()));
        assert_eq!(access.option_label("dismount"), "Dismount");
        assert!(access.option_descriptions.get("dismount").is_some_and(|d| d.contains("dismount")));
        // In use with a mode's value alone (bicycle=dismount).
        assert!(access.in_use(["highway", "bicycle"].into_iter()));
    }

    #[test]
    fn id_schema_is_complete() {
        let idx = PresetIndex::builtin();
        assert!(idx.len() > 1500, "{} presets", idx.len());
        // Fields come with labels, options and option labels.
        let bench = idx.find("amenity/bench").unwrap();
        let labels: Vec<&str> = idx.fields(bench).iter().map(|f| f.label.as_str()).collect();
        assert!(labels.contains(&"Backrest"), "{labels:?}");
        let surface = idx.fields(idx.find("highway/residential").unwrap()).into_iter().find(|f| f.key == "surface").unwrap();
        assert!(surface.options.contains(&"asphalt".to_string()));
        assert_eq!(surface.option_label("paving_stones"), "Paving Stones");
        // Universal fields are offered everywhere.
        let more = idx.more_fields(bench);
        assert!(more.iter().any(|f| f.key == "website" || f.key == "wheelchair"));
        // Address is one field editing several keys.
        let house = idx.find("building/house").unwrap();
        let addr = idx.fields(house).into_iter().find(|f| f.kind == FieldKind::Address).unwrap();
        assert!(addr.keys.contains(&"addr:street".to_string()) && addr.keys.contains(&"addr:housenumber".to_string()));
    }

    #[test]
    fn a_key_is_one_field() {
        // iD has crossing:markings for everywhere and for BG, DE-AT-CH, PL:
        // shown once, the one for everywhere.
        let idx = PresetIndex::builtin();
        for id in ["highway/crossing/marked", "highway/crossing/zebra"] {
            let r = idx.find(id).unwrap();
            let fields = idx.fields(r);
            let markings: Vec<_> = fields.iter().filter(|f| f.key == "crossing:markings").collect();
            assert_eq!(markings.len(), 1, "{id}");
            assert!(!markings[0].regional);
            assert!(markings[0].options.iter().any(|o| o == "ladder"));
            let more = idx.more_fields(r);
            let mut keys: Vec<&str> = fields.iter().chain(&more).map(|f| f.key.as_str()).filter(|k| !k.is_empty()).collect();
            let n = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), n, "{id}: a key shown twice");
        }
    }

    #[test]
    fn matches_a_bus_stop_node() {
        let idx = PresetIndex::builtin();
        let mut ds = DataSet::new();
        let t = ds.make_tags([("highway", "bus_stop"), ("public_transport", "platform"), ("bus", "yes")]);
        let n = ds.load_node(Meta { id: 1, ..Default::default() }, t, LatLon::from_degrees(0.0, 0.0));
        ds.finish_load();
        let r = idx.match_prim(&ds, Prim::Node(n)).unwrap();
        assert_eq!(idx.get(r).id, "public_transport/platform/bus_point");
    }

    #[test]
    fn multipolygons_are_areas() {
        let idx = PresetIndex::builtin();
        let rel = |tags: &[(&str, &str)]| {
            let (mut ds, w) = ds_with(&[], true);
            let t = ds.make_tags(tags.iter().copied());
            let role = ds.intern("outer");
            let r = ds.load_relation(Meta { id: 20, ..Default::default() }, t, vec![mapache_core::Member { prim: w, role }]);
            ds.finish_load();
            (ds, Prim::Relation(r))
        };
        let (ds, forest) = rel(&[("type", "multipolygon"), ("landuse", "forest")]);
        assert_eq!(geometry_of(&ds, forest), Geometry::Area);
        let m = idx.match_prim(&ds, forest).unwrap();
        assert_eq!(idx.get(m).id, "landuse/forest");
        assert!(idx.geometry_mismatch(&ds, forest).is_none());
        // One without area tags is still a Multipolygon, and giving it a
        // type of area keeps it one.
        let (ds, bare) = rel(&[("type", "multipolygon")]);
        let m = idx.match_prim(&ds, bare).unwrap();
        assert_eq!(idx.get(m).id, "type/multipolygon");
        let ch = idx.apply_changes(Some(m), idx.find("landuse/forest").unwrap());
        assert_eq!(ch, vec![("landuse".to_string(), Some("forest".to_string()))]);
        // Other relations stay relations.
        let (ds, route) = rel(&[("type", "route"), ("route", "bus")]);
        assert_eq!(geometry_of(&ds, route), Geometry::Relation);
    }

    #[test]
    fn apply_changes_replaces_identifying_tags() {
        let idx = PresetIndex::builtin();
        let old = idx.find("building").unwrap();
        let new = idx.find("building/house").unwrap();
        let ch = idx.apply_changes(Some(old), new);
        assert_eq!(ch, vec![("building".to_string(), Some("house".to_string()))]);
    }
}
