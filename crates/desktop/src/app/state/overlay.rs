//! Which overlay is open.
//! Owns: plain data types (no rendering).

#[derive(Clone, Copy, PartialEq)]
pub enum Overlay {
    None,
    Palette,
    Create,
    Picker,
    /// The CSV import dialog (`Tracklet::import`).
    Import,
}
