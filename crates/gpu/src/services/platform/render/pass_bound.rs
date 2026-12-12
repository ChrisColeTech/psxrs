//! What a draw binds that the draw before it in the same open pass may have bound already
//! (FLWIN-REF R7): its pipeline, its scissor and its blend constants. Each is recorded only
//! when it differs from the last draw's in the pass; a new pass starts with nothing bound, so
//! nothing recorded between passes (a layout change, a copy, another pipeline) is relied on.

use ash::vk;
#[cfg(test)]
use ash::vk::Handle;

use super::Pass;

/// The state one draw binds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::services::platform::render) struct Bound {
    pub pipeline: vk::Pipeline,
    /// Offset x and y, width and height.
    pub scissor: (i32, i32, u32, u32),
    /// The blend constants' bits, so equal means bit-equal.
    pub blend: [u32; 4],
}

/// Which of the pipeline, the scissor and the blend constants a draw must record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::services::platform::render) struct Needed {
    pub pipeline: bool,
    pub scissor: bool,
    pub blend: bool,
}

impl Needed {
    const ALL: Self = Self {
        pipeline: true,
        scissor: true,
        blend: true,
    };

    fn against(last: Option<Bound>, now: Bound) -> Self {
        // Another pipeline: its dynamic state is set again too, whatever it was.
        let Some(last) = last.filter(|last| last.pipeline == now.pipeline) else {
            return Self::ALL;
        };
        Self {
            pipeline: last.pipeline != now.pipeline,
            scissor: last.scissor != now.scissor,
            blend: last.blend != now.blend,
        }
    }
}

impl Pass {
    /// What the draw about to be recorded in the open pass must bind, noting what it binds.
    /// With no pass open it binds everything.
    pub fn binding(&mut self, now: Bound) -> Needed {
        let Some(open) = self.0.as_mut() else {
            return Needed::ALL;
        };
        let needed = Needed::against(open.bound, now);
        open.bound = Some(now);
        needed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_differs_from_the_last_draw_in_the_pass_is_bound() {
        let first = Bound {
            pipeline: vk::Pipeline::null(),
            scissor: (0, 0, 8, 8),
            blend: [0; 4],
        };
        assert_eq!(Needed::against(None, first), Needed::ALL);
        assert_eq!(
            Needed::against(Some(first), first),
            Needed {
                pipeline: false,
                scissor: false,
                blend: false
            }
        );
        let moved = Bound {
            scissor: (1, 0, 8, 8),
            ..first
        };
        let needed = Needed::against(Some(first), moved);
        assert!(!needed.pipeline && needed.scissor && !needed.blend);
        let other = Bound {
            pipeline: vk::Pipeline::from_raw(7),
            ..first
        };
        let needed = Needed::against(Some(first), other);
        assert_eq!(needed, Needed::ALL, "another pipeline sets its state again");
        let mut pass = Pass::default();
        assert_eq!(pass.binding(first), Needed::ALL, "no pass open");
    }
}
