//! Street-level photos as a map layer: Panoramax (open, federated) and
//! Mapillary (needs a client token in settings). Photos in view load when
//! zoomed in; clicking one opens it with its date, author and a link.

use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, RichText, TextureHandle};
use mapache_core::{BBox, LatLon};
use serde_json::Value;

use crate::icons;
use crate::i18n::trf;

#[derive(Clone, Debug, Default)]
pub struct Photo {
    pub source: &'static str,
    pub id: String,
    pub at: LatLon,
    /// Direction the camera faced, degrees clockwise from north.
    pub azimuth: Option<f32>,
    pub image: String,
    pub page: String,
    pub date: String,
    pub author: String,
    pub license: String,
}

/// Panoramax photos load when zoomed in this far (meters per point).
pub const MAX_SCALE: f64 = 8.0;

/// A street photo source, shown as a layer of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Panoramax,
    Mapillary,
    /// The user's own geotagged photos, from folders.
    Local,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Panoramax => "Panoramax",
            Source::Mapillary => "Mapillary",
            Source::Local => "Your photos",
        }
    }
    /// Photos load from this zoom in (meters per point).
    pub fn max_scale(self) -> f64 {
        match self {
            Source::Panoramax => MAX_SCALE,
            Source::Mapillary => MLY_SCALE,
            Source::Local => 1000.0,
        }
    }
}

#[derive(Default)]
pub struct Photos {
    /// Photo layers added, in order, each with its visibility.
    pub layers: Vec<(Source, bool)>,
    pub mapillary_token: String,
    /// The user's geotagged photos (shown with the others while their
    /// layer is), and how many of the last folder had no position.
    pub local: Vec<Photo>,
    pub local_dirs: Vec<std::path::PathBuf>,
    /// Photos of the visible layers.
    pub photos: Vec<Photo>,
    /// Mapillary tiles already decoded.
    tiles: TileCache,
    /// Area loaded, and which sources were asked for it.
    loaded_for: Option<(BBox, bool, bool)>,
    wanted: crate::throttle::Settle,
    rx: Option<Receiver<Msg>>,
    /// The next part of a load replaces the photos shown (rather than
    /// adding to them).
    fresh: bool,
    pub error: Option<String>,
    /// The data was of another map than the Earth's last frame (ADR 0027).
    off_earth: bool,
    /// The photo being looked at, and its picture once loaded.
    pub open: Option<usize>,
    /// Pictures by URL: loaded (or why not), and the ones on the way.
    /// Each loads on its own, so opening another photo never waits for
    /// (or gets stuck behind) the previous one.
    pictures: std::collections::HashMap<String, Result<TextureHandle, String>>,
    /// Loaded pictures, most recently looked at first: the oldest goes
    /// when there are too many.
    recent: std::collections::VecDeque<String>,
    loading: std::collections::HashSet<String>,
    picture_chan: Option<(std::sync::mpsc::Sender<(String, Result<egui::ColorImage, String>)>, Receiver<(String, Result<egui::ColorImage, String>)>)>,
    /// Photo folders being read, each with whether to announce it.
    folders: Vec<(Receiver<(Vec<Photo>, usize)>, bool)>,
    /// Photo folders read since the app last looked.
    pub folders_done: Vec<FolderDone>,
}

/// Requests give up after a while instead of hanging a load forever; one
/// agent for all (its connections reused).
fn http() -> &'static ureq::Agent {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    A.get_or_init(|| mapache_io::http::timed(mapache_io::http::CONNECT, std::time::Duration::from_secs(25)))
}

/// A failed request in words (Mapillary answers 429 when asked too fast).
fn why(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(429) => crate::i18n::tr("The server is limiting requests. Try again in a moment").to_string(),
        ureq::Error::Timeout(_) => crate::i18n::tr("The server took too long to answer").to_string(),
        e => e.to_string(),
    }
}

impl Photos {
    /// Whether a photo's picture is loaded (shows at once when opened).
    pub fn is_cached(&self, p: &Photo) -> bool {
        matches!(self.pictures.get(&p.image), Some(Ok(_)))
    }

    /// A new Mapillary token: load the view again with it.
    pub fn set_mapillary_token(&mut self, token: String) {
        self.mapillary_token = token;
        self.loaded_for = None;
    }

    /// Add a source's layer (shown), unless it's there already.
    pub fn add(&mut self, source: Source) {
        match self.layers.iter_mut().find(|(s, _)| *s == source) {
            Some(l) => l.1 = true,
            None => self.layers.push((source, true)),
        }
        self.loaded_for = None;
    }

