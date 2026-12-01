# W-QUIET: test runs that leave the owner alone

Branch `wave-quiet`, from main ad876ed. Run 37 was taken over by the owner's controller, and every
test window takes focus, shares `psxrs.ini` and overwrites `lift-run.log`.

**Plan:** silent audio first, as its own switch (the lead's order), then the window's test mode
(`play --test-run <folder>`), which turns silent audio on. Expected files: `os/src/audio_out/silent.rs`
and its registration, `build/src/cli/run_args.rs` and the lines that pass it on; then `front`,
`input`, `cli/play*` and `scripts/`.

## Silent audio (`--silent-audio`)

`psxrs-build lift-run <package> --silent-audio` and `psxrs-build play <package> --silent-audio`.
Off by default. Before the game's process starts, stderr has
`audio is silent: --silent-audio was given, ...`. It is an argument because a psxrs-build that does
not know it, or a misspelt one, ends with exit code 2 instead of playing sound, which an
environment variable would not do. A built player or `psxrs-lift-run.exe` takes the same arguments
(`<name>.exe play <package> --silent-audio`); started with none, it plays as before.

| Path | How it reaches a device | In silent audio |
|---|---|---|
| AudioOut ports (main, music, voice, personal, **controller speaker**, the two special types) | `AudioHost::open` | `silent_audio()`; the device host is never made |
| Movies (AvPlayer) | it does not: Media Foundation's source reader decodes to PCM in the title's memory, and the title plays it on a port | as ports |
| Ngs2 | it does not: it renders into the title's memory | as ports |
| Voice chat, microphone, Audio3d, AudioOut2 | not implemented: no handler, so a title that calls one stops by name | nothing to silence |

`waveOutOpen` in `os/src/services/platform/audio.rs` is the only call in the workspace that can make
a sound, and a test reads the sources to keep it so. The native backend's developer program
(`native-run`) has no switch and still opens the device.

**Timing.** A write returns when at most `depth(frames)` buffers wait, the device's own rule
(1c017c4), now shared. The clock's rules are in `silent.rs`. Not imitated: a device's opening time,
its first buffer's delay, and its reporting buffers a few at a time. So single writes return more
evenly than a device's. The progress line's "devices opened" counts the silent streams.

**Against a real device: not compared now**, because that needs a device. The recorded number
(1c017c4) is 1.99 s for 2.00 s of 256-frame buffers. These rules give 1.957 s: the 375 buffers less
the 8 that may wait. What makes up the 0.03 s was not looked into.
