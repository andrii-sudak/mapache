//! Scripted runs for testing the UI without a human:
//!
//!   MAPACHE_ACTIONS='[{"action": "...", "params": {...}}]'  run after start
//!   MAPACHE_ACTIONS_LATER='[...]'                            run 10 frames after those
//!                                                            (edits on a layer already drawn)
//!   MAPACHE_VIEW='lat,lon,meters_per_point'                  set the view
//!   MAPACHE_HOVER_TOOL=orthogonalize                         force a tool preview
//!   MAPACHE_PALETTE='orto'                                   open the palette
//!   MAPACHE_RADIAL='x,y'                                     open the radial menu (once something is selected)
//!   MAPACHE_LANE_PICK='w12:forward:0'                        pick a lane (lanes module)
//!   MAPACHE_HOURS_PICK=31                                    pick days (hours module; bits, Monday first)
//!   MAPACHE_CHANGE_HOVER=w12                                 point at a change's row (its before/after)
//!   MAPACHE_TAB=issues                                       open a left-panel tab
//!                                                            (or review, settings:keyboard…;
//!                                                            query, with MAPACHE_QUERY typed in it and
//!                                                            MAPACHE_QUERY_ERROR as Overpass's refusal)
//!   MAPACHE_SCREENSHOT=/path/shot.png                        save a screenshot and quit
//!   MAPACHE_SHOT_FRAMES=60                                   frames to wait before it
//!   MAPACHE_RATING=oswm:wheelchair                           the map coloured by a pack's profile
//!   MAPACHE_ANALYSIS=1 MAPACHE_ANALYSIS_MAP=incomplete       the Analysis tab measures once, its grid on the map
//!   MAPACHE_DEBUG_MENU=1                                     print each command of the macOS menu
//!                                                            (sent, run, and what might stop it) and
//!                                                            each item greyed out or back
//!   MAPACHE_SHOTS=/path/list.txt                             a screenshot of each view
//!                                                            (lines `lat,lon,m_per_pt /out.png`),
//!                                                            each once lanes are drawn; then quit

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui;
use mapache_editor::ActionCall;

/// Whether to print what happens to the macOS menu's commands
/// (`MAPACHE_DEBUG_MENU=1`), to find why one seems to do nothing.
pub fn menu_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("MAPACHE_DEBUG_MENU").is_some_and(|v| !v.is_empty()))
}