    pub fn remove(&mut self, source: Source) {
        self.layers.retain(|(s, _)| *s != source);
        self.drop_source(source);
        if source == Source::Local {
            self.local.clear();
            self.local_dirs.clear();
            // Folders still being read don't bring it back.
            self.folders.clear();
        }
    }

    pub fn set_visible(&mut self, source: Source, on: bool) {
        if let Some(l) = self.layers.iter_mut().find(|(s, _)| *s == source) {
            l.1 = on;
        }
        if on && source == Source::Local {
            self.drop_source(Source::Local);
            self.photos.extend(self.local.iter().cloned());
        } else if on {
            self.loaded_for = None;
        } else {
            self.drop_source(source);
        }
    }

    /// Add the geotagged JPEG photos of a folder (and its subfolders) as
    /// the "Your photos" layer: placed by their EXIF position, facing
    /// their direction. The folder is read in the background; what came
    /// of it arrives in `folders_done` (`announce` passed along: the
    /// app says so and frames them).
    pub fn add_folder(&mut self, dir: &std::path::Path, ctx: &egui::Context, announce: bool) {
        if !self.local_dirs.iter().any(|d| d == dir) {
            self.local_dirs.push(dir.to_path_buf());
        }
        match self.layers.iter_mut().find(|(s, _)| *s == Source::Local) {
            Some(l) => l.1 = true,
            None => self.layers.push((Source::Local, true)),
        }
        let (tx, rx) = channel();
        let d = dir.to_path_buf();
        crate::loader::reply(&tx, ctx, move || scan_folder(&d));
        self.folders.push((rx, announce));
    }

    /// Folders read meanwhile: their photos join the layer.
    fn receive_folders(&mut self) {
        let mut done = Vec::new();
        self.folders.retain(|(rx, announce)| match rx.try_recv() {
            Ok(r) => {
                done.push((r, *announce));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for ((placed, unplaced), announce) in done {
            let n = placed.len();
            let ids: std::collections::HashSet<&str> = placed.iter().map(|p| p.id.as_str()).collect();
            self.local.retain(|old| !ids.contains(old.id.as_str()));
            self.local.extend(placed);
            if self.visible(Source::Local) {
                self.drop_source(Source::Local);
                self.photos.extend(self.local.iter().cloned());
            }
            self.folders_done.push(FolderDone { placed: n, unplaced, announce });
        }
    }
}

/// A photo folder read: how many photos were placed and how many had no
/// position.
pub struct FolderDone {
    pub placed: usize,
    pub unplaced: usize,
    pub announce: bool,
}

/// The geotagged JPEG photos of a folder and its subfolders (up to about
/// 5000 files), and how many had no position.
fn scan_folder(dir: &std::path::Path) -> (Vec<Photo>, usize) {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "jpg" | "jpeg")) {
                files.push(p);
            }
        }
        if files.len() > 5000 {
            break;
        }
    }
    files.sort();
    let (mut placed, mut unplaced) = (Vec::new(), 0);
    for p in files {
        // EXIF is at the start: no need to read the whole picture.
        let head = {
            use std::io::Read;
            let mut buf = Vec::new();
            std::fs::File::open(&p).and_then(|f| f.take(256 * 1024).read_to_end(&mut buf)).ok().map(|_| buf)
        };
        let info = head.and_then(|h| mapache_io::exif::read(&h));
        match info.as_ref().and_then(|i| Some((i.lat?, i.lon?))) {
            Some((lat, lon)) => {
                let info = info.unwrap();
                let path = p.to_string_lossy().into_owned();
                placed.push(Photo {
                    source: "Local",
                    id: path.clone(),
                    at: LatLon::from_degrees(lat, lon),
                    azimuth: info.direction,
                    image: format!("file://{path}"),
                    page: path,
                    date: info.taken.unwrap_or_default(),
                    ..Default::default()
                });
            }
            None => unplaced += 1,
        }
    }
    (placed, unplaced)
}

impl Photos {
    /// Where the user's photos are, to frame them.
    pub fn local_bbox(&self) -> Option<BBox> {
        let mut b = BBox::EMPTY;
        self.local.iter().for_each(|p| b.extend(p.at));
        (!b.is_empty()).then_some(b)
    }

    fn visible(&self, source: Source) -> bool {
        self.layers.iter().any(|&(s, on)| s == source && on)
    }

    /// Forget a source's photos (they come back from the server, or the
    /// Mapillary tile cache, when shown again).
    fn drop_source(&mut self, source: Source) {
        let name = source.name();
        let open = self.open.and_then(|i| self.photos.get(i)).map(|p| p.id.clone());
        self.photos.retain(|p| p.source != name);
        self.open = open.and_then(|id| self.photos.iter().position(|p| p.id == id));
        if let Some((_, pano, mly)) = &mut self.loaded_for {
            match source {
                Source::Panoramax => *pano = false,
                Source::Mapillary => *mly = false,
                Source::Local => {}
            }
        }
    }
}

