pub fn instruction(enabled: bool, ip: u64) -> String {
    if enabled {
        format!("lx_trace_instruction(c,0x{ip:x}ull,lx_materialize(&F),r0,r1,r2,r3,r4,r5,r6,r7);\n")
    } else {
        String::new()
    }
}
