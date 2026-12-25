//! Metadata shared by the released native executables.
//! The updater verifies release archives against lowercase SHA-256 digests.

#[cfg(feature = "update")]
pub mod update;

use serde_json::{Value, json};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn metadata(binary: &str) -> Value {
    let tag = option_env!("E6PAINT_RELEASE_TAG").filter(|tag| !tag.is_empty());
    json!({
        "binary": binary,
        "version": VERSION,
        "revision": option_env!("E6PAINT_RELEASE_REVISION").filter(|value| !value.is_empty()),
        "tag": tag,
        "release_url": tag.map(|tag| format!("{}/releases/tag/{tag}", env!("CARGO_PKG_REPOSITORY"))),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}
