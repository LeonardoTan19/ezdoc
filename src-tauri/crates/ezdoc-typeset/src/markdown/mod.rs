//! Converts Markdown to Typst source via parse, event rewrite and a hand-written emitter.

pub mod emit;
pub mod events;
pub mod rewrite;
pub mod sugar;

// Keeps the crate-internal surface unchanged.
pub use emit::EmitError;
