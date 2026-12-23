//! The folder of this run's settings (`ui.json`), for what the UI keeps beside it: Lite's layout
//! and Home's pictures. The desktop app names it at the start; a run without preferences
//! (`VECTORCRAFT_NO_PREFS`), the web and every test name none, and then nothing is read or written.

use std::path::PathBuf;
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Name the folder, once per process (a second call changes nothing).
pub fn set(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// `name` in the folder, when there is one.
pub(crate) fn file(name: &str) -> Option<PathBuf> {
    DIR.get().map(|dir| dir.join(name))
}
