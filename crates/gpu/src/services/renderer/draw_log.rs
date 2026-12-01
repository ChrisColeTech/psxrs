//! A developer's record of each draw as the device is given it (`PSXRS_X6_DRAW_LOG`): where it
//! draws, how, and what each stage binds, so a frame that comes out one colour can be traced
//! to the draws that made it: whether the title drew that colour or a draw was lost.

use super::request::{Bound, DrawRequest, StageRequest};

/// How many leading dwords of a buffer are shown.
const SHOWN_WORDS: usize = 8;

fn words(bytes: &[u8]) -> String {
    let shown = bytes.as_chunks::<4>().0.iter().take(SHOWN_WORDS);
    let floats: Vec<String> = shown
        .map(|word| format!("{}", f32::from_le_bytes(*word)))
        .collect();
    format!("{} bytes [{}]", bytes.len(), floats.join(" "))
}

fn stage(name: &str, stage: &StageRequest) -> String {
    let bound: Vec<String> = stage
        .bound
        .iter()
        .map(|(binding, bound)| match bound {
            Bound::Storage(bytes) => format!("{binding}: buffer {}", words(bytes)),
            Bound::Words(bytes) => format!("{binding}: draw words {}", words(bytes)),
            Bound::Texture(texture) => {
                let texels = texture.bytes.as_chunks::<4>().0;
                let first = texels.first().copied().unwrap_or_default();
                let one = texels.iter().all(|texel| *texel == first);
                let (surface, format) = (&texture.key.surface, texture.key.format);
                let content = if one { "one value" } else { "a picture" };
                format!(
                    "{binding}: texture {}x{} ({format:?}, {} levels, {:?}) from memory, \
                     {content} {first:02x?}",
                    surface.width, surface.height, surface.levels, surface.mode
                )
            }
            Bound::Target(address, texture) => format!(
                "{binding}: render target {address:#x} as {}x{}",
                texture.width, texture.height
            ),
            Bound::Sampler(_) => format!("{binding}: sampler"),
        })
        .collect();
    format!("{name} [{}]", bound.join("; "))
}

/// One line for one draw.
pub(super) fn line(request: &DrawRequest) -> String {
    let color = request
        .color
        .map_or("no colour target".to_owned(), |target| {
            format!(
                "into {:#x} {}x{}",
                target.address, target.width, target.height
            )
        });
    let depth = request.depth.map_or(String::new(), |depth| {
        format!(
            ", depth {:#x} clear {:?} stencil clear {:?}",
            depth.target.address, depth.clear, depth.stencil_clear
        )
    });
    format!(
        "{color}{depth}; {:?} x{} ({} instances); scissor {:?}; blend {:?}; {}; {}",
        request.topology,
        request.count,
        request.instances,
        request.scissor,
        request.blend,
        stage("vertex", &request.vertex),
        stage("pixel", &request.pixel)
    )
}
