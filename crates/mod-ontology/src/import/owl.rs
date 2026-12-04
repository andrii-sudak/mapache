//! An ontology graph (OWL + SHACL, from Turtle or OWL/XML) translated into
//! a pack. OWL gives the classes: hierarchy, labels, disjoint classes
//! (its cardinalities aren't read as required keys: OWL is open-world).
//! SHACL gives the constraints on keys. `mapache:` terms say what neither
//! can: which OSM tags a class is, `need` levels, reasons, replacements,
//! units (the vocabulary is in `ontologies/README.md`).
//!
//! Every statement the translation reads is marked; the rest go to the
//! conversion report, so an author sees what doesn't validate.

use std::collections::BTreeMap;

use super::graph::{local_name, short, Graph, N, DC, DCT, FOAF, MAPACHE, OWL, P1282, RDF, RDFS, SH, SKOS, XSD};
use crate::pack::{At, Class, Connected, Constraint, Element, Geometry, Implies, Inside, Near, Need, NodesOf, OlderThan, On, Pack, PropertyRef, Replacement, Rule, Severity, Text, ValueType, FORMAT};

/// OSM keys as IRIs: the wiki's key pages.
const KEY_PAGES: [&str; 2] = ["https://wiki.openstreetmap.org/wiki/Key:", "http://wiki.openstreetmap.org/wiki/Key:"];

fn iri(ns: &str, local: &str) -> String {
    format!("{ns}{local}")
}

fn m(local: &str) -> String {
    iri(MAPACHE, local)
}

/// Literals in languages as a text (no language: English).
fn text(nodes: &[&N]) -> Text {
    let mut t = Text::default();
    for n in nodes {
        if let Some(v) = n.literal() {
            t.0.entry(n.lang().unwrap_or("en").to_string()).or_insert_with(|| v.trim().to_string());
        }
    }
    t
}

/// A licence as an SPDX id when its IRI says one.
fn licence(n: &N) -> String {
    match n {
        N::Iri(i) => {
            if let Some(id) = i.strip_prefix("https://spdx.org/licenses/").or_else(|| i.strip_prefix("http://spdx.org/licenses/")) {
                return id.trim_end_matches(".html").to_string();
            }
            let cc = [("publicdomain/zero/1.0", "CC0-1.0"), ("licenses/by/4.0", "CC-BY-4.0"), ("licenses/by-sa/4.0", "CC-BY-SA-4.0"), ("licenses/by-nd/4.0", "CC-BY-ND-4.0"), ("licenses/by-sa/2.0", "CC-BY-SA-2.0")];
            cc.iter().find(|(p, _)| i.contains(p)).map(|(_, id)| id.to_string()).unwrap_or_else(|| i.clone())
        }
        _ => n.text().unwrap_or_default().to_string(),
    }
}

