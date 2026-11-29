use runtime::{
    ARITHMETIC_FLAGS, Cpu, DispatchTable, FLAG_AF, FLAG_CF, FLAG_OF, FLAG_PF, FLAG_SF, FLAG_ZF,
    MXCSR_RESET, ProbeMemory, add_flags, sub_flags,
};

#[test]
fn cpu_abi_and_checked_memory_are_deterministic() {
    assert_eq!(std::mem::offset_of!(Cpu, rip), 128);
    assert_eq!(std::mem::offset_of!(Cpu, rflags), 136);
    assert_eq!(std::mem::offset_of!(Cpu, ymm), 192);
    assert_eq!(std::mem::offset_of!(Cpu, mxcsr), 704);
    assert_eq!(std::mem::offset_of!(Cpu, resume_owner), 872);
    assert_eq!(Cpu::default().mxcsr, MXCSR_RESET);
    assert_eq!(Cpu::default().x87.control, 0x037f);
    assert_eq!(Cpu::default().x87.tag, 0xffff);
    let mut memory = ProbeMemory::new(0x1000, 16);
    memory.write(0x1003, 4, 0x4433_2211).unwrap();
    assert_eq!(memory.read(0x1003, 4).unwrap(), 0x4433_2211);
    assert!(memory.read(0x100f, 2).is_err());
}

#[test]
fn exact_dispatch_and_edge_flags() {
    let mut table = DispatchTable::default();
    table.insert(0x1001, "unaligned");
    assert_eq!(table.get(0x1001).unwrap(), &"unaligned");
    assert_eq!(
        table.get(0x1000).unwrap_err().to_string(),
        "unknown_indirect_target_0x1000"
    );
    assert_ne!(add_flags(u64::MAX, 1, 0, 64) & FLAG_CF, 0);
}

#[test]
fn arithmetic_flag_edges_cover_every_integer_width() {
    for width in [8, 16, 32, 64] {
        let sign = 1u64 << (width - 1);
        let overflow = add_flags(sign - 1, 1, sign, width);
        assert_eq!(overflow & FLAG_OF, FLAG_OF);
        assert_eq!(overflow & FLAG_SF, FLAG_SF);
        let zero = sub_flags(0, 0, 0, width);
        assert_eq!(zero & (FLAG_ZF | FLAG_PF), FLAG_ZF | FLAG_PF);
        let borrow = sub_flags(0, 1, u64::MAX, width);
        assert_eq!(borrow & (FLAG_CF | FLAG_AF), FLAG_CF | FLAG_AF);
        assert_eq!(borrow & !ARITHMETIC_FLAGS, 0);
    }
}