fn get_json(url: &str) -> Result<Value, String> {
    let body = http()
        .get(url)
        .call()
        .map_err(|e| format!("photos: {}", why(e)))?
        .into_body()
        .with_config()
        .limit(32 << 20)
        .read_to_string()
        .map_err(|e| format!("photos: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("photos: {e}"))
}

pub fn parse_panoramax(v: &Value) -> Vec<Photo> {
    v["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let c = f["geometry"]["coordinates"].as_array()?;
            let p = &f["properties"];
            let id = f["id"].as_str()?.to_string();
            Some(Photo {
                source: "Panoramax",
                at: LatLon::from_degrees(c.get(1)?.as_f64()?, c.first()?.as_f64()?),
                azimuth: p["view:azimuth"].as_f64().map(|a| a as f32),
                image: f["assets"]["sd"]["href"].as_str().or(f["assets"]["thumb"]["href"].as_str())?.to_string(),
                page: format!("https://api.panoramax.xyz/#focus=pic&pic={id}"),
                date: p["datetime"].as_str().unwrap_or("").chars().take(10).collect(),
                author: f["providers"].as_array().and_then(|a| a.first()).and_then(|x| x["name"].as_str()).unwrap_or("").to_string(),
                license: p["license"].as_str().unwrap_or("").to_string(),
                id,
            })
        })
        .collect()
}


/// Mapillary's photos come from its vector tiles (as in iD and JOSM): its
/// search API refuses dense areas. Tiles at this zoom, fetched only when
/// zoomed in this far (m/pt), at most this many around the view's center.
const MLY_ZOOM: u8 = 14;
pub const MLY_SCALE: f64 = 2.5;
const MLY_MAX_TILES: usize = 9;

/// Decoded Mapillary tiles, kept for the session: (x, y) → photos.
pub type TileCache = std::sync::Arc<std::sync::Mutex<rustc_hash::FxHashMap<(u32, u32), Vec<Photo>>>>;

/// The z14 tiles covering `b`, those nearest its center first.
fn mapillary_tiles(b: BBox) -> Vec<(u32, u32)> {
    use mapache_core::geo::tile_of;
    let ((x0, y0), (x1, y1)) = (tile_of(LatLon::from_degrees(b.max.lat(), b.min.lon()), MLY_ZOOM), tile_of(LatLon::from_degrees(b.min.lat(), b.max.lon()), MLY_ZOOM));
    let (cx, cy) = tile_of(b.center(), MLY_ZOOM);
    let mut tiles: Vec<(u32, u32)> = (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (x, y))).collect();
    tiles.sort_by_key(|&(x, y)| (x as i64 - cx as i64).pow(2) + (y as i64 - cy as i64).pow(2));
    tiles.truncate(MLY_MAX_TILES);
    tiles
}

/// The photos of one Mapillary tile: the points of its "image" layer,
/// thinned to about one per 10 m (sequences have one every meter or two).
fn mapillary_tile(x: u32, y: u32, token: &str) -> Result<Vec<Photo>, String> {
    let url = format!("https://tiles.mapillary.com/maps/vtp/mly1_public/2/{MLY_ZOOM}/{x}/{y}?access_token={}", token.trim());
    let bytes = mapache_io::http::get_bytes(&url, 64 << 20, "tile")?;
    let mut seen = rustc_hash::FxHashSet::default();
    let mut out = Vec::new();
    for f in mvt::points(&bytes, "image")? {
        let (fx, fy) = (x as f64 + f.x / f.extent, y as f64 + f.y / f.extent);
        let at = mapache_core::geo::tile_point(fx, fy, MLY_ZOOM);
        let (lat, lon) = (at.lat(), at.lon());
        if !seen.insert(((lat * 1e4) as i64, (lon * 1e4) as i64)) {
            continue;
        }
        let id = f.props.get("id").map(|v| v.to_string()).unwrap_or_default();
        let ms = f.props.get("captured_at").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
        out.push(Photo {
            source: "Mapillary",
            at: LatLon::from_degrees(lat, lon),
            azimuth: f.props.get("compass_angle").and_then(|v| v.as_f64()).map(|a| a as f32),
            // The picture's URL is asked for when the photo is opened.
            image: format!("mapillary:{id}"),
            page: format!("https://www.mapillary.com/app/?pKey={id}"),
            date: if ms > 0 { mapache_core::timestamp::day(ms / 1000) } else { String::new() },
            author: String::new(),
            license: "CC BY-SA 4.0".into(),
            id,
        });
    }
    Ok(out)
}