/// The ontology graph as a pack, and what wasn't understood.
pub fn translate(g: &Graph, id: &str) -> (Pack, Vec<String>) {
    let typ = iri(RDF, "type");
    let is_a = |t: &str| N::Iri(t.to_string());
    let mut report: Vec<String> = Vec::new();

    // The ontology itself.
    let mut pack = Pack { format: FORMAT.into(), id: id.to_string(), ..Default::default() };
    // A base's rules this one drops (it extends another).
    let mut dropped: Vec<Rule> = Vec::new();
    if let Some(o) = g.subjects(&typ, &is_a(&iri(OWL, "Ontology"))).first().map(|n| (*n).clone()) {
        let get = |ps: &[String]| -> Vec<&N> { ps.iter().flat_map(|p| g.objects(&o, p)).collect() };
        pack.iri = o.iri().unwrap_or_default().to_string();
        pack.extends = get(&[m("extends")]).first().and_then(|n| n.literal()).map(str::to_string);
        pack.imports = get(&[iri(OWL, "imports")]).iter().filter_map(|n| n.iri()).map(str::to_string).collect();
        dropped = get(&[m("dropRule")]).iter().filter_map(|n| n.literal()).map(|id| Rule { id: Some(id.to_string()), off: true, ..Default::default() }).collect();
        pack.name = text(&get(&[iri(DCT, "title"), iri(RDFS, "label"), iri(DC, "title")]));
        pack.description = text(&get(&[iri(DCT, "description"), iri(RDFS, "comment"), iri(DC, "description")]));
        pack.version = get(&[iri(OWL, "versionInfo")]).first().and_then(|n| n.text()).unwrap_or_default().to_string();
        pack.licence = get(&[iri(DCT, "license"), iri(DCT, "rights")]).first().map(|n| licence(n)).unwrap_or_default();
        pack.attribution = get(&[iri(DCT, "creator"), iri(DC, "creator"), iri(DCT, "rightsHolder")]).iter().filter_map(|n| n.text()).collect::<Vec<_>>().join(", ");
        pack.source = get(&[iri(DCT, "source")]).first().and_then(|n| n.iri().or(n.literal())).unwrap_or_default().to_string();
        pack.homepage = get(&[iri(FOAF, "homepage"), iri(RDFS, "seeAlso")]).first().and_then(|n| n.iri().or(n.literal())).unwrap_or_default().to_string();
        if let Some(own) = get(&[m("id")]).first().and_then(|n| n.literal()) {
            pack.id = own.to_string();
        }
        if let Some(a) = get(&[m("assessments")]).first().and_then(|n| n.literal()) {
            match serde_json::from_str(a) {
                Ok(a) => pack.assessments = Some(a),
                Err(e) => report.push(format!("mapache:assessments isn't the pack format's: {e}")),
            }
        }
    }
    if pack.name.is_empty() {
        pack.name = Text(BTreeMap::from([("en".to_string(), pack.id.clone())]));
    }

    // Classes: declared, targeted by shapes, or in a subclass statement.
    let mut iris: Vec<String> = Vec::new();
    let mut push = |i: &str| {
        if !iris.iter().any(|x| x == i) {
            iris.push(i.to_string());
        }
    };
    for t in [iri(OWL, "Class"), iri(RDFS, "Class")] {
        for s in g.subjects(&typ, &is_a(&t)) {
            if let Some(i) = s.iri() {
                push(i);
            }
        }
    }
    for (s, o) in g.triples.iter().filter(|t| t.1 == iri(RDFS, "subClassOf")).map(|t| (&t.0, &t.2)) {
        if let (Some(a), Some(b)) = (s.iri(), o.iri()) {
            push(a);
            if !is_thing(b) {
                push(b);
            }
        }
    }
    for (_, c) in g.triples.iter().filter(|t| t.1 == iri(SH, "targetClass")).map(|t| (&t.0, &t.2)) {
        if let Some(c) = c.iri() {
            push(c);
        }
    }
    // Ids: local names (the whole IRI where two share one).
    let ids: BTreeMap<String, String> = iris
        .iter()
        .map(|i| {
            let l = local_name(i);
            let clash = iris.iter().filter(|j| local_name(j) == l).count() > 1;
            (i.clone(), if clash { i.clone() } else { percent_decode(l) })
        })
        .collect();
    // In a pack that extends another, a class it doesn't declare is the
    // base's, by its local name.
    let open = pack.extends.is_some() || !pack.imports.is_empty();
    let id_of = |i: &str| ids.get(i).cloned().or_else(|| open.then(|| percent_decode(local_name(i))));

    let mut classes: Vec<Class> = Vec::new();
    let mut rules: Vec<Rule> = Vec::new();
    iris.retain(|i| !is_thing(i));
    for i in &iris {
        let n = N::Iri(i.clone());
        let mut c = Class { id: ids[i].clone(), ..Default::default() };
        c.label = text(&[g.objects(&n, &iri(RDFS, "label")), g.objects(&n, &iri(SKOS, "prefLabel"))].concat());
        c.description = text(&[g.objects(&n, &iri(RDFS, "comment")), g.objects(&n, &iri(SKOS, "definition"))].concat());
        let mut parents: Vec<&str> = g.objects(&n, &iri(RDFS, "subClassOf")).into_iter().filter_map(N::iri).filter(|p| !is_thing(p)).collect();
        // Said twice (an axiom and an editor's annotation): once.
        parents.sort_unstable();
        parents.dedup();
        if parents.len() > 1 {
            report.push(format!("{}: several parents, kept {}", c.id, ids.get(parents[0]).map_or(parents[0], String::as_str)));
        }
        c.parent = parents.first().and_then(|p| ids.get(*p)).cloned();
        for t in g.objects(&n, &m("osmTag")) {
            if let Some(v) = t.literal() {
                c.conditions.extend(v.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string));
            }
        }
        for t in g.objects(&n, P1282) {
            if let Some(v) = t.literal() {
                match (v.strip_prefix("Tag:"), v.strip_prefix("Key:")) {
                    (Some(tag), _) => c.conditions.push(tag.to_string()),
                    (_, Some(key)) => c.conditions.push(key.to_string()),
                    _ => report.push(format!("{}: P1282 {v:?} isn't Tag:k=v or Key:k", c.id)),
                }
            }
        }
        for t in g.objects(&n, &m("geometry")) {
            match t.text().and_then(|s| serde_json::from_value::<Geometry>(serde_json::json!(s.trim())).ok()) {
                Some(geom) if !c.geometry.contains(&geom) => c.geometry.push(geom),
                Some(_) => {}
                None => report.push(format!("{}: unknown geometry {:?}", c.id, t.text().unwrap_or_default())),
            }
        }
        c.is_abstract = g.object(&n, &m("abstract")).is_some_and(N::is_true);
        c.same_as = g.object(&n, &m("sameAs")).and_then(N::literal).map(str::to_string);
        c.closed = g.object(&n, &m("closed")).is_some_and(N::is_true);
        let implied: Vec<String> = g.objects(&n, &m("implies")).into_iter().filter_map(N::literal).map(str::to_string).collect();
        if !implied.is_empty() {
            rules.push(Rule { implies: Some(Implies { class: c.id.clone(), tags: implied }), ..Default::default() });
        }
        if let Some(y) = g.object(&n, &m("olderThan")).and_then(N::number) {
            rules.push(Rule { older_than: Some(OlderThan { class: c.id.clone(), years: y }), ..Default::default() });
        }
        for d in g.objects(&n, &iri(OWL, "disjointWith")).into_iter().filter_map(N::iri) {
            if let Some(other) = id_of(d) {
                rules.push(Rule { disjoint: Some([c.id.clone(), other]), ..Default::default() });
            }
        }
        // Graph rules: each a blank node with its other class(es), or the
        // other class's IRI.
        let class_of = |x: &N| x.iri().and_then(id_of);
        for nb in g.objects(&n, &m("nodesOf")) {
            let node_class = g.object(nb, &m("nodeClass")).and_then(class_of);
            let min = g.object(nb, &m("min")).and_then(N::number).unwrap_or(1.0).max(0.0) as u32;
            let at = if g.object(nb, &m("at")).and_then(N::text) == Some("ends") { At::Ends } else { At::Any };
            match node_class {
                Some(node_class) => rules.push(Rule { nodes_of: Some(NodesOf { class: c.id.clone(), node_class, min, at }), ..extras(g, nb) }),
                None => report.push(format!("{}: mapache:nodesOf without a known mapache:nodeClass", c.id)),
            }
        }
        for o in g.objects(&n, &m("onWay")) {
            let way_class = if matches!(o, N::Blank(_)) { g.object(o, &m("class")).and_then(class_of) } else { class_of(o) };
            match way_class {
                Some(way_class) => rules.push(Rule { on: Some(On { class: c.id.clone(), way_class }), ..extras(g, o) }),
                None => report.push(format!("{}: mapache:onWay names no known class", c.id)),
            }
        }
        let mut plain: Vec<String> = Vec::new();
        for o in g.objects(&n, &m("connectedTo")) {
            if matches!(o, N::Blank(_)) {
                let to: Vec<String> = g.objects(o, &m("class")).into_iter().filter_map(class_of).collect();
                if to.is_empty() {
                    report.push(format!("{}: mapache:connectedTo names no known class", c.id));
                } else {
                    rules.push(Rule { connected: Some(Connected { class: c.id.clone(), to }), ..extras(g, o) });
                }
            } else if let Some(t) = class_of(o) {
                plain.push(t);
            }
        }
        if !plain.is_empty() {
            rules.push(Rule { connected: Some(Connected { class: c.id.clone(), to: plain }), ..Default::default() });
        }
        for o in g.objects(&n, &m("inside")) {
            let area = if matches!(o, N::Blank(_)) { g.object(o, &m("class")).and_then(class_of) } else { class_of(o) };
            match area {
                Some(area_class) => rules.push(Rule { inside: Some(Inside { class: c.id.clone(), area_class }), ..extras(g, o) }),
                None => report.push(format!("{}: mapache:inside names no known class", c.id)),
            }
        }
        for o in g.objects(&n, &m("near")) {
            let of = g.object(o, &m("class")).and_then(class_of);
            let within = g.object(o, &m("within")).and_then(N::number);
            match (of, within) {
                (Some(of), Some(within)) => rules.push(Rule { near: Some(Near { class: c.id.clone(), of, within }), ..extras(g, o) }),
                _ => report.push(format!("{}: mapache:near needs a known mapache:class and mapache:within (metres)", c.id)),
            }
        }
        classes.push(c);
    }
    for (_, members) in g.with_predicate(&iri(OWL, "members")) {
        let ms: Vec<String> = g.list(members).into_iter().filter_map(N::iri).filter_map(id_of).collect();
        for (k, a) in ms.iter().enumerate() {
            for b in &ms[k + 1..] {
                rules.push(Rule { disjoint: Some([a.clone(), b.clone()]), ..Default::default() });
            }
        }
    }
    let _ = g.subjects(&typ, &is_a(&iri(OWL, "AllDisjointClasses")));

    // SHACL shapes: a shape targeting a class, or a class that is a shape.
    let mut shapes: Vec<(N, String)> = Vec::new();
    for (s, c) in g.with_predicate(&iri(SH, "targetClass")) {
        if let Some(id) = c.iri().and_then(|c| ids.get(c)) {
            shapes.push((s.clone(), id.clone()));
        }
    }
    for s in g.subjects(&typ, &is_a(&iri(SH, "NodeShape"))) {
        if let Some(id) = s.iri().and_then(|i| ids.get(i))
            && !shapes.iter().any(|(x, _)| x == s)
        {
            shapes.push((s.clone(), id.clone()));
        }
    }
    for (shape, class_id) in &shapes {
        let Some(c) = classes.iter_mut().find(|c| &c.id == class_id) else { continue };
        if g.object(shape, &iri(SH, "closed")).is_some_and(N::is_true) {
            c.closed = true;
        }
        let _ = g.objects(shape, &iri(SH, "ignoredProperties"));
        for ps in g.objects(shape, &iri(SH, "property")) {
            match property(g, ps, &mut report) {
                Some((key, con)) => {
                    let merged = match c.properties.remove(&key) {
                        Some(PropertyRef::Own(old)) => old.merged(&con),
                        _ => con,
                    };
                    c.properties.insert(key, PropertyRef::Own(merged));
                }
                None => report.push(format!("{class_id}: a property shape without an OSM key (sh:path in the wiki's Key: namespace, or mapache:osmKey)")),
            }
        }
    }

    // Declarations and annotation statements read as part of the above.
    let _ = g.subjects(&typ, &is_a(&iri(OWL, "Thing")));
    for t in ["Class", "DatatypeProperty", "AnnotationProperty", "NamedIndividual"].map(|t| iri(OWL, t)).into_iter().chain([iri(RDFS, "Class"), iri(SH, "NodeShape"), iri(SH, "PropertyShape"), iri(RDF, "Property")]) {
        let _ = g.subjects(&typ, &is_a(&t));
    }
    // OSM keys named by properties.
    let _ = g.with_predicate(&m("osmKey"));

    for (what, n) in g.unused() {
        let why = match what.as_str() {
            "rdfs:domain" | "rdfs:range" | "rdf:type owl:ObjectProperty" => " (documentation; graph rules go in a mapping file)",
            _ => "",
        };
        report.push(format!("{what} ×{n} not understood{why}"));
    }
    // In a pack that extends another, a base class named only as a parent
    // says nothing of its own: no refinement.
    if pack.extends.is_some() || !pack.imports.is_empty() {
        classes.retain(|c| *c != Class { id: c.id.clone(), ..Default::default() });
    }
    pack.classes = classes;
    pack.rules = rules;
    pack.rules.extend(dropped);
    (pack, report)
}

