use std::cell::Cell;

use rustc_hash::FxHashMap;

pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
pub const OWL: &str = "http://www.w3.org/2002/07/owl#";
pub const SH: &str = "http://www.w3.org/ns/shacl#";
pub const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
pub const DCT: &str = "http://purl.org/dc/terms/";
pub const DC: &str = "http://purl.org/dc/elements/1.1/";
pub const SKOS: &str = "http://www.w3.org/2004/02/skos/core#";
pub const FOAF: &str = "http://xmlns.com/foaf/0.1/";
pub const MAPACHE: &str = "https://w3id.org/mapache/ontology#";
pub const P1282: &str = "http://www.wikidata.org/prop/direct/P1282";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum N {
    Iri(String),
    Blank(String),
    Lit { value: String, lang: Option<String>, datatype: String },
}

impl N {
    pub fn iri(&self) -> Option<&str> {
        if let N::Iri(s) = self { Some(s) } else { None }
    }

    pub fn literal(&self) -> Option<&str> {
        if let N::Lit { value, .. } = self { Some(value) } else { None }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            N::Lit { value, .. } => Some(value),
            N::Iri(i) => Some(local_name(i)),
            N::Blank(_) => None,
        }
    }

    pub fn lang(&self) -> Option<&str> {
        if let N::Lit { lang, .. } = self { lang.as_deref() } else { None }
    }

    pub fn is_true(&self) -> bool {
        self.literal().is_some_and(|v| v == "true" || v == "1")
    }

    pub fn number(&self) -> Option<f64> {
        self.literal().and_then(|v| v.trim().parse().ok())
    }
}

pub fn local_name(iri: &str) -> &str {
    iri.rsplit(['#', '/', ':']).next().filter(|s| !s.is_empty()).unwrap_or(iri)
}

pub fn short(iri: &str) -> String {
    for (p, ns) in [("rdf", RDF), ("rdfs", RDFS), ("owl", OWL), ("sh", SH), ("xsd", XSD), ("dcterms", DCT), ("dc", DC), ("skos", SKOS), ("foaf", FOAF), ("mapache", MAPACHE)] {
        if let Some(rest) = iri.strip_prefix(ns) {
            return format!("{p}:{rest}");
        }
    }
    iri.to_string()
}

#[derive(Default)]
pub struct Graph {
    pub triples: Vec<(N, String, N)>,
    by_subject: FxHashMap<N, Vec<usize>>,
    used: Vec<Cell<bool>>,
}

impl Graph {
    pub fn add(&mut self, s: N, p: impl Into<String>, o: N) {
        self.by_subject.entry(s.clone()).or_default().push(self.triples.len());
        self.triples.push((s, p.into(), o));
        self.used.push(Cell::new(false));
    }

    pub fn objects(&self, s: &N, p: &str) -> Vec<&N> {
        let Some(ix) = self.by_subject.get(s) else { return Vec::new() };
        ix.iter()
            .filter(|&&i| self.triples[i].1 == p)
            .map(|&i| {
                self.used[i].set(true);
                &self.triples[i].2
            })
            .collect()
    }

    pub fn object(&self, s: &N, p: &str) -> Option<&N> {
        self.objects(s, p).into_iter().next()
    }

    pub fn subjects(&self, p: &str, o: &N) -> Vec<&N> {
        self.triples
            .iter()
            .enumerate()
            .filter(|(_, t)| t.1 == p && &t.2 == o)
            .map(|(i, t)| {
                self.used[i].set(true);
                &t.0
            })
            .collect()
    }

    pub fn with_predicate(&self, p: &str) -> Vec<(&N, &N)> {
        self.triples
            .iter()
            .enumerate()
            .filter(|(_, t)| t.1 == p)
            .map(|(i, t)| {
                self.used[i].set(true);
                (&t.0, &t.2)
            })
            .collect()
    }

    pub fn list(&self, head: &N) -> Vec<&N> {
        let mut out = Vec::new();
        let mut at = head.clone();
        let nil = N::Iri(format!("{RDF}nil"));
        let mut guard = 0;
        while at != nil && guard < 10_000 {
            guard += 1;
            let Some(first) = self.object(&at, &format!("{RDF}first")) else { break };
            out.push(first);
            match self.object(&at, &format!("{RDF}rest")) {
                Some(next) => at = next.clone(),
                None => break,
            }
        }
        out
    }

    pub fn unused(&self) -> Vec<(String, usize)> {
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for (i, t) in self.triples.iter().enumerate() {
            if !self.used[i].get() {
                let key = if t.1 == format!("{RDF}type") { format!("rdf:type {}", t.2.iri().map(short).unwrap_or_default()) } else { short(&t.1) };
                *counts.entry(key).or_default() += 1;
            }
        }
        counts.into_iter().collect()
    }
}

pub fn from_turtle(text: &str, base: &str) -> Result<Graph, String> {
    use oxrdf::{NamedOrBlankNode, Term};
    let mut g = Graph::default();
    let parser = oxttl::TurtleParser::new().with_base_iri(base).map_err(|e| e.to_string())?;
    for t in parser.for_slice(text.as_bytes()) {
        let t = t.map_err(|e| format!("not Turtle: {e}"))?;
        let s = match t.subject {
            NamedOrBlankNode::NamedNode(n) => N::Iri(n.into_string()),
            NamedOrBlankNode::BlankNode(b) => N::Blank(b.into_string()),
        };
        let o = match t.object {
            Term::NamedNode(n) => N::Iri(n.into_string()),
            Term::BlankNode(b) => N::Blank(b.into_string()),
            Term::Literal(l) => N::Lit { value: l.value().to_string(), lang: l.language().map(str::to_string), datatype: l.datatype().as_str().to_string() },
        };
        g.add(s, t.predicate.into_string(), o);
    }
    Ok(g)
}
