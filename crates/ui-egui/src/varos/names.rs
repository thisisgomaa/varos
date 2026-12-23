//! Product identity shared with the desktop profile and Windows resource build.

// This file is also included directly by the native profile and the resource build.
pub(crate) const LITE_ENABLED: bool = !cfg!(test);

/// Display name (crate names, commands and document extensions stay upstream-compatible).
pub const APP_NAME: &str = "Varos";
/// Native per-user settings folder.
pub const DATA_DIR_NAME: &str = "Varos";
/// XDG per-user settings folder.
pub const DATA_DIR_LOWER: &str = "varos";
/// Native portable settings folder; legacy marker filenames remain compatible.
pub const PORTABLE_DATA_DIR: &str = "VarosData";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_product_and_its_folders_are_named_varos() {
        assert_eq!((APP_NAME, DATA_DIR_NAME), ("Varos", "Varos"));
        assert_eq!((DATA_DIR_LOWER, PORTABLE_DATA_DIR), ("varos", "VarosData"));
    }
}
