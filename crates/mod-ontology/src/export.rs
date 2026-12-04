//! A pack written as OWL + SHACL in Turtle, with `mapache:` terms for
//! what neither says, so other tools can use packs made or tuned in
//! Mapache. What it writes reads back into the same pack (`import`): the
//! two are tested together. Packs whose licence forbids derivatives
//! aren't exported. A pack that extends another is written as its author
//! wrote it: the base imported, its classes named in the base's namespace.

use std::fmt::Write as _;

use crate::import::graph::MAPACHE;
use crate::pack::{At, Constraint, Need, Pack, PropertyRef, Text, ValueType};

/// Where exported classes live: the pack's own namespace.
fn base(pack: &Pack) -> String {
    format!("https://w3id.org/mapache/ontologies/{}#", pack.id)
}

/// The pack's ontology IRI: its own, else one in Mapache's namespace.
fn ontology_iri(pack: &Pack) -> String {
    if pack.iri.is_empty() { base(pack).trim_end_matches('#').to_string() } else { pack.iri.clone() }
}

// Percent-encoded so any id or key is one IRI (`amenity/restaurant`,
// `sidewalk:left`).
use mapache_io::url::encode as pct;

fn lit(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn texts(t: &Text) -> String {
    t.0.iter().map(|(lang, v)| format!("{}@{lang}", lit(v))).collect::<Vec<_>>().join(", ")
}

fn number(n: f64) -> String {
    // A decimal literal: always with a point.
    if n.fract() == 0.0 { format!("{n:.1}") } else { format!("{n}") }
}

fn name<T: serde::Serialize>(v: T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// A licence that forbids derivatives.
pub fn no_derivatives(licence: &str) -> bool {
    licence.to_ascii_uppercase().contains("-ND")
}

/// The pack as Turtle; `of`: the pack it extends, if any (its classes
/// are named in its namespace).
pub fn to_turtle(pack: &Pack, of: Option<&Pack>) -> Result<String, String> {
    if no_derivatives(&pack.licence) {
        return Err(format!("{} is under {}, which forbids derivatives: it can't be exported", pack.id, pack.licence));
    }
    let class = |id: &str| match of.filter(|b| b.classes.iter().any(|c| c.id == id)) {
        Some(b) => format!("<{}{}>", base(b), pct(id)),
        None => format!("<{}{}>", base(pack), pct(id)),
    };
    let mut o = String::new();
    let _ = writeln!(o, "# {} — exported by Mapache (OWL + SHACL, mapache: terms in ontologies/README.md)", pack.name.get("en").unwrap_or(&pack.id));
    for (p, ns) in [
        ("owl", "http://www.w3.org/2002/07/owl#"),
        ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
        ("sh", "http://www.w3.org/ns/shacl#"),
        ("xsd", "http://www.w3.org/2001/XMLSchema#"),
        ("dcterms", "http://purl.org/dc/terms/"),
        ("foaf", "http://xmlns.com/foaf/0.1/"),
        ("mapache", MAPACHE),
    ] {
        let _ = writeln!(o, "@prefix {p}: <{ns}> .");
    }
    let _ = writeln!(o, "\n<{}> a owl:Ontology", ontology_iri(pack));
    let _ = write!(o, "    ; mapache:id {}", lit(&pack.id));
    // Its base: by IRI for other tools, by id for Mapache.
    let mut imports = pack.imports.clone();
    if let Some(b) = of
        && !imports.iter().any(|i| i.trim_end_matches(['#', '/']) == ontology_iri(b).trim_end_matches(['#', '/']))
    {
        imports.push(ontology_iri(b));
    }
    for i in &imports {
        let _ = write!(o, "\n    ; owl:imports <{i}>");
    }
    if let Some(e) = &pack.extends {
        let _ = write!(o, "\n    ; mapache:extends {}", lit(e));
    }
    for id in pack.rules.iter().filter(|r| r.off).filter_map(|r| r.id.as_ref()) {
        let _ = write!(o, "\n    ; mapache:dropRule {}", lit(id));
    }
    if !pack.name.is_empty() {
        let _ = write!(o, "\n    ; dcterms:title {}", texts(&pack.name));
    }
    if !pack.description.is_empty() {
        let _ = write!(o, "\n    ; dcterms:description {}", texts(&pack.description));
    }
    for (pred, v) in [("owl:versionInfo", &pack.version), ("dcterms:license", &pack.licence), ("dcterms:creator", &pack.attribution)] {
        if !v.is_empty() {
            let _ = write!(o, "\n    ; {pred} {}", lit(v));
        }
    }
    for (pred, v) in [("dcterms:source", &pack.source), ("foaf:homepage", &pack.homepage)] {
        if !v.is_empty() {
            let _ = write!(o, "\n    ; {pred} <{v}>");
        }
    }
    // Assessments have no RDF vocabulary (yet): the pack format's JSON.
    if let Some(a) = &pack.assessments {
        let _ = write!(o, "\n    ; mapache:assessments {}", lit(&serde_json::to_string(a).map_err(|e| e.to_string())?));
    }
    o.push_str(" .\n");

    let extras = |r: &crate::pack::Rule| -> String {
        let mut s = String::new();
        if let Some(id) = &r.id {
            let _ = write!(s, " ; mapache:id {}", lit(id));
        }
        if let Some(t) = &r.reason {
            let _ = write!(s, " ; mapache:reason {}", texts(t));
        }
        if let Some(v) = r.severity {
            let _ = write!(s, " ; mapache:severity {}", lit(&name(v)));
        }
        if let Some(v) = r.element {
            let _ = write!(s, " ; mapache:element {}", lit(&name(v)));
        }
        if let Some(v) = &r.same_as {
            let _ = write!(s, " ; mapache:sameAs {}", lit(v));
        }
        s
    };

    for c in &pack.classes {
        let _ = write!(o, "\n{} a owl:Class", class(&c.id));
        if !c.label.is_empty() {
            let _ = write!(o, "\n    ; rdfs:label {}", texts(&c.label));
        }
        if !c.description.is_empty() {
            let _ = write!(o, "\n    ; rdfs:comment {}", texts(&c.description));
        }
        if let Some(p) = &c.parent {
            let _ = write!(o, "\n    ; rdfs:subClassOf {}", class(p));
        }
        if !c.conditions.is_empty() {
            let _ = write!(o, "\n    ; mapache:osmTag {}", c.conditions.iter().map(|x| lit(x)).collect::<Vec<_>>().join(", "));
        }
        if !c.geometry.is_empty() {
            let _ = write!(o, "\n    ; mapache:geometry {}", c.geometry.iter().map(|g| lit(g.label())).collect::<Vec<_>>().join(", "));
        }
        if c.is_abstract {
            o.push_str("\n    ; mapache:abstract true");
        }
        if c.closed {
            o.push_str("\n    ; mapache:closed true");
        }
        if let Some(x) = &c.same_as {
            let _ = write!(o, "\n    ; mapache:sameAs {}", lit(x));
        }
        for r in &pack.rules {
            if let Some([a, b]) = &r.disjoint
                && a == &c.id
            {
                let _ = write!(o, "\n    ; owl:disjointWith {}", class(b));
            }
            if let Some(i) = r.implies.as_ref().filter(|i| i.class == c.id) {
                let _ = write!(o, "\n    ; mapache:implies {}", i.tags.iter().map(|t| lit(t)).collect::<Vec<_>>().join(", "));
            }
            if let Some(y) = r.older_than.as_ref().filter(|y| y.class == c.id) {
                let _ = write!(o, "\n    ; mapache:olderThan {}", number(y.years));
            }
            if let Some(n) = r.nodes_of.as_ref().filter(|n| n.class == c.id) {
                let at = if n.at == At::Ends { "ends" } else { "any" };
                let _ = write!(o, "\n    ; mapache:nodesOf [ mapache:nodeClass {} ; mapache:min {} ; mapache:at {}{} ]", class(&n.node_class), n.min, lit(at), extras(r));
            }
            if let Some(w) = r.on.as_ref().filter(|w| w.class == c.id) {
                let _ = write!(o, "\n    ; mapache:onWay [ mapache:class {}{} ]", class(&w.way_class), extras(r));
            }
            if let Some(k) = r.connected.as_ref().filter(|k| k.class == c.id) {
                let to = k.to.iter().map(|t| class(t)).collect::<Vec<_>>().join(", ");
                let _ = write!(o, "\n    ; mapache:connectedTo [ mapache:class {to}{} ]", extras(r));
            }
            if let Some(i) = r.inside.as_ref().filter(|i| i.class == c.id) {
                let _ = write!(o, "\n    ; mapache:inside [ mapache:class {}{} ]", class(&i.area_class), extras(r));
            }
            if let Some(n) = r.near.as_ref().filter(|n| n.class == c.id) {
                let _ = write!(o, "\n    ; mapache:near [ mapache:class {} ; mapache:within {}{} ]", class(&n.of), number(n.within), extras(r));
            }
        }
        o.push_str(" .\n");
        if !c.properties.is_empty() {
            let _ = write!(o, "\n<{}{}Shape> a sh:NodeShape ; sh:targetClass {}", base(pack), pct(&c.id), class(&c.id));
            for (key, p) in &c.properties {
                let con = match p {
                    PropertyRef::Own(x) => x.clone(),
                    PropertyRef::Shared(id) => pack.properties.get(id).cloned().unwrap_or_default(),
                };
                let _ = write!(o, "\n    ; sh:property [ sh:path <https://wiki.openstreetmap.org/wiki/Key:{}>{} ]", pct(key), constraint(&con));
            }
            o.push_str(" .\n");
        }
    }
    Ok(o)
}

fn constraint(c: &Constraint) -> String {
    let mut s = String::new();
    match c.need {
        Some(Need::Required) => s.push_str(" ; sh:minCount 1"),
        Some(Need::Forbidden) => s.push_str(" ; sh:maxCount 0"),
        Some(n) => {
            let _ = write!(s, " ; mapache:need {}", lit(&name(n)));
        }
        None => {}
    }
    if let Some(vs) = &c.values {
        let _ = write!(s, " ; sh:in ( {} )", vs.iter().map(|v| lit(v)).collect::<Vec<_>>().join(" "));
    }
    match c.kind {
        Some(ValueType::Integer) => s.push_str(" ; sh:datatype xsd:integer"),
        Some(ValueType::Number) => s.push_str(" ; sh:datatype xsd:decimal"),
        Some(ValueType::Boolean) => s.push_str(" ; sh:datatype xsd:boolean"),
        Some(ValueType::Date) => s.push_str(" ; sh:datatype xsd:date"),
        Some(ValueType::Url) => s.push_str(" ; sh:datatype xsd:anyURI"),
        Some(k @ (ValueType::List | ValueType::Wikidata | ValueType::Text)) => {
            let _ = write!(s, " ; mapache:type {}", lit(&name(k)));
        }
        None => {}
    }
    if let Some(p) = &c.pattern {
        let _ = write!(s, " ; sh:pattern {}", lit(p));
    }
    if let Some(n) = c.min {
        let _ = write!(s, " ; sh:minInclusive {}", number(n));
    }
    if let Some(n) = c.max {
        let _ = write!(s, " ; sh:maxInclusive {}", number(n));
    }
    if let Some(u) = &c.unit {
        let _ = write!(s, " ; mapache:unit {}", lit(u));
    }
    if let Some(open) = c.open {
        let _ = write!(s, " ; mapache:open {open}");
    }
    if let Some(r) = &c.reason {
        let _ = write!(s, " ; mapache:reason {}", texts(r));
    }
    for (value, r) in &c.replace {
        let reason = if r.reason.is_empty() { String::new() } else { format!(" ; mapache:reason {}", texts(&r.reason)) };
        let same = r.same_as.as_ref().map_or_else(String::new, |x| format!(" ; mapache:sameAs {}", lit(x)));
        let _ = write!(s, " ; mapache:replace [ mapache:value {} ; mapache:tags {}{reason}{same} ]", lit(value), r.tags.iter().map(|t| lit(t)).collect::<Vec<_>>().join(", "));
    }
    if let Some(k) = &c.replaced_by {
        let _ = write!(s, " ; mapache:replacedBy {}", lit(k));
    }
    if let Some(v) = c.severity {
        // sh:severity can't say "error": a mapache: term keeps every level.
        let _ = write!(s, " ; mapache:severity {}", lit(&name(v)));
    }
    if let Some(e) = c.element {
        let _ = write!(s, " ; mapache:element {}", lit(&name(e)));
    }
    if let Some(x) = &c.same_as {
        let _ = write!(s, " ; mapache:sameAs {}", lit(x));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{import, Format};
    use crate::pack::tests::EXAMPLE;

    /// What exporting and importing again must keep: everything but the
    /// fields of later versions (`other`) and shared properties, which are
    /// written inline.
    fn normalized(mut p: Pack) -> Pack {
        p.other.clear();
        for c in &mut p.classes {
            for v in c.properties.values_mut() {
                if let PropertyRef::Shared(id) = v {
                    *v = PropertyRef::Own(p.properties.get(id).cloned().unwrap_or_default());
                }
            }
        }
        p.properties.clear();
        p.classes.sort_by(|a, b| a.id.cmp(&b.id));
        let mut rules: Vec<String> = p.rules.iter().map(|r| serde_json::to_string(r).unwrap()).collect();
        rules.sort();
        p.rules = rules.iter().map(|r| serde_json::from_str(r).unwrap()).collect();
        p
    }

    #[test]
    fn round_trip() {
        let mut pack = Pack::parse(EXAMPLE).unwrap();
        // Everything the format has, once.
        pack.attribution = "Someone \"quoted\"".into();
        pack.homepage = "https://example.org/walks".into();
        pack.properties.insert("common_width".into(), serde_json::from_str(r#"{"type":"number","unit":"m","min":0.5,"severity":"error","element":"domain_consistency","same_as":"x_width"}"#).unwrap());
        pack.classes[1].properties.insert("est_width".into(), PropertyRef::Shared("common_width".into()));
        pack.classes[1].properties.insert("payment".into(), PropertyRef::Own(serde_json::from_str(r#"{"type":"list","values":["cash","cards"],"replaced_by":"payment:x","pattern":"[a-z;]+","replace":{"coins":{"tags":["payment:coins=yes"],"same_as":"x_coins"}}}"#).unwrap()));
        pack.classes[1].closed = true;
        pack.classes[1].same_as = Some("mismatched_geometry".into());
        pack.classes.push(serde_json::from_str(r#"{"id":"amenity/bench","match":["amenity=bench","-backrest"],"label":{"en":"Bench"}}"#).unwrap());
        pack.rules.push(serde_json::from_str(r#"{"implies":{"class":"sidewalk","tags":["foot=yes"]}}"#).unwrap());
        pack.rules.push(serde_json::from_str(r#"{"on":{"class":"curb_ramp","way_class":"crossing"},"reason":{"en":"at a crossing"},"severity":"info"}"#).unwrap());
        pack.rules.push(serde_json::from_str(r#"{"connected":{"class":"sidewalk","to":["crossing","edge"]},"same_as":"sw_x"}"#).unwrap());
        pack.rules.push(serde_json::from_str(r#"{"inside":{"class":"amenity/bench","area_class":"edge"},"element":"conceptual_consistency"}"#).unwrap());
        pack.rules.push(serde_json::from_str(r#"{"near":{"class":"curb_ramp","of":"crossing","within":2.5}}"#).unwrap());
        pack.assessments = Some(serde_json::from_str(r#"{"profiles":[{"id":"wheelchair","label":"Wheelchair user"}],
          "rules":[{"id":"steep","when":["|incline|>8%"],"effects":{"wheelchair":{"level":3,"impact":{"en":"Steep \"climb\""}}}}]}"#).unwrap());
        pack.iri = "https://example.org/walks/ontology".into();
        pack.rules.push(serde_json::from_str(r#"{"id":"bench-near","near":{"class":"amenity/bench","of":"crossing","within":30}}"#).unwrap());
        pack.validate().unwrap();
        let ttl = to_turtle(&pack, None).unwrap();
        let (back, report) = import(&ttl, Format::Turtle, "ignored", None).unwrap();
        assert!(report.is_empty(), "{report:?}\n{ttl}");
        assert_eq!(normalized(back), normalized(pack), "\n{ttl}");
    }

    #[test]
    fn an_extension_round_trips_naming_its_base() {
        let base = Pack::parse(EXAMPLE).unwrap();
        let ext = Pack::parse(r#"{"format":"mapache-ontology/1","id":"mine","name":"Mine","version":"1","licence":"CC0-1.0","extends":"example-pedestrian",
          "classes":[{"id":"sidewalk","properties":{"width":{"need":"required"}}},
                     {"id":"raised","parent":"curb_ramp","match":["kerb:height>0.03 m"]}],
          "rules":[{"id":"bench","near":{"class":"raised","of":"crossing","within":5}},{"id":"old","off":true}]}"#).unwrap();
        let ttl = to_turtle(&ext, Some(&base)).unwrap();
        assert!(ttl.contains("owl:imports <https://w3id.org/mapache/ontologies/example-pedestrian>"), "{ttl}");
        assert!(ttl.contains("<https://w3id.org/mapache/ontologies/example-pedestrian#curb_ramp>"), "the base's class in its namespace\n{ttl}");
        let (back, report) = import(&ttl, Format::Turtle, "ignored", None).unwrap();
        assert!(report.is_empty(), "{report:?}\n{ttl}");
        let mut want = ext.clone();
        want.iri = ontology_iri(&ext);
        want.imports = vec![ontology_iri(&base)];
        assert_eq!(normalized(back), normalized(want), "\n{ttl}");
    }

    #[test]
    fn refuses_no_derivatives() {
        let mut pack = Pack::parse(EXAMPLE).unwrap();
        pack.licence = "CC-BY-ND-4.0".into();
        assert!(to_turtle(&pack, None).is_err());
    }
}
