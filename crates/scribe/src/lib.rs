pub mod auth;
pub mod clients;
pub mod credential;
pub mod engagement;
pub mod forge;
pub mod mirror;
pub mod runtime;
pub mod store;
pub mod sync;

// Codex vault integration — only compiled with the "codex" feature.
// Without this, scribe operates as a pure forge tool (issue listing,
// sync state in SQLite, auth, credential helper) without writing
// task markdown files.
#[cfg(feature = "codex")]
pub mod codex_bridge;
#[cfg(feature = "codex")]
pub mod mapper;
