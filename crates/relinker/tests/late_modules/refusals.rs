use super::*;

#[test]
fn a_start_that_is_not_settled_is_recorded_for_the_load() {
    let reason = |change: &dyn Fn(&mut ModuleInput)| {
        let mut input = title(true);
        change(&mut input.modules[2]);
        let package = built(&input);
        let late = package.manifest.modules[2].late.clone().expect("late");
        late.refused.unwrap_or_default()
    };
    for (tag, why) in [
        (27, "init"),
        (28, "fini"),
        (33, "preinit"),
        (0x6000_001b, "init"),
    ] {
        let array = |size| move |one: &mut ModuleInput| one.image.dynamic.entries.push((tag, size));
        assert_eq!(reason(&array(8)), format!("its {why} array is not empty"));
        assert_eq!(reason(&array(0)), "", "an empty one is none");
    }
    let parameter = segment(PT_SCE_PROC_PARAM, 4, 0x100, DATA, 0x20);
    let reason_parameter = reason(&|one| one.image.segments.push(parameter));
    assert_eq!(reason_parameter, "it has a process parameter");
    assert_eq!(
        reason(&|one| one.image.dynamic.entries.clear()),
        "it has no DT_INIT"
    );
}

#[test]
fn an_import_that_cannot_wait_is_refused_by_name() {
    let mut weak = title(true);
    weak.modules[0].image.dynamic.symbols[1].binding = 2;
    let error = refused(&weak);
    assert!(error.contains("libLate:OBJECT1 is weak"), "{error}");
    let mut uneven = title(true);
    uneven.modules[0].image.dynamic.relocations[0].offset += 4;
    let error = refused(&uneven);
    assert!(error.contains("not eight aligned bytes"), "{error}");
    // what could be used past the symbol's own step
    for (addend, why) in [
        (-1, "relocation value: does not fit"),
        (0x21, "its addend 33 is outside the symbol"),
    ] {
        let mut outside = title(true);
        outside.modules[0].image.dynamic.relocations[1].addend = Some(addend);
        let error = refused(&outside);
        assert!(error.contains(why), "{error}");
    }
    let mut large = title(true);
    large.modules[2].image.dynamic.symbols[1].size = LATE_UNBOUND_STEP;
    built(&large);
    large.modules[2].image.dynamic.symbols[1].size += 1;
    let error = refused(&large);
    assert!(error.contains("0x10001 bytes is too large"), "{error}");
}

/// A main program linked at a fixed address can be anywhere. Only a title with late data refuses
/// one that is in the range.
#[test]
fn a_module_in_the_unmapped_range_is_refused() {
    let inside = |late: bool| {
        let mut input = title(late);
        let main = &mut input.modules[0].image;
        main.elf_type = loader::constants::ET_SCE_EXEC;
        main.entry += LATE_UNBOUND.start;
        main.dynamic.entries[0].1 += LATE_UNBOUND.start;
        for segment in &mut main.segments {
            segment.address += LATE_UNBOUND.start;
        }
        for relocation in &mut main.dynamic.relocations {
            relocation.offset += LATE_UNBOUND.start;
        }
        build_lift(&input)
    };
    assert!(inside(false).is_ok());
    let error = inside(true).expect_err("refused").to_string();
    assert!(
        error.contains("eboot.bin") && error.contains("kept unmapped"),
        "{error}"
    );
}
