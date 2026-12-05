//! What the artwork copies say.

/// The image's path.
pub const ART_MISSING: &str = "the image is not there: {}";
pub const ART_UNREADABLE: &str = "the image could not be copied: {}";
/// The game, cover or background, why.
pub const ART_LEFT: &str = "Artwork of {} ({}) left where it is: {}";
/// The copies made at start: how many images.
pub const ART_ADOPTED: &str = "Artwork: {} images copied into {}";
/// The backup's path.
pub const BACKUP_FAILED: &str =
    "Artwork was not moved into the launcher: the library could not be backed up to {}";
