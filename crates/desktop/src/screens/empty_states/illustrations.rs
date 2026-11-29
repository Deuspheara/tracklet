//! Own 64 px line illustrations used by empty states.
//!
//! Owns: the `Art` enum and the asset name of each illustration.
//! Entry points: `Art::asset`.
//! Depends on: `assets/icons/tracklet/empty-*.svg`.

/// Own 64 px line illustrations (`assets/icons/tracklet/empty-*.svg`, Lucide-style 1.5 strokes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // Tag / Person / Column are for the settings searches and capture states
pub(crate) enum Art {
    Issues,
    Filter,
    Inbox,
    Target,
    Box,
    Cycle,
    Search,
    Tag,
    Person,
    CloudOff,
    Alert,
    Column,
}

impl Art {
    /// Embedded asset name (without extension).
    pub(crate) fn asset(self) -> &'static str {
        match self {
            Art::Issues => "empty-issues",
            Art::Filter => "empty-filter",
            Art::Inbox => "empty-inbox",
            Art::Target => "empty-target",
            Art::Box => "empty-box",
            Art::Cycle => "empty-cycle",
            Art::Search => "empty-search",
            Art::Tag => "empty-tag",
            Art::Person => "empty-person",
            Art::CloudOff => "empty-cloud-off",
            Art::Alert => "empty-alert",
            Art::Column => "empty-column",
        }
    }
}
