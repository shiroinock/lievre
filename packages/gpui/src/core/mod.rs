//! The renderer-free core, like @lievre/tui's src/core: colors, contrast, line boxes, themes
//! and the Japanese line-break rules. Nothing here imports gpui, so the same answers can be
//! checked in `cargo test` and reused by another renderer.
pub mod code;
pub mod color;
pub mod composer;
pub mod diff;
pub(crate) mod diff_blocks;
pub mod kinsoku;
pub mod line;
pub(crate) mod markdown;
pub(crate) mod plain_text;
pub mod prose;
pub mod rules;
pub mod schemes;
pub mod syntax;
pub mod table;
pub mod textarea;
pub mod theme;
pub mod thread;
pub mod tracking;