/// The picture URL of a Mapillary photo ("mapillary:<id>").
fn mapillary_picture(id: &str, token: &str) -> Result<String, String> {
    let v = get_json(&format!("https://graph.mapillary.com/{id}?fields=thumb_1024_url&access_token={}", token.trim()))?;
    v["thumb_1024_url"].as_str().map(str::to_string).ok_or_else(|| "no picture for this photo".into())
}

/// What a load sends back, as it comes: photos of one source or tile
/// (shown at once), then the end, with any failure as a warning.
enum Msg {
    Part(Vec<Photo>),
    Done(Option<String>),
}

/// Photos of the area from each source on its own, sent as they arrive:
/// cached Mapillary tiles at once, then Panoramax and each new tile (the
/// ones near the middle first). One source failing doesn't lose the others.
fn fetch_streaming(b: BBox, panoramax: bool, mapillary: Option<(String, TileCache)>, tx: Sender<Msg>, ctx: Option<egui::Context>) {
    let send = move |tx: &Sender<Msg>, m: Msg| {
        let _ = tx.send(m);
        if let Some(c) = &ctx {
            c.request_repaint();
        }
    };
    let mut jobs: Vec<std::thread::JoinHandle<Option<String>>> = Vec::new();
    if panoramax {
        let (tx, send) = (tx.clone(), send.clone());
        let bbox = format!("{:.6},{:.6},{:.6},{:.6}", b.min.lon(), b.min.lat(), b.max.lon(), b.max.lat());
        jobs.push(std::thread::spawn(move || match get_json(&format!("https://api.panoramax.xyz/api/search?bbox={bbox}&limit=300")) {
            Ok(v) => {
                send(&tx, Msg::Part(parse_panoramax(&v)));
                None
            }
            Err(e) => Some(format!("Panoramax: {e}")),
        }));
    }
    if let Some((token, cache)) = mapillary {
        for (x, y) in mapillary_tiles(b) {
            let cached = cache.lock().ok().and_then(|c| c.get(&(x, y)).cloned());
            match cached {
                Some(p) => send(&tx, Msg::Part(p.into_iter().filter(|p| b.contains(p.at)).collect())),
                None => {
                    let (tx, send, token, cache) = (tx.clone(), send.clone(), token.clone(), cache.clone());
                    jobs.push(std::thread::spawn(move || match mapillary_tile(x, y, &token) {
                        Ok(p) => {
                            send(&tx, Msg::Part(p.iter().filter(|p| b.contains(p.at)).cloned().collect()));
                            if let Ok(mut c) = cache.lock() {
                                c.insert((x, y), p);
                            }
                            None
                        }
                        Err(e) => Some(format!("Mapillary: {e}")),
                    }));
                }
            }
        }
    }
    let mut errors: Vec<String> = jobs.into_iter().filter_map(|h| h.join().unwrap_or(Some("crashed".into()))).collect();
    errors.dedup();
    send(&tx, Msg::Done((!errors.is_empty()).then(|| errors.join("; "))));
}

/// The same, all at once (for tests): photos and the warning, if any.
#[cfg(test)]
fn fetch(b: BBox, panoramax: bool, mapillary: Option<(String, TileCache)>) -> Result<(Vec<Photo>, Option<String>), String> {
    let (tx, rx) = channel();
    fetch_streaming(b, panoramax, mapillary, tx, None);
    let mut out = Vec::new();
    for m in rx {
        match m {
            Msg::Part(p) => out.extend(p),
            Msg::Done(w) => return Ok((out, w)),
        }
    }
    Err("no answer".into())
}

/// Just enough of Mapbox Vector Tiles (protobuf) to read point layers.
mod mvt {
    use std::collections::HashMap;

    pub enum Value {
        Str(String),
        Num(f64),
        Int(i64),
        Bool(bool),
    }

    impl Value {
        pub fn as_f64(&self) -> Option<f64> {
            match self {
                Value::Num(v) => Some(*v),
                Value::Int(v) => Some(*v as f64),
                _ => None,
            }
        }
    }

