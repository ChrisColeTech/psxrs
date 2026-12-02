use crate::title::*;

/// Nothing is started or bound, and the stop names the case, the path and `pRes`.
#[test]
fn a_load_that_the_references_do_not_settle_stops_by_name() {
    let title = Title::new("refusals", |_, _, _| Ok(0));
    let module = "/app0/Media/a.prx";
    for (path, rest, why) in [
        (module, [1, 0, 0], "flags 0x1, option 0x0 (pRes 0x0)"),
        (module, [0, 0x1500, 0], "flags 0x0, option 0x1500"),
        ("/app0/eboot.bin", [0; 3], "it is the main program"),
        (
            "/app0/Media/refused.prx",
            [0; 3],
            "its init array is not empty",
        ),
        (
            "/app0/Media/none.prx",
            [0, 0, RESULT],
            "/app0/Media/none.prx: there is no such file (pRes 0x1400)",
        ),
        (
            "/app0/Media/unbuilt.prx",
            [0; 3],
            "a module that the build does not have",
        ),
        ("/app0/Media/text.prx", [0; 3], "it is not a module"),
        ("/app0/Media", [0; 3], "it is not a file"),
        ("Media/a.prx", [0; 3], "the path is relative"),
        ("a.prx", [0; 3], "the path is relative"),
        ("", [0; 3], "the path is relative"),
        (
            "/system/common/lib/libSceFiber.sprx",
            [0; 3],
            "nothing provides it",
        ),
        ("/app0/Media/../Media/a.prx", [0; 3], "nothing provides it"),
    ] {
        let at = title.text(TEXT, path);
        let [flags, option, result] = rest;
        title.set(RESULT, 0x55);
        let error = title.call(MAIN, LOAD, &[at, 0, 0, flags, option, result]);
        let error = error.expect_err(path).to_string();
        assert!(error.contains(why) && error.contains(path), "{error}");
        assert!(error.contains("sceKernelLoadStartModule"), "{error}");
        assert_eq!(title.word(RESULT), 0x55, "{path}");
    }
    let error = title.load(MAIN, 0).expect_err("null").to_string();
    assert!(error.contains("the path is null"), "{error}");
    assert!(title.starts().is_empty() && !title.reported());
    assert_eq!(title.slots(), SLOTS.map(|(_, value)| value));
}

#[test]
fn a_stop_that_the_references_do_not_settle_stops_by_name() {
    let title = Title::new("stops", |_, _, _| Ok(0));
    assert_eq!(title.load(MAIN, PATH_A), Ok(A));
    for arguments in [
        [0, 0, 0, 0, 0, 0],
        [A, 0, 0, 1, 0, 0],
        [A, 0, 0, 0, 0x1500, 0],
    ] {
        let error = title.call(MAIN, STOP, &arguments).expect_err("stops");
        let error = error.to_string();
        assert!(error.contains("sceKernelStopUnloadModule"), "{error}");
        assert!(
            error.contains("flags") && error.contains("pRes 0x0"),
            "{error}"
        );
    }
    // handles of nothing, and of a module that is not loaded, with `result` left alone
    title.set(RESULT, 0x55);
    for handle in [99, u64::from(u32::MAX), 0x7fff_ffff, B] {
        let arguments = [handle, 0, 0, 0, 0, RESULT];
        assert_eq!(title.call(MAIN, STOP, &arguments), Ok(NO_SUCH));
    }
    assert_eq!(title.word(RESULT), 0x55);
    assert_eq!(title.starts(), [A_START]);
}

#[test]
fn null_arguments_of_a_lookup_stop_by_name() {
    let title = Title::new("nulls", |_, _, _| Ok(0));
    let name = title.text(TEXT, "puts");
    for arguments in [[0, 0, OUT], [0, name, 0]] {
        let error = title.call(MAIN, DLSYM, &arguments).expect_err("null");
        assert!(error.to_string().contains("sceKernelDlsym"), "{error}");
    }
}
