//! MapCSS as JOSM reads it, the part map styles (`render::mapcss`) and
//! validator rules (`validator::mapcss`) share (ADR 0022): the text
//! (`text`: comments, blocks, selector lists, declarations, quotes),
//! selectors and their conditions (`select`: `Selector`, `Cond`, `Link`,
//! `Kind`, `parse_selector`), and whether an object matches one
//! (`matching`: `Selector::matches`, `Cond::holds`), and expressions
//! (`eval`: a style's `eval(…)`, a rule's `fixAdd: concat(…)`). What a
//! block *does* (draw, warn, fix) stays with its reader.

pub mod eval;
pub mod matching;
pub mod select;
pub mod text;

pub use matching::is_area_relation;
pub use select::{parse_cond, parse_selector, Cond, Kind, Link, NumOp, Options, Selector};
pub use text::{blocks, declarations, split_at, split_selectors, strip_comments, unquote, Block};
