//! The resources a draw works out from the program's values (`resource_codec.rs`): built V#s,
//! S#s and T#s and the bindless tables, taken apart whole.

use shader::{
    BuiltImageResource, BuiltResource, TableImageResource, TableSamplerResource, ValueId,
};

use super::resource_codec::{Read, put_shape, put_values, take_shape, take_values};
use crate::model::words::{WordReader, WordWriter};

fn value(input: &mut WordReader) -> Read<ValueId> {
    Ok(ValueId(input.word()?))
}

pub(super) fn put_built(out: &mut WordWriter, it: &BuiltResource) {
    let BuiltResource {
        value,
        sampler,
        descriptor,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    out.flag(*sampler);
    put_values(out, descriptor);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_built(input: &mut WordReader) -> Read<BuiltResource> {
    Ok(BuiltResource {
        value: value(input)?,
        sampler: input.flag()?,
        descriptor: take_values(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_built_image(out: &mut WordWriter, it: &BuiltImageResource) {
    let BuiltImageResource {
        value,
        descriptor,
        shape,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_values(out, descriptor);
    put_shape(out, *shape);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_built_image(input: &mut WordReader) -> Read<BuiltImageResource> {
    Ok(BuiltImageResource {
        value: value(input)?,
        descriptor: take_values(input)?,
        shape: take_shape(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_table_image(out: &mut WordWriter, it: &TableImageResource) {
    let TableImageResource {
        value,
        table,
        shape,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_values(out, table);
    put_shape(out, *shape);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_table_image(input: &mut WordReader) -> Read<TableImageResource> {
    Ok(TableImageResource {
        value: value(input)?,
        table: take_values(input)?,
        shape: take_shape(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}

pub(super) fn put_table_sampler(out: &mut WordWriter, it: &TableSamplerResource) {
    let TableSamplerResource {
        value,
        table,
        descriptor_set,
        binding,
    } = it;
    out.word(value.0);
    put_values(out, table);
    out.word(*descriptor_set);
    out.word(*binding);
}

pub(super) fn take_table_sampler(input: &mut WordReader) -> Read<TableSamplerResource> {
    Ok(TableSamplerResource {
        value: value(input)?,
        table: take_values(input)?,
        descriptor_set: input.word()?,
        binding: input.word()?,
    })
}
