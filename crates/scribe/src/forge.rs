//! Re-export forge types from styrene-forge and provide error conversions.
//!
//! The canonical type definitions live in `styrene_forge`.
//! This module re-exports everything and adds conversion helpers for
//! reqwest and serde_json errors that the concrete clients need.

pub use styrene_forge::*;

/// Convert a reqwest error to a ForgeError.
pub(crate) fn reqwest_err(e: reqwest::Error) -> ForgeError {
    ForgeError::Network(e.to_string())
}

/// Convert a serde_json error to a ForgeError.
#[allow(dead_code)]
pub(crate) fn json_err(e: serde_json::Error) -> ForgeError {
    ForgeError::Api {
        status: 0,
        message: format!("JSON parse error: {e}"),
    }
}
