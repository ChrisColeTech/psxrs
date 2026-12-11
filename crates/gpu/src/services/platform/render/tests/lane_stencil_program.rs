//! The lane stencil fixture's unsigned image load, UNORM output and two-dimensional T#s.

pub(super) fn load_and_store() -> Vec<u8> {
    let mut code = vec![
        0x7e08_0280, // v_mov_b32 v4, 0
        0x7e0a_0280, // v_mov_b32 v5, 0
        0xf000_0f00, // image_load v[0:3], v[4:5], s[0:7]
        0x0000_0004,
        0xbf8c_0f70, // s_waitcnt vmcnt(0)
    ];
    for channel in 0..4u32 {
        // Convert each unsigned channel to UNORM's input: float(value) / 255.
        code.push(0x7e00_0d00 | channel << 17 | channel);
        code.extend([0x1000_00ff | channel << 17 | channel << 9, 0x3b80_8081]);
    }
    // image_store v[0:3], v[4:5], s[8:15]; s_endpgm
    code.extend([0xf020_0f00, 0x0002_0004, 0xbf81_0000]);
    code.iter().flat_map(|word| word.to_le_bytes()).collect()
}

pub(super) fn square(address: u64, (data, number): (u32, u32), side: u32) -> [u32; 8] {
    [
        (address >> 8) as u32,
        (address >> 40) as u32 | data << 20 | number << 26,
        (side - 1) | (side - 1) << 14,
        0xfac | 9 << 28,
        (side - 1) << 13,
        0,
        0,
        0,
    ]
}