/// `N` numbers written "a,b,c" (a test hook's value); None when there
/// aren't exactly `N` or one doesn't read (never a shorter list).
pub fn numbers<T: std::str::FromStr + Copy + Default, const N: usize>(s: &str) -> Option<[T; N]> {
    let mut out = [T::default(); N];
    let mut parts = s.split(',');
    for x in out.iter_mut() {
        *x = parts.next()?.trim().parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

pub struct Debug {
    pub screenshot: Option<PathBuf>,
    pub actions: Vec<ActionCall>,
    /// MAPACHE_ACTIONS_LATER: run once the map has drawn a few frames.
    later: Vec<ActionCall>,
    setup_frame: u32,
    pub view: Option<(f64, f64, f64)>,
    pub hover_tool: Option<String>,
    /// MAPACHE_CHANGE_HOVER: a changed object, as if its row were pointed at.
    pub change_hover: Option<String>,
    pub palette: Option<String>,
    pub radial: Option<egui::Pos2>,
    /// MAPACHE_LANE_PICK: a road, a direction and a lane index.
    pub lane_pick: Option<(String, String, usize)>,
    /// MAPACHE_MEMBERS_PICK: rows picked in the selected relation's
    /// members list (`2,5,6`).
    pub members_pick: Option<Vec<usize>>,
    /// MAPACHE_MEMBERS_MODE=1: the selected relation's members edited on
    /// the map (its mode on).
    pub members_mode: bool,
    /// Index into the imagery offered (`Imagery::offered`).
    pub imagery: Option<usize>,
    /// MAPACHE_IMAGERY_ID's source was asked for (once, even when it
    /// needs a key or a lookup).
    pub imagery_added: bool,
    /// MAPACHE_TAB=imagery-offsets, waiting for a photo layer.
    pub offsets_pending: bool,
    /// MAPACHE_AREA="min_lat,min_lon,max_lat,max_lon": a pending download area.
    pub area: Option<[f64; 4]>,
    /// MAPACHE_TAB: "layers", "issues" or "history".
    pub tab: Option<String>,
    /// MAPACHE_SHOTS: views and where each goes; which one, frames on it,
    /// and whether its picture was asked for and saved.
    pub shots: Vec<((f64, f64, f64), PathBuf)>,
    shot_at: usize,
    shot_frames: u32,
    shot_asked: bool,
    shot_saved: Arc<AtomicBool>,
    frame: u32,
    setup_done: bool,
    requested: bool,
}

impl Debug {
    pub fn from_env() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Debug {
            offsets_pending: false,
            screenshot: var("MAPACHE_SCREENSHOT").map(PathBuf::from),
            actions: var("MAPACHE_ACTIONS")
                .map(|s| serde_json::from_str(&s).expect("MAPACHE_ACTIONS must be a JSON list of actions"))
                .unwrap_or_default(),
            later: var("MAPACHE_ACTIONS_LATER")
                .map(|s| serde_json::from_str(&s).expect("MAPACHE_ACTIONS_LATER must be a JSON list of actions"))
                .unwrap_or_default(),
            setup_frame: 0,
            view: var("MAPACHE_VIEW").and_then(|s| numbers(&s)).map(|[a, b, c]| (a, b, c)),
            hover_tool: var("MAPACHE_HOVER_TOOL"),
            change_hover: var("MAPACHE_CHANGE_HOVER"),
            palette: var("MAPACHE_PALETTE"),
            radial: var("MAPACHE_RADIAL").and_then(|s| numbers(&s)).map(|[x, y]| egui::pos2(x, y)),
            members_mode: var("MAPACHE_MEMBERS_MODE").is_some(),
            members_pick: var("MAPACHE_MEMBERS_PICK").map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()),
            lane_pick: var("MAPACHE_LANE_PICK").and_then(|s| {
                let v: Vec<&str> = s.split(':').collect();
                Some((v.first()?.to_string(), v.get(1)?.to_string(), v.get(2)?.parse().ok()?))
            }),
            imagery: var("MAPACHE_IMAGERY").and_then(|s| s.parse().ok()),
            imagery_added: false,
            area: var("MAPACHE_AREA").and_then(|s| numbers(&s)),
            tab: var("MAPACHE_TAB"),
            shots: var("MAPACHE_SHOTS")
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|t| {
                    t.lines()
                        .filter_map(|l| {
                            let (v, out) = l.trim().split_once(' ')?;
                            let [a, b, c] = numbers(v)?;
                            Some(((a, b, c), PathBuf::from(out.trim())))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            shot_at: 0,
            shot_frames: 0,
            shot_asked: false,
            shot_saved: Arc::new(AtomicBool::new(false)),
            frame: 0,
            setup_done: false,
            requested: false,
        }
    }

    /// Frame counter; returns true on the frame where setup should run.
    /// Frame counter; true once, on the first frame after files finished
    /// loading (`busy` false), when the scripted setup should run.
    pub fn tick(&mut self, busy: bool) -> bool {
        self.frame += 1;
        if !self.setup_done && !busy && self.frame >= 3 {
            self.setup_done = true;
            self.setup_frame = self.frame;
            return true;
        }
        false
    }

    /// MAPACHE_ACTIONS_LATER, on the tenth frame after the setup.
    pub fn later(&mut self) -> Vec<ActionCall> {
        if self.setup_done && !self.later.is_empty() && self.frame >= self.setup_frame + 10 {
            return std::mem::take(&mut self.later);
        }
        Vec::new()
    }

    /// Imagery needs time to download tiles before the shot; windows and
    /// popups fade in (MAPACHE_SHOT_FRAMES overrides the wait).
    fn wait_frames(&self) -> u32 {
        if let Some(n) = std::env::var("MAPACHE_SHOT_FRAMES").ok().and_then(|v| v.parse().ok()) {
            return n;
        }
        if self.imagery.is_some() { 240 } else { 12 }
    }

    /// MAPACHE_SHOTS, once set up: the view to go to now, if one. Each
    /// view waits until nothing is `busy` (and a few frames), is saved, then
    /// the next; after the last, quit.
    /// (Each picture: a square of up to 800 pixels round the middle of
    /// `map`, in points.)
    pub fn next_shot(&mut self, ctx: &egui::Context, busy: bool, map: egui::Rect) -> Option<(f64, f64, f64)> {
        if self.shots.is_empty() || !self.setup_done {
            return None;
        }
        ctx.request_repaint();
        if self.shot_asked {
            if !self.shot_saved.swap(false, Ordering::SeqCst) {
                return None;
            }
            self.shot_asked = false;
            self.shot_at += 1;
            self.shot_frames = 0;
        }
        if self.shot_at >= self.shots.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return None;
        }
        self.shot_frames += 1;
        if self.shot_frames == 1 {
            return Some(self.shots[self.shot_at].0);
        }
        if busy || self.shot_frames < 6 {
            return None;
        }
        self.shot_asked = true;
        let path = self.shots[self.shot_at].1.clone();
        let saved = self.shot_saved.clone();
        let ppp = ctx.pixels_per_point();
        let (cx, cy) = (map.center().x * ppp, map.center().y * ppp);
        let side = (map.width().min(map.height()) * ppp).min(800.0);
        let cb = egui::ScreenshotCallback::new(move |img| {
            let [w, h] = img.size;
            let x0 = ((cx - side / 2.0).max(0.0) as usize).min(w.saturating_sub(1));
            let y0 = ((cy - side / 2.0).max(0.0) as usize).min(h.saturating_sub(1));
            let (cw, ch) = ((side as usize).min(w - x0), (side as usize).min(h - y0));
            let bytes: Vec<u8> = (y0..y0 + ch).flat_map(|y| img.pixels[y * w + x0..y * w + x0 + cw].iter().flat_map(|c| c.to_array())).collect();
            if let Err(e) = crate::pictures::write_png(&path, cw as u32, ch as u32, &bytes) {
                eprintln!("{e}");
            }
            saved.store(true, Ordering::SeqCst);
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
        None
    }

    /// `busy`: still loading; with MAPACHE_SHOT_WHEN_READY the shot waits.
    pub fn maybe_screenshot(&mut self, ctx: &egui::Context, busy: bool) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        if busy && std::env::var_os("MAPACHE_SHOT_WHEN_READY").is_some() {
            self.frame = 0;
            return;
        }
        if self.requested || self.frame < self.wait_frames() {
            return;
        }
        self.requested = true;
        let ctx2 = ctx.clone();
        if std::env::var_os("MAPACHE_TIMING").is_some() {
            eprintln!("  screenshot requested");
        }
        let cb = egui::ScreenshotCallback::new(move |img| {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            crate::pictures::write_png(&path, w as u32, h as u32, &bytes).expect("screenshot written");
            eprintln!("screenshot saved to {}", path.display());
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx2.request_repaint();
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
    }
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn numbers_whole_or_none() {
        assert_eq!(numbers::<f64, 3>("1, 2.5,3"), Some([1.0, 2.5, 3.0]));
        assert_eq!(numbers::<f64, 3>("1,x,2,3"), None, "a bad one isn't skipped");
        assert_eq!(numbers::<f64, 3>("1,2"), None);
        assert_eq!(numbers::<f64, 2>("1,2,3"), None);
    }
}