/// What a rule's blank node may add: its id, reason, severity, element,
/// the module check it duplicates.
fn extras(g: &Graph, n: &N) -> Rule {
    if !matches!(n, N::Blank(_)) {
        return Rule::default();
    }
    let reason = g.objects(n, &m("reason"));
    Rule {
        id: g.object(n, &m("id")).and_then(N::literal).map(str::to_string),
        reason: (!reason.is_empty()).then(|| text(&reason)),
        severity: g.object(n, &m("severity")).and_then(N::text).and_then(|s| serde_json::from_value(serde_json::json!(s)).ok()),
        element: g.object(n, &m("element")).and_then(N::text).and_then(|s| serde_json::from_value(serde_json::json!(s)).ok()),
        same_as: g.object(n, &m("sameAs")).and_then(N::literal).map(str::to_string),
        ..Default::default()
    }
}

/// The class of everything (`owl:Thing`, or an editor's `Thing`): no
/// parent at all.
fn is_thing(i: &str) -> bool {
    i == format!("{OWL}Thing") || local_name(i) == "Thing"
}

/// One SHACL property shape: its OSM key and constraint.
fn property(g: &Graph, ps: &N, report: &mut Vec<String>) -> Option<(String, Constraint)> {
    let path = g.object(ps, &iri(SH, "path"))?.iri()?.to_string();
    let key = KEY_PAGES
        .iter()
        .find_map(|p| path.strip_prefix(p))
        .map(percent_decode)
        .or_else(|| g.object(&N::Iri(path.clone()), &m("osmKey")).and_then(N::literal).map(str::to_string))?;
    let mut c = Constraint::default();
    if let Some(n) = g.object(ps, &iri(SH, "minCount")).and_then(N::number)
        && n >= 1.0
    {
        c.need = Some(Need::Required);
    }
    if g.object(ps, &iri(SH, "maxCount")).and_then(N::number) == Some(0.0) {
        c.need = Some(Need::Forbidden);
    }
    if let Some(list) = g.object(ps, &iri(SH, "in")) {
        c.values = Some(g.list(list).into_iter().filter_map(N::text).map(str::to_string).collect());
    }
    if let Some(v) = g.object(ps, &iri(SH, "hasValue")).and_then(N::text) {
        c.values = Some(vec![v.to_string()]);
    }
    if let Some(dt) = g.object(ps, &iri(SH, "datatype")).and_then(N::iri) {
        c.kind = match dt.strip_prefix(XSD) {
            Some("integer" | "int" | "long" | "short" | "nonNegativeInteger" | "positiveInteger") => Some(ValueType::Integer),
            Some("decimal" | "double" | "float") => Some(ValueType::Number),
            Some("boolean") => Some(ValueType::Boolean),
            Some("date" | "dateTime" | "gYear" | "gYearMonth") => Some(ValueType::Date),
            Some("anyURI") => Some(ValueType::Url),
            Some("string") => None,
            _ => {
                report.push(format!("{key}: datatype {} not understood", short(dt)));
                None
            }
        };
    }
    c.pattern = g.object(ps, &iri(SH, "pattern")).and_then(N::literal).map(str::to_string);
    c.min = g.object(ps, &iri(SH, "minInclusive")).and_then(N::number);
    c.max = g.object(ps, &iri(SH, "maxInclusive")).and_then(N::number);
    c.severity = g.object(ps, &iri(SH, "severity")).and_then(N::iri).map(|s| if s.ends_with("Info") { Severity::Info } else { Severity::Warning });
    if let Some(sv) = g.object(ps, &m("severity")).and_then(N::text) {
        match serde_json::from_value::<Severity>(serde_json::json!(sv)) {
            Ok(x) => c.severity = Some(x),
            Err(_) => report.push(format!("{key}: unknown severity {sv:?}")),
        }
    }
    let reasons: Vec<&N> = [g.objects(ps, &m("reason")), g.objects(ps, &iri(SH, "message")), g.objects(ps, &iri(SH, "description"))].concat();
    if !reasons.is_empty() {
        c.reason = Some(text(&reasons));
    }
    // What SHACL can't say.
    if let Some(n) = g.object(ps, &m("need")).and_then(N::text) {
        match serde_json::from_value::<Need>(serde_json::json!(n)) {
            Ok(need) => c.need = Some(need),
            Err(_) => report.push(format!("{key}: unknown need {n:?}")),
        }
    }
    if let Some(t) = g.object(ps, &m("type")).and_then(N::text) {
        match serde_json::from_value::<ValueType>(serde_json::json!(t)) {
            Ok(k) => c.kind = Some(k),
            Err(_) => report.push(format!("{key}: unknown type {t:?}")),
        }
    }
    if let Some(e) = g.object(ps, &m("element")).and_then(N::text) {
        match serde_json::from_value::<Element>(serde_json::json!(e)) {
            Ok(el) => c.element = Some(el),
            Err(_) => report.push(format!("{key}: unknown element {e:?}")),
        }
    }
    c.unit = g.object(ps, &m("unit")).and_then(N::text).map(str::to_string);
    if let Some(u) = &c.unit
        && crate::value::Unit::parse(u).is_none()
    {
        report.push(format!("{key}: unknown unit {u:?}"));
        c.unit = None;
    }
    if let Some(o) = g.object(ps, &m("open")) {
        c.open = Some(o.is_true());
    }
    c.replaced_by = g.object(ps, &m("replacedBy")).and_then(N::literal).map(str::to_string);
    c.same_as = g.object(ps, &m("sameAs")).and_then(N::literal).map(str::to_string);
    for r in g.objects(ps, &m("replace")) {
        let value = g.object(r, &m("value")).and_then(N::literal).map(str::to_string);
        let tags: Vec<String> = g.objects(r, &m("tags")).into_iter().filter_map(N::literal).map(str::to_string).collect();
        let reason = text(&g.objects(r, &m("reason")));
        let same_as = g.object(r, &m("sameAs")).and_then(N::literal).map(str::to_string);
        match value {
            Some(v) if !tags.is_empty() && tags.iter().all(|t| t.contains('=')) => {
                c.replace.insert(v, Replacement { tags, reason, same_as });
            }
            _ => report.push(format!("{key}: a replacement needs mapache:value and mapache:tags (k=v)")),
        }
    }
    let _ = g.objects(ps, &iri(SH, "maxCount"));
    let _ = g.objects(ps, &iri(SH, "name"));
    let _ = g.objects(ps, &iri(RDF, "type"));
    Some((key, c))
}

pub(crate) use mapache_io::url::decode as percent_decode;
