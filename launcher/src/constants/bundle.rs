//! The minimal `.app` bundle the launcher wraps a game's player in (docs/13 §8, D-M2): its directory
//! names, its `Info.plist` keys and values, and where the symlinks point.

/// The bundle's suffix and its directory layout.
pub const APP_SUFFIX: &str = ".app";
pub const CONTENTS: &str = "Contents";
pub const MACOS: &str = "MacOS";
pub const INFO_PLIST: &str = "Info.plist";

/// The `Info.plist` keys and the values the minimal bundle carries.
pub const KEY_EXECUTABLE: &str = "CFBundleExecutable";
pub const KEY_IDENTIFIER: &str = "CFBundleIdentifier";
pub const KEY_NAME: &str = "CFBundleName";
pub const KEY_PACKAGE: &str = "CFBundlePackageType";
pub const KEY_VERSION: &str = "CFBundleInfoDictionaryVersion";
pub const KEY_MIN_SYSTEM: &str = "LSMinimumSystemVersion";
pub const KEY_RETINA: &str = "NSHighResolutionCapable";
pub const IDENTIFIER_PREFIX: &str = "com.psxrs";
pub const PACKAGE_TYPE: &str = "APPL";
pub const INFO_VERSION: &str = "6.0";
/// The macOS floor (D-M5, docs/13 §0.3), as `MACOSX_DEPLOYMENT_TARGET` in `.cargo/config.toml`.
pub const MIN_SYSTEM: &str = "14.4";

/// Symlinks in `Contents/MacOS/` point up three levels, to the build folder that holds the player,
/// its package and its `.host` folder.
pub const RELATIVE: &str = "../../..";
