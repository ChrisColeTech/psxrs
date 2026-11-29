//! Portable native-probe report types.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsupportedPlatform {
    pub operation: &'static str,
    pub platform: &'static str,
}
