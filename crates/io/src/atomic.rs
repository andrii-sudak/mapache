//! Files written whole or not at all: into a temporary file beside the
//! file, then renamed over it, so a reader (another thread, the next
//! start after a crash) finds the old file or the new one, never half of
//! one. One copy for saves, sessions, settings and caches.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// How much a file is worth keeping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// A cache (tiles, catalogs): lost, it is fetched again; not flushed
    /// to the disk (that costs time on every tile).
    Cache,
    /// The user's work or settings: flushed to the disk before it takes
    /// the old file's place.
    Durable,
    /// As `Durable`, readable by its owner only (unix) from the moment
    /// it exists: tokens.
    Private,
}

/// Write `path` with `write`. A failed write leaves the old file as it
/// was and no temporary file behind.
pub fn write(path: &Path, keep: Keep, write: impl FnOnce(&mut BufWriter<File>) -> Result<(), String>) -> Result<(), String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    // Its own name: two threads writing the same file (a tile asked
    // twice) don't write into one temporary file.
    let tmp = path.with_file_name(format!(".{name}.{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    if keep == Keep::Private {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let written = o
        .open(&tmp)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|f| {
            let mut w = BufWriter::with_capacity(1 << 20, f);
            write(&mut w)?;
            let f = w.into_inner().map_err(|e| format!("{}: {}", path.display(), e.error()))?;
            if keep != Keep::Cache {
                f.sync_all().map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Ok(())
        })
        .and_then(|()| std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display())));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Keep `bytes` as the cache file `path` (its folders made first). A
/// cache: a failure is let go (it is fetched again).
pub fn write_cache(path: &Path, bytes: &[u8]) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = write_bytes(path, Keep::Cache, bytes);
}

/// How long ago a file was last written (None: no file, or no clock).
pub fn age(path: &Path) -> Option<std::time::Duration> {
    std::fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()
}

/// What a cached download holds: read from the cache file `path` when
/// it is there, younger than `max_age` (None: any age) and `decode`s;
/// else downloaded, decoded and only then kept, so the cache holds no
/// error pages nor files cut short (one found is deleted).
pub fn cached<T>(path: Option<&Path>, max_age: Option<std::time::Duration>, decode: impl Fn(&[u8]) -> Result<T, String>, download: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<T, String> {
    if let Some(p) = path {
        let fresh = max_age.is_none_or(|m| age(p).is_some_and(|a| a < m));
        if let Some(bytes) = fresh.then(|| std::fs::read(p).ok()).flatten() {
            match decode(&bytes) {
                Ok(v) => return Ok(v),
                Err(_) => {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
    let bytes = download()?;
    let v = decode(&bytes)?;
    if let Some(p) = path {
        write_cache(p, &bytes);
    }
    Ok(v)
}

/// Keep the cache folder `root` (and everything under it) within
/// `max_bytes`: past it, the files written longest ago go first, down to
/// nine tenths of it (so it isn't trimmed again at once). Run it off the
/// UI thread: it walks the whole folder.
pub fn prune(root: &Path, max_bytes: u64) {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else {
                files.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()));
            }
        }
    }
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= max_bytes {
        return;
    }
    files.sort();
    for (_, len, p) in files {
        if total <= max_bytes / 10 * 9 {
            break;
        }
        if std::fs::remove_file(p).is_ok() {
            total -= len;
        }
    }
}

/// Write `bytes` to `path` ([`write`]).
pub fn write_bytes(path: &Path, keep: Keep, bytes: &[u8]) -> Result<(), String> {
    write(path, keep, |w| w.write_all(bytes).map_err(|e| e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_keeps_the_newest_within_the_limit() {
        let root = std::env::temp_dir().join(format!("mapache-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for (i, name) in ["a/1", "a/2", "b/3", "b/4"].iter().enumerate() {
            let p = root.join(name);
            write_cache(&p, &[0u8; 100]);
            // Written in order: 1 the oldest.
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(old + std::time::Duration::from_secs(i as u64 * 60)).unwrap();
        }
        prune(&root, 1000);
        assert_eq!(["a/1", "a/2", "b/3", "b/4"].iter().filter(|n| root.join(n).exists()).count(), 4, "within the limit: nothing goes");
        prune(&root, 300);
        let left: Vec<_> = ["a/1", "a/2", "b/3", "b/4"].into_iter().filter(|n| root.join(n).exists()).collect();
        assert_eq!(left, ["b/3", "b/4"], "down to nine tenths of 300: the two oldest go");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("mapache-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.txt");
        write_bytes(&path, Keep::Durable, b"one").unwrap();
        // A write that fails halfway: the old file stays, nothing else.
        let e = write(&path, Keep::Cache, |w| {
            w.write_all(b"half").map_err(|e| e.to_string())?;
            Err("no more".into())
        });
        assert_eq!(e, Err("no more".into()));
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left");
        write_bytes(&path, Keep::Private, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cached_keeps_only_what_decodes() {
        let dir = std::env::temp_dir().join(format!("mapache-cached-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("t").join("x.txt");
        let num = |b: &[u8]| std::str::from_utf8(b).ok().and_then(|s| s.parse::<u32>().ok()).ok_or_else(|| "not a number".to_string());
        // An error page isn't kept.
        assert!(cached(Some(&path), None, num, || Ok(b"<html>".to_vec())).is_err());
        assert!(!path.exists());
        assert_eq!(cached(Some(&path), None, num, || Ok(b"7".to_vec())), Ok(7));
        // From the file now: the download isn't asked.
        assert_eq!(cached(Some(&path), None, num, || Err("offline".into())), Ok(7));
        // Too old: asked again.
        assert_eq!(cached(Some(&path), Some(std::time::Duration::ZERO), num, || Ok(b"8".to_vec())), Ok(8));
        // A bad file is deleted and asked again.
        std::fs::write(&path, b"cut").unwrap();
        assert_eq!(cached(Some(&path), None, num, || Err("offline".into())), Err("offline".into()));
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
