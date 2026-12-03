//! Tips the start window shows, one each time the app opens. Keys are
//! placeholders, filled as the app shows keys ({shift}, {alt}) or as the
//! keymap has a command's ({palette}, {undo}, {review}).

use crate::i18n::trf;

/// Every tip, in the order they come.
pub const TIPS: &[&str] = &[
    "Right-click anything on the map for the radial menu, with the tools that fit it around the pointer.",
    "{palette} opens the command palette, with every command, preset and tag by name. Type a place to go there.",
    "Double-click on empty map to start drawing a way. {shift} keeps its angles in 15° steps, and typing a number sets the next segment's length in metres.",
    "While drawing a way, F follows the way the last two nodes are on, one node per press.",
    "Point at a tool in the column or the radial menu to see what it would do, on the map, before running it.",
    "After a tool that takes values (Rotate, Scale, Parallel way…), change them in the card that opens beside the tools to do it again with the new ones.",
    "{alt} + drag on empty map selects with a lasso; {shift} + drag adds a box to the selection.",
    "Rather move the map by dragging it, as in iD? Settings > Keyboard and mouse > Mouse and trackpad.",
    "Coming from JOSM? Settings > Keyboard and mouse > Shortcuts like JOSM gives its keys to the commands both editors have.",
    "Download with a Query (File menu) takes a search like amenity=cafe or Overpass QL, and Count says how much it would bring first.",
    "Settings > Services > Overpass picks the Overpass server; Test the instances shows which answers fastest.",
    "Update Data (File menu) downloads a layer's areas and queries again, to bring in what others changed meanwhile.",
    "A session (File > Save Session…) keeps every layer with its edits, the imagery and the view in one file.",
    "Review & Upload Changes ({review}) shows each change before it goes, and what the validator found.",
    "Drag a node onto another to merge them, or onto a way to join it there; {alt} places it freely and {shift} slides it along its way.",
    "Drag the dot in the middle of a selected way's segment to add a node there.",
    "Show Only the Selection (View menu) hides everything else, to work on a crowded spot.",
    "The Issues tab of the left panel lists what the validator found; click one to go to it.",
    "Modules add tools for buildings, lanes, sidewalks, turn restrictions, public transport and more. Find them in Settings > Modules.",
    "With the 3D view or Buildings module on, the box in the top bar shows the area around the selection in 3D, buildings with their heights and roofs.",
    "Z, then drag a rectangle, zooms to it; F frames the selection and Home all the data.",
    "{undo} undoes the last step; the History tab of the left panel goes back to any step of this session.",
    "{copy} on the map copies objects; {paste} pastes them at the pointer and {paste_in_place} where they were.",
    "mapache-cli, in every package, runs Mapache's actions from scripts and AI agents (Automation menu).",
    "Mirror horizontally and Mirror vertically flip the selection around its middle, each with its own button.",
];

/// Tip `i` (any number: they go round), translated, its keys filled in.
pub fn tip(i: usize) -> String {
    let shown = |id: &str, fallback: &str| crate::keymap::shown(id, fallback);
    let key = crate::icons::shortcut;
    trf(
        TIPS[i % TIPS.len()],
        &[
            ("shift", &key("Shift")),
            ("alt", &key("Alt")),
            ("copy", &key("Cmd+C")),
            ("paste", &key("Cmd+V")),
            ("paste_in_place", &key("Cmd+Alt+V")),
            ("palette", &shown("ui.palette", "Cmd+K")),
            ("undo", &shown("edit.undo", "Cmd+Z")),
            ("review", &shown("app.review", "Cmd+Shift+U")),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tip_has_its_keys_filled_in() {
        for i in 0..TIPS.len() {
            let t = tip(i);
            assert!(!t.contains('{'), "{t}");
        }
        assert_eq!(tip(TIPS.len()), tip(0), "they go round");
    }
}
