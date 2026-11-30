//! The repository's docs name files that exist: a renamed or removed
//! file leaves no reference behind in the README, `CONTRIBUTING.md` or
//! `docs/` (the changelog is history and not checked).
//!
//! Checked: relative Markdown links, and code spans that read as paths
//! of the repository (starting `crates/`, `docs/`, `.github/`,
//! or a crate's folder and then `src/`, `tests/`…), or as a source file
//! (`lanes_ui.rs`, found anywhere). Other file names (`settings.json` in
//! the config folder) are the user's, not the repository's.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Every file and folder of the repository, relative, with `/`.
fn paths(root: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), "target" | ".git" | "node_modules") {
                continue;
            }
            out.insert(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            if p.is_dir() {
                stack.push(p);
            }
        }
    }
    out
}

/// `a/./b/../c` → `a/c`.
fn normal(p: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            c => parts.push(c),
        }
    }
    parts.join("/")
}

fn docs(root: &Path) -> Vec<String> {
    let mut out = vec!["README.md".to_string(), "README.es.md".to_string(), "CONTRIBUTING.md".to_string()];
    let mut stack = vec![root.join("docs")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out
}

/// Whether a code span names a path of the repository.
fn repo_path(t: &str, crates: &HashSet<String>) -> bool {
    if t.contains(['*', '<', ' ', '{', '$']) || t.contains("://") {
        return false;
    }
    let mut parts = t.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next();
    match second {
        None => t.ends_with(".rs") && !t.contains("::"),
        Some(s) => matches!(first, "crates" | "docs" | ".github") || (crates.contains(first) && matches!(s, "src" | "tests" | "styles" | "locales" | "build.rs" | "Cargo.toml")),
    }
}

#[test]
fn docs_name_files_that_exist() {
    let root = root();
    let all = paths(&root);
    let crates: HashSet<String> = all.iter().filter_map(|p| p.strip_prefix("crates/")).filter(|p| !p.contains('/')).map(str::to_string).collect();
    let exists = |t: &str, dir: &str| {
        let t = t.trim_end_matches('/');
        [t.to_string(), format!("crates/{t}"), normal(&format!("{dir}/{t}"))].iter().any(|c| all.contains(c)) || all.iter().any(|p| p.ends_with(&format!("/{t}")))
    };
    let mut missing = Vec::new();
    for doc in docs(&root) {
        let text = std::fs::read_to_string(root.join(&doc)).unwrap();
        let dir = doc.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        for (n, line) in text.lines().enumerate() {
            // Code spans.
            for (k, span) in line.split('`').enumerate() {
                if k % 2 == 1 && repo_path(span, &crates) && !exists(span, dir) {
                    missing.push(format!("{doc}:{}: `{span}`", n + 1));
                }
            }
            // Relative links.
            let mut rest = line;
            while let Some(i) = rest.find("](") {
                rest = &rest[i + 2..];
                let end = rest.find(')').unwrap_or(rest.len());
                let target = rest[..end].split('#').next().unwrap_or("");
                if !target.is_empty() && !target.contains("://") && !target.starts_with("mailto:") && !all.contains(&normal(&format!("{dir}/{target}"))) {
                    missing.push(format!("{doc}:{}: link {target}", n + 1));
                }
            }
        }
    }
    assert!(missing.is_empty(), "docs name files that don't exist:\n{}", missing.join("\n"));
}

/// The user guide is in English (`docs/guide/`) and Spanish
/// (`docs/guide/es/`), page for page and screenshot for screenshot: a page
/// or picture in one language and not the other fails.
#[test]
fn guide_in_both_languages() {
    let root = root();
    let guide = root.join("docs/guide");
    // Files under `dir`, relative to it, leaving out `skip`.
    fn files(dir: &Path, skip: Option<&Path>) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if Some(p.as_path()) == skip {
                    continue;
                }
                if p.is_dir() {
                    stack.push(p);
                } else if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                    out.push(p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.sort();
        out
    }
    let es_dir = guide.join("es");
    let en = files(&guide, Some(&es_dir));
    let es = files(&es_dir, None);
    let only_en: Vec<_> = en.iter().filter(|f| !es.contains(f)).collect();
    let only_es: Vec<_> = es.iter().filter(|f| !en.contains(f)).collect();
    assert!(only_en.is_empty() && only_es.is_empty(), "the guide must have each page and picture in both languages\nonly in English: {only_en:?}\nonly in Spanish: {only_es:?}");
}