    impl std::fmt::Display for Value {
        fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            match self {
                Value::Str(s) => write!(f, "{s}"),
                Value::Num(v) => write!(f, "{v}"),
                Value::Int(v) => write!(f, "{v}"),
                Value::Bool(v) => write!(f, "{v}"),
            }
        }
    }

    pub struct Point {
        pub x: f64,
        pub y: f64,
        pub extent: f64,
        pub props: HashMap<String, Value>,
    }

    struct Reader<'a> {
        b: &'a [u8],
        i: usize,
    }

    impl<'a> Reader<'a> {
        fn varint(&mut self) -> Result<u64, String> {
            let mut v = 0u64;
            for shift in (0..64).step_by(7) {
                let byte = *self.b.get(self.i).ok_or("truncated tile")?;
                self.i += 1;
                v |= ((byte & 0x7f) as u64) << shift;
                if byte & 0x80 == 0 {
                    return Ok(v);
                }
            }
            Err("bad varint".into())
        }
        /// (field, wire type), or None at the end.
        fn key(&mut self) -> Result<Option<(u64, u64)>, String> {
            if self.i >= self.b.len() {
                return Ok(None);
            }
            let k = self.varint()?;
            Ok(Some((k >> 3, k & 7)))
        }
        fn bytes(&mut self) -> Result<&'a [u8], String> {
            let n = self.varint()? as usize;
            let s = self.b.get(self.i..self.i + n).ok_or("truncated tile")?;
            self.i += n;
            Ok(s)
        }
        fn skip(&mut self, wire: u64) -> Result<(), String> {
            match wire {
                0 => {
                    self.varint()?;
                }
                1 => self.i += 8,
                2 => {
                    self.bytes()?;
                }
                5 => self.i += 4,
                _ => return Err("bad wire type".into()),
            }
            Ok(())
        }
        fn fixed(&mut self, n: usize) -> Result<&'a [u8], String> {
            let s = self.b.get(self.i..self.i + n).ok_or("truncated tile")?;
            self.i += n;
            Ok(s)
        }
    }

    fn packed(b: &[u8]) -> Result<Vec<u32>, String> {
        let mut r = Reader { b, i: 0 };
        let mut v = Vec::new();
        while r.i < b.len() {
            v.push(r.varint()? as u32);
        }
        Ok(v)
    }

    fn value(b: &[u8]) -> Result<Value, String> {
        let mut r = Reader { b, i: 0 };
        let mut out = Value::Bool(false);
        while let Some((field, wire)) = r.key()? {
            out = match (field, wire) {
                (1, 2) => Value::Str(String::from_utf8_lossy(r.bytes()?).into_owned()),
                (2, 5) => Value::Num(f32::from_le_bytes(r.fixed(4)?.try_into().unwrap()) as f64),
                (3, 1) => Value::Num(f64::from_le_bytes(r.fixed(8)?.try_into().unwrap())),
                (4, 0) | (5, 0) => Value::Int(r.varint()? as i64),
                (6, 0) => {
                    let z = r.varint()?;
                    Value::Int(((z >> 1) as i64) ^ -((z & 1) as i64))
                }
                (7, 0) => Value::Bool(r.varint()? != 0),
                (_, w) => {
                    r.skip(w)?;
                    continue;
                }
            };
        }
        Ok(out)
    }

    /// Points of the layer `name`, in tile coordinates (0..extent).
    pub fn points(tile: &[u8], name: &str) -> Result<Vec<Point>, String> {
        let mut r = Reader { b: tile, i: 0 };
        let mut out = Vec::new();
        while let Some((field, wire)) = r.key()? {
            if (field, wire) != (3, 2) {
                r.skip(wire)?;
                continue;
            }
            // A layer: name, features, keys, values, extent.
            let mut l = Reader { b: r.bytes()?, i: 0 };
            let (mut lname, mut features, mut keys, mut values, mut extent) = (String::new(), Vec::new(), Vec::new(), Vec::new(), 4096.0);
            while let Some((f, w)) = l.key()? {
                match (f, w) {
                    (1, 2) => lname = String::from_utf8_lossy(l.bytes()?).into_owned(),
                    (2, 2) => features.push(l.bytes()?),
                    (3, 2) => keys.push(String::from_utf8_lossy(l.bytes()?).into_owned()),
                    (4, 2) => values.push(l.bytes()?),
                    (5, 0) => extent = l.varint()? as f64,
                    (_, w) => l.skip(w)?,
                }
            }
            if lname != name {
                continue;
            }
            let values: Vec<Value> = values.into_iter().map(value).collect::<Result<_, _>>()?;
            for fb in features {
                let mut fr = Reader { b: fb, i: 0 };
                let (mut tags, mut geom) = (Vec::new(), Vec::new());
                while let Some((f, w)) = fr.key()? {
                    match (f, w) {
                        (2, 2) => tags = packed(fr.bytes()?)?,
                        (4, 2) => geom = packed(fr.bytes()?)?,
                        (_, w) => fr.skip(w)?,
                    }
                }
                // MoveTo (command 1) with one point: zigzag dx, dy.
                if geom.len() < 3 || geom[0] & 7 != 1 {
                    continue;
                }
                let zz = |v: u32| ((v >> 1) as i64) ^ -((v & 1) as i64);
                let mut props = HashMap::new();
                for kv in tags.chunks(2) {
                    if let (Some(k), Some(v)) = (keys.get(kv[0] as usize), kv.get(1).and_then(|&i| values.get(i as usize))) {
                        let v = match v {
                            Value::Str(s) => Value::Str(s.clone()),
                            Value::Num(n) => Value::Num(*n),
                            Value::Int(n) => Value::Int(*n),
                            Value::Bool(b) => Value::Bool(*b),
                        };
                        props.insert(k.clone(), v);
                    }
                }
                out.push(Point { x: zz(geom[1]) as f64, y: zz(geom[2]) as f64, extent, props });
            }
        }
        Ok(out)
    }
}

