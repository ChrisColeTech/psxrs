//! A draw's colour output (`request::ColorSpec`), made from a blend equation.

use super::formats;
use super::request::{ColorSpec, TargetSpec};
use crate::model::Error;
use crate::model::pipeline_state::Blend;

impl ColorSpec {
    /// Export `index` into `target`, blended by `blend`. An equation that is off isn't read:
    /// source times one plus target times zero stands in for it.
    pub fn new(index: u32, target: TargetSpec, mut blend: Blend) -> Result<Self, Error> {
        if !blend.enabled {
            (blend.color, blend.alpha) = ((1, 0, 0), (1, 0, 0));
        }
        let ((source, function, destination), (alpha_source, alpha_function, alpha_target)) =
            (blend.color, blend.alpha);
        Ok(Self {
            index,
            target,
            start: None,
            blend,
            factors: [
                formats::blend_factor(source)?,
                formats::blend_factor(destination)?,
                formats::blend_factor(alpha_source)?,
                formats::blend_factor(alpha_target)?,
            ],
            functions: [
                formats::blend_function(function)?,
                formats::blend_function(alpha_function)?,
            ],
        })
    }
}
