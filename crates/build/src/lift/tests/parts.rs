use std::path::PathBuf;

use super::*;

fn unit(index: u64, bytes: u64, functions: u64) -> Unit {
    Unit {
        object: PathBuf::from(format!("objects/{index:02}.o")),
        bytes,
        functions: (0..functions).map(|n| 0x1000 * index + n).collect(),
    }
}

const LIMITS: Limits = Limits {
    single: 1000,
    part: 400,
    functions: 10,
};

#[test]
fn a_set_within_one_image_has_no_parts() {
    let units = [unit(1, 500, 4), unit(2, 500, 4)];
    assert!(plan(&units, LIMITS).is_empty());
}

#[test]
#[cfg(windows)]
fn parts_are_consecutive_runs_within_both_limits() {
    // 1,150 bytes: over one image. Bytes close the first part, the function count the second.
    let units = [
        unit(1, 300, 2),
        unit(2, 150, 2),
        unit(3, 100, 6),
        unit(4, 100, 5),
        unit(5, 500, 1),
    ];
    let parts = plan(&units, LIMITS);
    let names: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "lift-part-00",
            "lift-part-01",
            "lift-part-02",
            "lift-part-03"
        ]
    );
    let objects = |index: usize| -> Vec<String> {
        parts[index]
            .objects
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    };
    assert_eq!(objects(0), ["objects/01.o"]);
    assert_eq!(objects(1), ["objects/02.o", "objects/03.o"]);
    assert_eq!(objects(2), ["objects/04.o"]);
    // A unit over the part limit still gets a part: nothing is dropped.
    assert_eq!(objects(3), ["objects/05.o"]);
    assert_eq!(parts[1].functions.len(), 8);
    let all: usize = parts.iter().map(|part| part.functions.len()).sum();
    assert_eq!(all, 16);
}

#[test]
fn a_definition_names_the_image_and_its_exports() {
    let part = Part {
        name: "lift-part-00".to_owned(),
        objects: Vec::new(),
        functions: vec![0x1_4000_1000, 0x1_4000_2abc],
    };
    assert_eq!(
        definition("lift-part-00.dll", false, &symbols(&part)),
        "LIBRARY lift-part-00.dll\nEXPORTS\nf_140001000\nf_140002abc\n"
    );
    assert_eq!(
        definition("lift-image.exe", true, &["lx_dispatch".to_owned()]),
        "NAME lift-image.exe\nEXPORTS\nlx_dispatch\n"
    );
}

/// On a non-Windows host the first cut is always one dylib, however large (docs/13 §4.6); the
/// multi-dylib fallback (several parts for `adrp`'s ±4 GiB reach) is not built yet.
#[test]
#[cfg(not(windows))]
fn a_non_windows_build_plans_one_image_even_over_the_limit() {
    let units = [
        unit(1, 300, 2),
        unit(2, 150, 2),
        unit(3, 100, 6),
        unit(4, 100, 5),
        unit(5, 500, 1),
    ];
    assert!(plan(&units, LIMITS).is_empty());
}
