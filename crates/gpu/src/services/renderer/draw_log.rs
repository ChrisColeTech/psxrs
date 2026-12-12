//! A developer's record of each draw as the device is given it (`PSXRS_X6_DRAW_LOG`): where it
//! draws, how, and what each stage binds, so a frame that comes out one colour can be traced
//! to the draws that made it: whether the title drew that colour or a draw was lost.

use std::sync::OnceLock;

use super::request::{Bound, DrawRequest, StageRequest, VertexStream};
use crate::constants::DRAW_LOG_ENV;

/// How many leading dwords of a buffer are shown: a small one, with its matrices, is whole.
const SHOWN_WORDS: usize = 64;
/// How many leading vertices of a stream and indices are shown: a quad's corners.
const SHOWN_VERTICES: usize = 6;
/// How many dwords of each vertex are shown: no attribute has more.
const VERTEX_WORDS: usize = 4;

fn floats(bytes: &[u8], count: usize) -> String {
    let shown = bytes.as_chunks::<4>().0.iter().take(count);
    let floats: Vec<String> = shown
        .map(|word| format!("{}", f32::from_le_bytes(*word)))
        .collect();
    floats.join(" ")
}

fn words(bytes: &[u8]) -> String {
    format!("{} bytes [{}]", bytes.len(), floats(bytes, SHOWN_WORDS))
}

/// A stream's layout and its first vertices, each from its attribute's place, as floats.
fn vertices(stream: &VertexStream) -> String {
    let starts = (0..SHOWN_VERTICES).map(|vertex| vertex * stream.stride as usize);
    let shown: Vec<String> = starts
        .filter_map(|start| stream.bytes.get(start + stream.offset as usize..))
        .filter(|bytes| !bytes.is_empty())
        .map(|bytes| format!("({})", floats(bytes, VERTEX_WORDS)))
        .collect();
    format!(
        "{}: {:?} stride {} offset {} {}",
        stream.location,
        stream.format,
        stream.stride,
        stream.offset,
        shown.join(" ")
    )
}

fn indices(request: &DrawRequest) -> String {
    let Some((bytes, width)) = &request.indices else {
        return "none".to_owned();
    };
    let shown: Vec<u32> = match *width {
        ash::vk::IndexType::UINT32 => {
            let words = bytes.as_chunks::<4>().0.iter();
            words.map(|word| u32::from_le_bytes(*word)).collect()
        }
        _ => {
            let words = bytes.as_chunks::<2>().0.iter();
            words.map(|word| u16::from_le_bytes(*word).into()).collect()
        }
    };
    format!("{:?}", &shown[..shown.len().min(SHOWN_VERTICES)])
}

fn stage(name: &str, stage: &StageRequest) -> String {
    let bound: Vec<String> = stage
        .bound
        .iter()
        .map(|(binding, bound)| match bound {
            Bound::Storage(bytes) => format!("{binding}: buffer {}", words(bytes)),
            Bound::Guest(range) => {
                let (base, offset, bytes) = (range.base, range.offset, range.bytes);
                format!("{binding}: guest buffer {bytes:#x} bytes at {base:#x}+{offset:#x}")
            }
            Bound::Words(bytes) => format!("{binding}: draw words {}", words(bytes)),
            Bound::Texture(texture) => {
                let texels = texture.bytes.bytes().as_chunks::<4>().0;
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
            Bound::Attachment(address) => {
                format!("{binding}: render target {address:#x} as its attachment")
            }
            Bound::Target(address, texture) => format!(
                "{binding}: render target {address:#x} as {}x{}",
                texture.width, texture.height
            ),
            Bound::Stored(key, _) => format!(
                "{binding}: stored image {:#x} as {}x{}x{} ({:?})",
                key.address, key.extent.width, key.extent.height, key.extent.depth, key.format
            ),
            Bound::StorageImage(spec) => format!(
                "{binding}: store-to image {:#x} as {}x{} ({:?}), {} bytes",
                spec.stored.address,
                spec.stored.extent.width,
                spec.stored.extent.height,
                spec.key.format,
                spec.bytes.len()
            ),
            Bound::Gds(_) => format!("{binding}: the Global Data Share"),
            Bound::Sampler(_) => format!("{binding}: sampler"),
            Bound::Table(used) => format!(
                "{binding}: kept table {:#x} of {} {:?}, step {}, {} changed",
                used.key.address,
                used.key.entries,
                used.key.kind,
                used.step,
                used.changes.len()
            ),
        })
        .collect();
    format!("{name} [{}]", bound.join("; "))
}

/// Prints the draw when the switch was on at the first draw. `None` draws nothing. The
/// variable is asked for once, not at every draw.
pub(super) fn log(request: Option<&DrawRequest>) {
    if wanted() {
        let line = request.map(line);
        let line = line.unwrap_or_else(|| "nothing: its scissor is empty".to_owned());
        eprintln!("draw log: {line}");
    }
}

/// Prints a line that goes with the draw before it, such as the programs it runs, when the
/// switch is on. `line` is made only then.
pub(super) fn note(line: impl FnOnce() -> String) {
    if wanted() {
        eprintln!("draw log:   {}", line());
    }
}

/// Whether the switch was on when first asked: the variable is read once, not at every draw.
fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| std::env::var_os(DRAW_LOG_ENV).is_some())
}

/// One line for one draw.
fn line(request: &DrawRequest) -> String {
    let colors = request.colors.iter().map(|color| {
        let target = color.target;
        format!(
            "export {} into {:#x} {}x{} level {} of {}, blend {:?}",
            color.index,
            target.address,
            target.width,
            target.height,
            target.level,
            target.levels,
            color.blend
        )
    });
    let colors: Vec<String> = colors.collect();
    let color = match colors.is_empty() {
        true => "no colour target".to_owned(),
        false => colors.join(", "),
    };
    let depth = request.depth.map_or(String::new(), |depth| {
        format!(
            ", depth {:#x} clear {:?} stencil clear {:?}",
            depth.target.address, depth.clear, depth.stencil_clear
        )
    });
    let pixel = request.pixel.as_ref();
    let pixel = pixel.map_or("no pixel program".to_owned(), |it| stage("pixel", it));
    let streams: Vec<String> = request.streams.iter().map(vertices).collect();
    format!(
        "{color}{depth}; {:?} x{} ({} instances); scissor {:?}; viewport {:?}; {}; {}; \
         streams [{}]; indices {}",
        request.topology,
        request.count,
        request.instances,
        request.scissor,
        request.viewport,
        stage("vertex", &request.vertex),
        pixel,
        streams.join("; "),
        indices(request)
    )
}

#[cfg(test)]
#[path = "tests/draw_log.rs"]
mod tests;
