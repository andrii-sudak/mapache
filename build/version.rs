// The app's version, YYYY.M.D (2026.1.5: no leading zeros), with a
// letter for a publication (2026.1.5a, the day's first, 2026.1.5b…; up to
// 2026.12.4 the day's first had none): a publication's, written by scripts/publish.sh in `build/release-version`
// of the public copy; else the date of the last commit (the same for every
// build of that code), else the day it is built. Shared by the build
// scripts of the binaries (`include!`), as MAPACHE_VERSION, which hand it
// to `mapache_io::api::set_version` at start: a library crate that built
// it in would be rebuilt, with all that depend on it, after every commit.

/// A publication's version as `build/release-version` says it, if it is
/// one (YYYY.M.D and at most one letter a–z).
fn release_version(text: &str) -> Option<String> {
    let v = text.trim();
    let (date, letter) = match v.char_indices().last() {
        Some((i, c)) if c.is_ascii_lowercase() => (&v[..i], Some(c)),
        _ => (v, None),
    };
    let parts: Vec<&str> = date.split('.').collect();
    let ok = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && !p.starts_with('0') && p.chars().all(|c| c.is_ascii_digit()));
    (ok && letter.is_none_or(|c| c.is_ascii_lowercase())).then(|| v.to_string())
}

fn emit_version() {
    let root = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    // A publication says its version. Cargo takes a watched file that
    // doesn't exist as changed on every build (and so rebuilt this crate
    // and all that depend on it), so without the file the folder is
    // watched: writing the file there is a change to it.
    let release = root.join("build/release-version");
    let watched = if release.exists() { release.clone() } else { root.join("build") };
    println!("cargo:rerun-if-changed={}", watched.display());
    if let Some(v) = std::fs::read_to_string(&release).ok().and_then(|t| release_version(&t)) {
        println!("cargo:rustc-env=MAPACHE_VERSION={v}");
        return;
    }
    // A new commit, a checkout: the version may change.
    for f in [".git/HEAD", ".git/logs/HEAD"] {
        let p = root.join(f);
        if p.exists() {
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
    let from_git = std::process::Command::new("git")
        .args(["log", "-1", "--format=%cd", "--date=format:%Y.%m.%d"])
        .current_dir(&root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let p: Vec<u32> = s.split('.').filter_map(|x| x.parse().ok()).collect();
            (p.len() == 3).then(|| (p[0] as i64, p[1], p[2]))
        });
    let (y, m, d) = from_git.unwrap_or_else(|| {
        let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
        civil(days)
    });
    let version = format!("{y}.{m}.{d}");
    println!("cargo:rustc-env=MAPACHE_VERSION={version}");
}

/// Year, month, day of a day count since 1970-01-01 (H. Hinnant's
/// days_from_civil, backwards).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