impl Photos {
    /// Keep the photos of the view loaded (debounced, zoomed in only).
    /// `earth`: the data is of real places (ADR 0027); on another map the
    /// street-level services have nothing, and aren't asked.
    pub fn tick(&mut self, ctx: &egui::Context, view: BBox, scale: f64, earth: bool) {
        self.receive_folders();
        if !earth {
            // Said once, when a street-level layer is shown.
            if !self.off_earth && (self.visible(Source::Panoramax) || self.visible(Source::Mapillary)) {
                self.error = Some(crate::i18n::tr("Street-level photos are of real places, so this map has none").to_string());
            }
            self.off_earth = true;
            self.photos.retain(|p| p.source == "Local");
            self.open = self.open.filter(|&i| i < self.photos.len());
            self.loaded_for = None;
            return;
        }
        self.off_earth = false;
        // Parts of the load in progress, shown as they come.
        let msgs: Vec<Msg> = self.rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for m in msgs {
            match m {
                Msg::Part(p) => {
                    if std::mem::take(&mut self.fresh) {
                        let open = self.open.and_then(|i| self.photos.get(i)).map(|p| p.id.clone());
                        // The user's own stay.
                        self.photos.retain(|x| x.source == "Local");
                        self.photos.extend(p);
                        self.open = open.and_then(|id| self.photos.iter().position(|p| p.id == id));
                    } else {
                        self.photos.extend(p);
                    }
                }
                Msg::Done(warning) => {
                    self.rx = None;
                    if std::mem::take(&mut self.fresh) {
                        self.photos.retain(|x| x.source == "Local");
                        self.open = None;
                    }
                    self.error = warning;
                }
            }
        }
        // Each visible source from its own zoom (Mapillary needs a closer
        // one); zooming in to it asks again.
        let with_pano = self.visible(Source::Panoramax) && scale <= MAX_SCALE;
        let with_mly = self.visible(Source::Mapillary) && !self.mapillary_token.trim().is_empty() && scale <= MLY_SCALE;
        if !(with_pano || with_mly) || view.is_empty() {
            return;
        }
        let covered = self.loaded_for.is_some_and(|(l, pano, mly)| l.contains(view.min) && l.contains(view.max) && (pano || !with_pano) && (mly || !with_mly));
        if covered || self.rx.is_some() {
            return;
        }
        // Wait for the view to settle before asking.
        if let Some(ask) = self.wanted.ready(view, ctx) {
            self.loaded_for = Some((ask, with_pano, with_mly));
            let (tx, rx) = channel();
            let token = with_mly.then(|| (self.mapillary_token.clone(), self.tiles.clone()));
            let ctx = ctx.clone();
            std::thread::spawn(move || fetch_streaming(ask, with_pano, token, tx, Some(ctx)));
            self.rx = Some(rx);
            self.fresh = true;
        }
    }

