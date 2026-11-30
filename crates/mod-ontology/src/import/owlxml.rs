//! OWL 2 in its XML syntax (OWL/XML), as editors such as Onto4ALL write
//! it, read into the same graph Turtle gives: declarations, subclasses,
//! disjoint classes, annotations, property domains and ranges. Axioms of
//! other kinds are counted for the conversion report.

use quick_xml::events::Event;
use quick_xml::Reader;
use rustc_hash::FxHashMap;

use super::graph::{Graph, N, OWL, RDF, RDFS};

/// An element: its local name, attributes and children (and text).
#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<El>,
    text: String,
}

impl El {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
}

fn parse(text: &str) -> Result<El, String> {
    let mut r = Reader::from_str(text);
    let mut stack: Vec<El> = vec![El::default()];
    loop {
        let ev = r.read_event().map_err(|e| format!("not OWL/XML: {e}"))?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let mut el = El { name: e.local_name().as_ref().to_string(), ..Default::default() };
                for a in e.attributes().flatten() {
                    let key = a.key.as_ref().to_string();
                    let key = if key == "xml:base" || key == "xml:lang" { key } else { a.key.local_name().as_ref().to_string() };
                    el.attrs.push((key, unescape(&a.value)));
                }
                if matches!(ev, Event::Empty(_)) {
                    stack.last_mut().expect("root").children.push(el);
                } else {
                    stack.push(el);
                }
            }
            Event::Text(t) => stack.last_mut().expect("root").text.push_str(&unescape(&t)),
            Event::CData(t) => stack.last_mut().expect("root").text.push_str(&t),
            Event::GeneralRef(e) => stack.last_mut().expect("root").text.push_str(&mapache_io::osm_xml::general_ref(&e)),
            Event::End(_) => {
                let el = stack.pop().ok_or("not OWL/XML: unbalanced")?;
                stack.last_mut().ok_or("not OWL/XML: unbalanced")?.children.push(el);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut root = stack.pop().ok_or("not OWL/XML: empty")?;
    root.children.pop().filter(|o| o.name == "Ontology").ok_or_else(|| "not OWL/XML: no <Ontology>".to_string())
}

/// The DTD entities OWL files use (`&rdf;`), then XML's own (named and
/// numeric: `&#233;`).
fn unescape(s: &str) -> String {
    let s = s.replace("&rdf;", RDF).replace("&rdfs;", RDFS).replace("&owl;", OWL).replace("&xsd;", super::graph::XSD);
    mapache_io::osm_xml::unescape(&s)
}

struct Ctx {
    base: String,
    prefixes: FxHashMap<String, String>,
}

impl Ctx {
    fn resolve(&self, iri: &str) -> String {
        if iri.contains("://") || iri.starts_with("urn:") {
            iri.to_string()
        } else if let Some(frag) = iri.strip_prefix('#') {
            format!("{}#{frag}", self.base.trim_end_matches('#'))
        } else if self.base.ends_with(['/', '#']) {
            format!("{}{iri}", self.base)
        } else {
            format!("{}#{iri}", self.base)
        }
    }

    fn abbreviated(&self, a: &str) -> String {
        match a.split_once(':') {
            Some((p, local)) => match self.prefixes.get(p) {
                Some(ns) => format!("{ns}{local}"),
                None => a.to_string(),
            },
            None => self.resolve(a),
        }
    }

    /// The IRI of an entity element (`<Class IRI="…"/>`) or of an
    /// `<IRI>`/`<AbbreviatedIRI>` element.
    fn iri_of(&self, e: &El) -> Option<String> {
        match e.name.as_str() {
            "IRI" => Some(self.resolve(e.text.trim())),
            "AbbreviatedIRI" => Some(self.abbreviated(e.text.trim())),
            _ => e.attr("IRI").map(|i| self.resolve(i)).or_else(|| e.attr("abbreviatedIRI").map(|a| self.abbreviated(a))),
        }
    }

    fn node(&self, e: &El) -> Option<N> {
        match e.name.as_str() {
            "Literal" => Some(N::Lit {
                value: e.text.clone(),
                lang: e.attr("xml:lang").or_else(|| e.attr("lang")).map(str::to_string),
                datatype: e.attr("datatypeIRI").map(|d| self.resolve(d)).unwrap_or_else(|| format!("{}string", super::graph::XSD)),
            }),
            "AnonymousIndividual" => e.attr("nodeID").map(|n| N::Blank(n.to_string())),
            _ => self.iri_of(e).map(N::Iri),
        }
    }
}

/// An OWL/XML file as a graph, and the axioms of kinds it doesn't take
/// (counted, for the report).
pub fn read(text: &str) -> Result<(Graph, Vec<(String, usize)>), String> {
    let root = parse(text)?;
    let ontology = root.attr("ontologyIRI").unwrap_or("urn:mapache:ontology").to_string();
    let base = root.attr("xml:base").map(str::to_string).unwrap_or_else(|| ontology.clone());
    let mut cx = Ctx { base, prefixes: FxHashMap::default() };
    for p in root.children.iter().filter(|c| c.name == "Prefix") {
        if let (Some(n), Some(i)) = (p.attr("name"), p.attr("IRI")) {
            cx.prefixes.insert(n.to_string(), i.to_string());
        }
    }
    let mut g = Graph::default();
    let mut skipped: std::collections::BTreeMap<String, usize> = Default::default();
    let onto = N::Iri(ontology);
    g.add(onto.clone(), format!("{RDF}type"), N::Iri(format!("{OWL}Ontology")));
    let typ = format!("{RDF}type");
    for ax in &root.children {
        let kids = &ax.children;
        match ax.name.as_str() {
            "Prefix" | "Import" => {}
            "Annotation" => {
                if let (Some(p), Some(v)) = (kids.first().and_then(|p| cx.iri_of(p)), kids.get(1).and_then(|v| cx.node(v))) {
                    g.add(onto.clone(), p, v);
                }
            }
            "Declaration" => {
                for e in kids {
                    let kind = match e.name.as_str() {
                        "Class" => "Class",
                        "ObjectProperty" => "ObjectProperty",
                        "DataProperty" => "DatatypeProperty",
                        "AnnotationProperty" => "AnnotationProperty",
                        "NamedIndividual" => "NamedIndividual",
                        _ => continue,
                    };
                    if let Some(i) = cx.iri_of(e) {
                        g.add(N::Iri(i), typ.clone(), N::Iri(format!("{OWL}{kind}")));
                    }
                }
            }
            "SubClassOf" if kids.len() == 2 && kids.iter().all(|k| k.name == "Class") => {
                if let (Some(a), Some(b)) = (cx.iri_of(&kids[0]), cx.iri_of(&kids[1])) {
                    g.add(N::Iri(a), format!("{RDFS}subClassOf"), N::Iri(b));
                }
            }
            "DisjointClasses" if kids.iter().all(|k| k.name == "Class") => {
                let cs: Vec<String> = kids.iter().filter_map(|k| cx.iri_of(k)).collect();
                for (i, a) in cs.iter().enumerate() {
                    for b in &cs[i + 1..] {
                        g.add(N::Iri(a.clone()), format!("{OWL}disjointWith"), N::Iri(b.clone()));
                    }
                }
            }
            "AnnotationAssertion" if kids.len() >= 3 => {
                let (Some(p), Some(s), Some(v)) = (cx.iri_of(&kids[0]), cx.node(&kids[1]), cx.node(&kids[2])) else { continue };
                // Onto4ALL writes subclasses as an annotation too, the
                // parent's name as a literal.
                if super::graph::local_name(&p) == "SubClass_Of"
                    && let Some(parent) = v.literal()
                {
                    g.add(s, format!("{RDFS}subClassOf"), N::Iri(cx.resolve(parent.trim())));
                } else {
                    g.add(s, p, v);
                }
            }
            "ObjectPropertyDomain" | "DataPropertyDomain" | "ObjectPropertyRange" | "DataPropertyRange" if kids.len() == 2 => {
                if let (Some(p), Some(c)) = (cx.iri_of(&kids[0]), cx.node(&kids[1])) {
                    let rel = if ax.name.ends_with("Domain") { "domain" } else { "range" };
                    g.add(N::Iri(p), format!("{RDFS}{rel}"), c);
                }
            }
            other => *skipped.entry(other.to_string()).or_default() += 1,
        }
    }
    Ok((g, skipped.into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written for the test in Onto4ALL's way (not a copy of an ontology).
    const OWL_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Ontology xmlns="http://www.w3.org/2002/07/owl#" xml:base="http://example.com/" ontologyIRI="http://example.com/paths">
  <Prefix name="rdfs" IRI="http://www.w3.org/2000/01/rdf-schema#"/>
  <Declaration><Class IRI="Path"/></Declaration>
  <Declaration><Class IRI="Walkway"/></Declaration>
  <Declaration><Class IRI="Ramp"/></Declaration>
  <AnnotationAssertion>
    <AnnotationProperty IRI="SubClass_Of"/>
    <IRI>Walkway</IRI>
    <Literal datatypeIRI="&amp;rdf;PlainLiteral">Path</Literal>
  </AnnotationAssertion>
  <SubClassOf><Class IRI="Ramp"/><Class IRI="Path"/></SubClassOf>
  <DisjointClasses><Class IRI="Walkway"/><Class IRI="Ramp"/></DisjointClasses>
  <AnnotationAssertion>
    <AnnotationProperty abbreviatedIRI="rdfs:label"/>
    <IRI>Walkway</IRI>
    <Literal xml:lang="es">Acera &amp; paseo</Literal>
  </AnnotationAssertion>
  <AnnotationAssertion>
    <AnnotationProperty abbreviatedIRI="rdfs:label"/>
    <IRI>Path</IRI>
    <Literal>Caf&#233; &#xE9;</Literal>
  </AnnotationAssertion>
  <ObjectPropertyDomain><ObjectProperty IRI="connects&lt;br&gt;"/><Class IRI="Ramp"/></ObjectPropertyDomain>
  <EquivalentClasses><Class IRI="Path"/><Class IRI="Way"/></EquivalentClasses>
</Ontology>"#;

    #[test]
    fn reads_axioms() {
        let (g, skipped) = read(OWL_XML).unwrap();
        let walk = N::Iri("http://example.com/Walkway".into());
        assert_eq!(g.object(&walk, &format!("{RDFS}subClassOf")), Some(&N::Iri("http://example.com/Path".into())));
        assert_eq!(g.object(&walk, &format!("{RDFS}label")).and_then(N::literal), Some("Acera & paseo"));
        let path = N::Iri("http://example.com/Path".into());
        assert_eq!(g.object(&path, &format!("{RDFS}label")).and_then(N::literal), Some("Café é"), "numeric entities");
        assert_eq!(g.object(&walk, &format!("{OWL}disjointWith")), Some(&N::Iri("http://example.com/Ramp".into())));
        assert!(g.object(&N::Iri("http://example.com/connects<br>".into()), &format!("{RDFS}domain")).is_some());
        assert_eq!(skipped, vec![("EquivalentClasses".to_string(), 1)]);
    }
}
