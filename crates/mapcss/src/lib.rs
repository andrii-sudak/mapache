pub mod eval;
pub mod matching;
pub mod select;
pub mod text;

pub use matching::is_area_relation;
pub use select::{parse_cond, parse_selector, Cond, Kind, Link, NumOp, Options, Selector};
pub use text::{blocks, declarations, split_at, split_selectors, strip_comments, unquote, Block};
