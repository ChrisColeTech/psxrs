//! The whole key (`pipeline_codec.rs` has its parts), after the order it was first seen in.

use super::*;

/// The record's payload: `order`, then every field. `name` keeps a module's words and gives
/// the name the key holds for them.
pub(in super::super) fn encode(
    order: u64,
    key: &PipelineKey,
    name: &mut dyn FnMut(&[u32]) -> [u8; 32],
) -> Vec<u8> {
    let PipelineKey {
        vertex,
        mesh,
        geometry,
        pixel,
        tables,
        streams,
        topology,
        viewport,
        raster,
        depth_test,
        stencil,
        colors,
        depth,
        has_stencil,
        feedback,
    } = key;
    let mut out = WordWriter::default();
    out.wide(order);
    put_module(&mut out, &vertex.0, name);
    put_bindings(&mut out, &vertex.1);
    out.flag(*mesh);
    out.flag(geometry.is_some());
    if let Some(geometry) = geometry {
        put_module(&mut out, geometry, name);
    }
    out.flag(pixel.is_some());
    if let Some((words, bindings)) = pixel {
        put_module(&mut out, words, name);
        put_bindings(&mut out, bindings);
    }
    out.count(tables.len());
    tables.iter().for_each(|it| put_table(&mut out, it));
    out.count(streams.len());
    streams.iter().for_each(|it| put_stream(&mut out, it));
    put_raw(&mut out, topology.as_raw());
    viewport.iter().for_each(|it| out.word(*it));
    put_raster(&mut out, raster);
    let (test, write, compare) = depth_test;
    [*test, *write].into_iter().for_each(|it| out.flag(it));
    out.word(*compare);
    out.flag(stencil.is_some());
    if let Some(faces) = stencil {
        faces.iter().for_each(|it| put_face(&mut out, it));
    }
    out.count(colors.len());
    colors.iter().for_each(|it| put_color(&mut out, it));
    out.optional(depth.map(|it| it.as_raw() as u32));
    out.flag(*has_stencil);
    [feedback.0, feedback.1]
        .into_iter()
        .for_each(|it| out.flag(it));
    out.into_bytes()
}

fn list<T>(input: &mut WordReader, take: fn(&mut WordReader) -> Read<T>) -> Read<Vec<T>> {
    let count = input.count()?;
    (0..count).map(|_| take(input)).collect()
}

/// The order and the key; `load` gives a module's words by its name.
pub(in super::super) fn decode(
    bytes: &[u8],
    load: &mut dyn FnMut([u8; 32]) -> Read<Shared<u32>>,
) -> Read<(u64, PipelineKey)> {
    let mut input = WordReader::new(bytes)?;
    let order = input.wide()?;
    let vertex = (take_module(&mut input, load)?, take_bindings(&mut input)?);
    let mesh = input.flag()?;
    let geometry = match input.flag()? {
        true => Some(take_module(&mut input, load)?),
        false => None,
    };
    let pixel = match input.flag()? {
        true => Some((take_module(&mut input, load)?, take_bindings(&mut input)?)),
        false => None,
    };
    let tables = list(&mut input, take_table)?;
    let streams = list(&mut input, take_stream)?;
    let topology = vk::PrimitiveTopology::from_raw(take_raw(&mut input)?);
    let mut viewport = [0; 6];
    for word in &mut viewport {
        *word = input.word()?;
    }
    let raster = take_raster(&mut input)?;
    let depth_test = (input.flag()?, input.flag()?, input.word()?);
    let stencil = match input.flag()? {
        true => Some([take_face(&mut input)?, take_face(&mut input)?]),
        false => None,
    };
    let colors = list(&mut input, take_color)?;
    let depth = input.optional()?.map(|it| vk::Format::from_raw(it as i32));
    let has_stencil = input.flag()?;
    let feedback = (input.flag()?, input.flag()?);
    input.finish()?;
    let key = PipelineKey {
        vertex,
        mesh,
        geometry,
        pixel,
        tables,
        streams,
        topology,
        viewport,
        raster,
        depth_test,
        stencil,
        colors,
        depth,
        has_stencil,
        feedback,
    };
    Ok((order, key))
}
