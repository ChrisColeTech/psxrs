//! The PS5 texture formats taken (`descriptors::Image`).

/// The formats taken, each with the data format and number type that the PS4's descriptors and
/// both consoles' colour targets have for the same texels (`8_8_8_8_UNORM` has red in the
/// first byte; a target has it in either order). reference-matched: rps5e
/// `ps5gpu/src/pipeline/sharps.rs:314-401` (the device format of each number), AnyPS5
/// `Graphics/include/VertexInput.hpp:42` (its vertex formats have the same numbers).
/// The integer formats (number types 4 `UINT` and 5 `SINT`) are bound only as a dispatch's
/// stored images, whose module takes the texels as integers (`shader::TexelNumber`), and
/// `32_UINT` (20) also as the `R32ui` image of an image atomic (`renderer/textures.rs`); a
/// sampled one is refused, as the modules sample floats.
pub(super) const FORMATS: [(u32, (u32, u32)); 57] = [
    (5, (1, 4)),
    (6, (1, 5)),
    (11, (2, 4)),
    (12, (2, 5)),
    (18, (3, 4)),
    (19, (3, 5)),
    (21, (4, 5)),
    (27, (5, 4)),
    (28, (5, 5)),
    (60, (10, 4)),
    (61, (10, 5)),
    (62, (11, 4)),
    (63, (11, 5)),
    (69, (12, 4)),
    (70, (12, 5)),
    (75, (14, 4)),
    (76, (14, 5)),
    (1, (1, 0)),
    (2, (1, 1)),
    (7, (2, 0)),
    (8, (2, 1)),
    (20, (4, 4)),
    (51, (9, 1)),
    (180, (40, 1)),
    (181, (41, 0)),
    (182, (41, 9)),
    (13, (2, 7)),
    (14, (3, 0)),
    (15, (3, 1)),
    (22, (4, 7)),
    (23, (5, 0)),
    (24, (5, 1)),
    (29, (5, 7)),
    (36, (6, 7)),
    (50, (9, 0)),
    (56, (10, 0)),
    (57, (10, 1)),
    (64, (11, 7)),
    (65, (12, 0)),
    (66, (12, 1)),
    (71, (12, 7)),
    (77, (14, 7)),
    (128, (1, 9)),
    (129, (3, 9)),
    (130, (10, 9)),
    // 5_9_9_9 (the shared-exponent float), reference-matched: rps5e `sharps.rs` (132).
    (132, (34, 7)),
    (169, (35, 0)),
    (170, (35, 9)),
    (171, (36, 0)),
    (172, (36, 9)),
    (173, (37, 0)),
    (174, (37, 9)),
    (175, (38, 0)),
    (176, (38, 1)),
    (177, (39, 0)),
    (178, (39, 1)),
    (179, (40, 0)),
];
