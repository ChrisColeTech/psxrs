//! The two specialization checks on either side of lane_inputs.

use os::GuestAccess;
use shader::{BoundMemory, DispatchInputs};

use super::super::compute_lane_for::{degamma, image_tables, untyped_formats};
use super::super::compute_lane_images::texel_numbers;
use super::super::compute_store_orders::lane_orders;
use super::{LaneFor, LaneModule, LaneRun, RenderDevice};
use crate::model::Error;
use crate::services::measured::dispatch_cost::resolve::{self, Step};

/// Resolve the descriptors that must agree before `lane_inputs` checks the module.
pub(in super::super) fn descriptors(
    run: &LaneRun<'_, impl LaneModule>,
    guest: &dyn GuestAccess,
    read: &mut dyn FnMut(u64) -> Option<u32>,
    probe: &mut resolve::Lane,
) -> Result<(Vec<BoundMemory>, Option<LaneFor>), String> {
    let module = run.module.shader();
    let formats = untyped_formats(module, run.user, guest)?;
    // Specialize planning images for the T#s before checking texel numbers.
    let tables = Some(image_tables(module, run.user, guest)?);
    let reason = |e: shader::Error| e.to_string();
    probe.next(Step::Stores);
    let stores = module.store_formats(run.user, read).map_err(reason)?;
    probe.next(Step::Buffers);
    let bindings = module.buffer_memory(run.user, read).map_err(reason)?;
    probe.next(Step::Lengths);
    let lengths = run.module.known_dwords(&bindings);
    let held = run.compiled;
    let compiled = (&held.formats, &held.tables, &held.stores, &held.lengths);
    let again = ((&formats, &tables, &stores, &lengths) != compiled).then(|| LaneFor {
        formats,
        tables,
        stores,
        lengths,
        ..held.clone()
    });
    Ok((bindings, again))
}

pub(in super::super) fn image_variant(
    run: &LaneRun<'_, impl LaneModule>,
    inputs: &DispatchInputs<'_>,
    device: Option<&RenderDevice>,
) -> Result<Option<LaneFor>, Error> {
    let module = run.module.shader();
    let held = run.compiled;
    let numbers = texel_numbers(module, inputs);
    let orders = lane_orders(module, inputs, device)?;
    let degamma = degamma(inputs);
    if (&numbers, &orders, &degamma) != (&held.numbers, &held.orders, &held.degamma) {
        return Ok(Some(LaneFor {
            numbers,
            orders,
            degamma,
            ..held.clone()
        }));
    }
    Ok(None)
}
