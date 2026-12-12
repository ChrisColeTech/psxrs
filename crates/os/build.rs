//! Builds the Obj-C media adapter and links the frameworks its Rust wrapper calls. The adapter
//! and the `media_macos`/`audio_macos` modules are `cfg(target_os = "macos")`, so every other
//! target (Windows, the CI job) links nothing here and the build script returns without a
//! compiler.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    cc::Build::new()
        .flag("-fobjc-arc")
        .file("src/services/platform/media_macos_adapter.m")
        .file("src/services/platform/media_macos_close.m")
        .file("src/services/platform/media_macos_decode.m")
        .file("src/services/platform/media_macos_format.m")
        .file("src/services/platform/videodec_macos.m")
        .file("src/services/platform/videodec_macos_avcc.m")
        .file("src/services/platform/videodec_macos_decode.m")
        .file("src/services/platform/gpu_fill_macos.m")
        .compile("psxrs_media_macos");
    // The adapter and the Rust FFI call AVFoundation (demux and H.264/AAC decode), CoreMedia/
    // CoreVideo (buffers), AudioToolbox (audio), CoreAudio (device query), Foundation, and
    // VideoToolbox (the raw-H.264 video decoder); the GPU filler calls Metal.
    for framework in [
        "AVFoundation",
        "AudioToolbox",
        "CoreMedia",
        "CoreVideo",
        "CoreAudio",
        "Foundation",
        "Metal",
        "VideoToolbox",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
