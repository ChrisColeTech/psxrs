//! Shell eligibility before reading the programs. Preserve the order of refusals:
//! no target skips even with no viewport, but a bad raster precedes an empty scissor.
use super::super::targets::{Targets, targets};
use super::{Error, Outcome, Registers, pipeline_state, refuse};

pub(super) struct Area {
    pub targets: Targets,
    pub viewport: pipeline_state::Viewport,
    pub raster: pipeline_state::Raster,
    pub scissor: pipeline_state::Scissor,
}

pub(super) fn select(registers: &Registers, skip: &mut Outcome) -> Result<Option<Area>, Error> {
    let Some(targets) = targets(registers)? else {
        *skip = Outcome::NoTarget;
        return Ok(None);
    };
    let Some(viewport) = pipeline_state::viewport(registers) else {
        return refuse("a draw before any viewport was set");
    };
    let raster = pipeline_state::raster(registers);
    if raster.polygon_mode != 2 {
        return refuse(format!("polygon mode {} (not filled)", raster.polygon_mode));
    }
    let mut scissor = pipeline_state::scissor(registers);
    let (right, bottom) = (scissor.right, scissor.bottom);
    scissor.right = right.min(targets.extent.width as i32);
    scissor.bottom = bottom.min(targets.extent.height as i32);
    if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
        *skip = if right <= scissor.left || bottom <= scissor.top {
            Outcome::EmptyBefore
        } else {
            Outcome::EmptyClamp
        };
        return Ok(None);
    }
    Ok(Some(Area {
        targets,
        viewport,
        raster,
        scissor,
    }))
}
