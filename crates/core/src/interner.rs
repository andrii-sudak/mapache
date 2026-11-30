//! String interning. Each distinct tag key, tag value, role or user name is
//! stored once; primitives hold 4-byte `Sym` handles.

use std::sync::Arc;

use rustc_hash::FxHashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sym(pub u32);

impl Sym {
    /// The empty string. Also used for "no user" and "no role".
    pub const EMPTY: Sym = Sym(0);
}

#[derive(Clone)]
pub struct Interner {
    strings: Vec<Arc<str>>,
    map: FxHashMap<Arc<str>, Sym>,
}

impl Default for Interner {
    fn default() -> Self {
        let mut i = Interner {
            strings: Vec::new(),
            map: FxHashMap::default(),
        };
        i.intern("");
        i
    }
}

impl Interner {
    pub fn intern(&mut self, s: &str) -> Sym {
        if let Some(&sym) = self.map.get(s) {
            return sym;
        }
        let sym = Sym(self.strings.len() as u32);
        let arc: Arc<str> = Arc::from(s);
        self.strings.push(arc.clone());
        self.map.insert(arc, sym);
        sym
    }

    /// Look up without inserting.
    pub fn get(&self, s: &str) -> Option<Sym> {
        self.map.get(s).copied()
    }

    pub fn resolve(&self, sym: Sym) -> &str {
        &self.strings[sym.0 as usize]
    }

    /// Approximate heap bytes: string data, Arc headers, the vector and
    /// the hash map (key + value + control byte, at ~7/8 load).
    pub fn heap_bytes(&self) -> usize {
        let data: usize = self.strings.iter().map(|s| s.len() + 16).sum();
        data + self.strings.capacity() * 16 + self.map.capacity() * (16 + 4 + 1)
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.len() <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interns_once() {
        let mut i = Interner::default();
        let a = i.intern("highway");
        let b = i.intern("highway");
        assert_eq!(a, b);
        assert_eq!(i.resolve(a), "highway");
        assert_eq!(i.intern(""), Sym::EMPTY);
        assert_eq!(i.get("nope"), None);
    }
}
