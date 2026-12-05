use super::*;

#[test]
fn out_of_line_helpers_are_prototypes_in_the_header_and_bodies_in_the_runtime() {
    let header = package_header().unwrap();
    let runtime = package_runtime().unwrap();
    assert!(header.contains("#define LX_ABI_VERSION"));
    assert!(
        header.contains("void lx_vec_aes ( Cpu * c , int d ,"),
        "{header}"
    );
    assert!(
        !header.contains("lx_aes_round ( a + h"),
        "no out-of-line body in the header"
    );
    assert!(runtime.starts_with("#include \"psxrs_cpu.h\"\n"));
    assert!(
        runtime.contains("lx_aes_round ( a + h"),
        "the body is in the runtime"
    );
    assert!(
        !runtime.contains("static inline void lx_vec_aes"),
        "with external linkage"
    );
    // an inline helper stays whole in the header and is not in the runtime
    assert!(header.contains("static inline uint64_t lx_mask ( uint32_t w ) {"));
    assert!(!runtime.contains("lx_mask ( uint32_t w )"));
}

#[test]
fn every_listed_helper_is_a_function_of_the_header() {
    let index = HeaderIndex::new(&crate::runtime_header()).unwrap();
    assert!(check(&index).is_ok());
    for name in OUT_OF_LINE {
        let prototype = format!(" {name} (");
        assert!(package_header().unwrap().contains(&prototype), "{name}");
    }
}

#[test]
fn a_change_to_an_out_of_line_body_changes_no_key() {
    let standalone = crate::runtime_header();
    let edited = standalone.replace("if(!last)lx_aes_mix(t,dec);", "lx_aes_mix(t,dec);");
    assert_ne!(standalone, edited, "lx_aes_round's body");
    let user = b"lx_x87_arith(c,LX_XADD,0,1,1);lx_vec_aes(c,1,2,0,3,0,16,0,0,0);";
    let key = |text: &str| {
        HeaderIndex::new(&header_of(text).unwrap())
            .unwrap()
            .needed(user)
    };
    assert_eq!(header_of(&standalone).unwrap(), header_of(&edited).unwrap());
    assert_eq!(key(&standalone), key(&edited));
    assert_ne!(
        runtime_of(&standalone).unwrap(),
        runtime_of(&edited).unwrap()
    );
    assert!(
        !key(&standalone).contains("lx_aes_mix"),
        "out-of-line bodies are in no key"
    );
    assert!(
        key(&standalone).contains("fnclex"),
        "lx_x87_calc is inline: its body is"
    );
}

#[test]
fn the_runtime_keeps_the_conditionals_around_its_bodies() {
    let runtime = package_runtime().unwrap();
    let opened = runtime.matches("\n#if").count();
    let closed = runtime.matches("\n#endif").count();
    assert_eq!(opened, closed, "{runtime}");
    assert!(
        runtime.contains("fsincos"),
        "x86's lx_x87_trig, inside its #if"
    );
}
