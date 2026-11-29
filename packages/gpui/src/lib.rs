//! lievre on GPUI: the tokens, a renderer-free core and the components. See README.md.
//!
//! - [`tokens`]: written from `@lievre/tokens` by `scripts/gen-tokens.mjs` (never by hand).
//! - [`core`]: colors, contrast, line boxes, themes, line-break rules and the diff shape. No gpui.
//! - [`ui`]: the theme as a gpui global, the fonts and the components.
//!
//! Built on gpui alone (no gpui-kit, no gpui-component).
pub mod core;
#[rustfmt::skip] // written by scripts/gen-tokens.mjs
pub mod tokens;
pub mod ui;