    /// The photo viewer window.
    pub fn viewer(&mut self, ctx: &egui::Context) {
        let Some(i) = self.open else { return };
        let Some(p) = self.photos.get(i).cloned() else {
            self.open = None;
            return;
        };
        // Pictures that came in, then this one's if it isn't here or on the way.
        let (tx, rx) = self.picture_chan.get_or_insert_with(channel);
        let tx = tx.clone();
        while let Ok((url, r)) = rx.try_recv() {
            self.loading.remove(&url);
            let tex = r.map(|img| ctx.load_texture(format!("photo-{url}"), img, egui::TextureOptions::LINEAR));
            // Counted with the rest (it may have come in after another was opened).
            if !self.recent.contains(&url) {
                self.recent.push_front(url.clone());
            }
            self.pictures.insert(url, tex);
        }
        // This one is the latest seen; past the limit the oldest go.
        const KEEP: usize = 16;
        self.recent.retain(|u| *u != p.image);
        self.recent.push_front(p.image.clone());
        while self.recent.len() > KEEP {
            if let Some(old) = self.recent.pop_back() {
                self.pictures.remove(&old);
            }
        }
        if !self.pictures.contains_key(&p.image) && self.loading.insert(p.image.clone()) {
            let url = p.image.clone();
            let token = self.mapillary_token.clone();
            let max_side = crate::pictures::max_side(ctx);
            crate::loader::reply(&tx, ctx, move || {
                let r = (|| -> Result<egui::ColorImage, String> {
                    // The user's photos come from disk, turned upright.
                    if let Some(path) = url.strip_prefix("file://") {
                        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                        let orientation = mapache_io::exif::read(&bytes).map(|i| i.orientation).unwrap_or(1);
                        let img = crate::pictures::upright(crate::pictures::decode(&bytes)?, orientation);
                        return Ok(crate::pictures::color_image(&crate::pictures::fit(img, max_side).to_rgba8()));
                    }
                    // Mapillary photos only know their id until opened.
                    let fetch_url = match url.strip_prefix("mapillary:") {
                        Some(id) => mapillary_picture(id, &token)?,
                        None => url.clone(),
                    };
                    let bytes = http().get(&fetch_url).call().map_err(why)?.into_body().with_config().limit(32 << 20).read_to_vec().map_err(|e| e.to_string())?;
                    crate::pictures::texture_image(&bytes, max_side)
                })();
                (url, r)
            });
        }
        let mut retry = false;
        let mut open = true;
        let title = if p.source == "Local" { std::path::Path::new(&p.page).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default() } else { trf("{source} photo", &[("source", &p.source)]) };
        crate::theme::window(ctx, title, egui::Id::unique("photo_window")).open(&mut open).default_size([560.0, 420.0]).collapsible(false).show(ctx, |ui| {
            match self.pictures.get(&p.image) {
                Some(Ok(tex)) => {
                    let w = ui.available_width();
                    let size = tex.size_vec2();
                    ui.image((tex.id(), egui::vec2(w, w * size.y / size.x.max(1.0))));
                }
                Some(Err(e)) => {
                    crate::theme::problem(ui, e);
                    retry = ui.button(icons::with("rotate-cw", crate::i18n::tr("Try again"))).clicked();
                }
                None => {
                    ui.add(egui::Spinner::new());
                }
            }
            ui.horizontal_wrapped(|ui| {
                if !p.date.is_empty() {
                    ui.label(&p.date);
                }
                if !p.author.is_empty() {
                    ui.label(RichText::new(&p.author).strong());
                }
                if !p.license.is_empty() {
                    ui.label(RichText::new(&p.license).weak());
                }
                if let Some(a) = p.azimuth {
                    ui.label(RichText::new(trf("facing {deg}°", &[("deg", &format!("{a:.0}"))])).weak());
                }
                if p.source == "Local" {
                    ui.hyperlink_to(icons::with("external-link", crate::i18n::tr("Open the file")), &p.image).on_hover_text(&p.page);
                } else {
                    ui.hyperlink_to(icons::with("external-link", &trf("Open on {site}", &[("site", &p.source)])), &p.page).on_hover_text(&p.id);
                }
            });
        });
        if retry {
            self.pictures.remove(&p.image);
        }
        if !open {
            self.open = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn no_street_photos_on_a_map_of_other_places() {
        let mut p = Photos::default();
        p.add(Source::Panoramax);
        let at = LatLon::from_degrees(0.0, 0.0);
        p.photos = vec![Photo { source: "Panoramax", id: "a".into(), at, ..Default::default() }, Photo { source: "Local", id: "b".into(), at, ..Default::default() }];
        let ctx = egui::Context::default();
        let view = BBox::around([at, LatLon::from_degrees(0.001, 0.001)]);
        // Off the Earth: the street-level ones go, the user's own stay,
        // and it says why once.
        p.tick(&ctx, view, 1.0, false);
        assert_eq!(p.photos.iter().map(|x| x.source).collect::<Vec<_>>(), ["Local"]);
        assert!(p.error.take().is_some_and(|e| e.contains("real places")));
        p.tick(&ctx, view, 1.0, false);
        assert!(p.error.is_none() && p.rx.is_none(), "said once, nothing asked");
    }

    /// Live: `MAPACHE_MAPILLARY_TOKEN=MLY|… cargo test -p mapache-app -- --ignored live_mapillary`.
    #[test]
    fn photo_folders_are_read_in_the_background() {
        let dir = std::env::temp_dir().join(format!("mapache-photos-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("day2")).unwrap();
        // A picture with no GPS position, in a subfolder; not a photo.
        image::DynamicImage::new_rgb8(8, 8).save(dir.join("day2/a.JPG")).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let mut p = Photos::default();
        p.add_folder(&dir, &egui::Context::default(), true);
        // The layer is there at once; the photos come when read.
        assert!(p.visible(Source::Local) && p.local_dirs == [dir.clone()]);
        let t = Instant::now();
        while p.folders_done.is_empty() && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
            p.receive_folders();
        }
        let done = p.folders_done.pop().expect("folder read");
        assert_eq!((done.placed, done.unplaced, done.announce), (0, 1, true));
        // A folder still being read when the layer goes doesn't bring it back.
        p.add_folder(&dir, &egui::Context::default(), false);
        p.remove(Source::Local);
        std::thread::sleep(Duration::from_millis(100));
        p.receive_folders();
        assert!(p.folders_done.is_empty() && p.layers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn live_mapillary() {
        let token = std::env::var("MAPACHE_MAPILLARY_TOKEN").expect("MAPACHE_MAPILLARY_TOKEN");
        // Central Mexico City, about the area asked at street zoom.
        let b = BBox::from_degrees(19.425, -99.145, 19.440, -99.120);
        let (photos, warning) = fetch(b, true, Some((token, Default::default()))).unwrap();
        let mly = photos.iter().filter(|p| p.source == "Mapillary").count();
        eprintln!("{} photos, {mly} from Mapillary, warning {warning:?}", photos.len());
        assert!(mly > 0, "no Mapillary photos; warning {warning:?}");
        // Opening one: its picture URL comes from the API.
        let first = photos.iter().find(|p| p.source == "Mapillary").unwrap();
        let url = mapillary_picture(first.image.strip_prefix("mapillary:").unwrap(), &std::env::var("MAPACHE_MAPILLARY_TOKEN").unwrap()).unwrap();
        assert!(url.starts_with("https://"), "{url}");
    }

    #[test]
    fn parses_both_sources() {
        let pano: Value = serde_json::from_str(r#"{"features":[{"id":"abc","geometry":{"type":"Point","coordinates":[2.35,48.85]},
          "properties":{"view:azimuth":102,"datetime":"2025-07-08T07:49:03+00:00","license":"CC-BY-SA-4.0"},
          "assets":{"sd":{"href":"https://x/sd.jpg"}},"providers":[{"name":"Ana"}]}]}"#).unwrap();
        let p = &parse_panoramax(&pano)[0];
        assert_eq!((p.id.as_str(), p.azimuth, p.date.as_str(), p.author.as_str()), ("abc", Some(102.0), "2025-07-08", "Ana"));
        assert!((p.at.lat() - 48.85).abs() < 1e-9);
    }

    /// A one-point vector tile, encoded by hand, decodes to that point.
    #[test]
    fn reads_vector_tile_points() {
        fn varint(mut v: u64, out: &mut Vec<u8>) {
            loop {
                let b = (v & 0x7f) as u8;
                v >>= 7;
                if v == 0 {
                    out.push(b);
                    return;
                }
                out.push(b | 0x80);
            }
        }
        fn field(n: u64, wire: u64, payload: &[u8], out: &mut Vec<u8>) {
            varint(n << 3 | wire, out);
            if wire == 2 {
                varint(payload.len() as u64, out);
            }
            out.extend_from_slice(payload);
        }
        let packed = |vals: &[u64]| {
            let mut b = Vec::new();
            vals.iter().for_each(|&v| varint(v, &mut b));
            b
        };
        let zz = |v: i64| ((v << 1) ^ (v >> 63)) as u64;
        let mut feature = Vec::new();
        field(2, 2, &packed(&[0, 0, 1, 1]), &mut feature);
        field(4, 2, &packed(&[9, zz(2048), zz(1024)]), &mut feature);
        let (mut v_id, mut v_angle) = (Vec::new(), Vec::new());
        varint(4 << 3, &mut v_id);
        varint(9, &mut v_id);
        field(3, 1, &45.5f64.to_le_bytes(), &mut v_angle);
        let mut layer = Vec::new();
        field(1, 2, b"image", &mut layer);
        field(2, 2, &feature, &mut layer);
        field(3, 2, b"id", &mut layer);
        field(3, 2, b"compass_angle", &mut layer);
        field(4, 2, &v_id, &mut layer);
        field(4, 2, &v_angle, &mut layer);
        let mut tile = Vec::new();
        field(3, 2, &layer, &mut tile);
        let pts = mvt::points(&tile, "image").unwrap();
        assert_eq!(pts.len(), 1);
        assert_eq!((pts[0].x, pts[0].y, pts[0].extent), (2048.0, 1024.0, 4096.0));
        assert_eq!(pts[0].props["id"].to_string(), "9");
        assert_eq!(pts[0].props["compass_angle"].as_f64(), Some(45.5));
        assert!(mvt::points(&tile, "sequence").unwrap().is_empty());
    }
}

