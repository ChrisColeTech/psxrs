use crate::title::*;

#[test]
fn a_module_is_bound_and_reported_before_it_starts_and_not_before_its_load() {
    let title = Title::new("life", |title, thread, entry| {
        if entry == A_START {
            assert_eq!(title.slots(), BOUND, "bound before its code runs");
            assert!(title.reported(), "reported before its code runs");
            // no lock is held: its own start can look it up, and load another module
            let name = title.text(TEXT, "puts");
            assert_eq!(title.call(thread, DLSYM, &[A, name, OUT]), Ok(0));
            assert_eq!(title.word(OUT), 0xa200);
            assert_eq!(title.load(thread, PATH_B), Ok(B));
        }
        Ok(if entry == A_STOP { 9 } else { 5 })
    });
    let unbound = SLOTS.map(|(_, value)| value);
    let name = title.text(TEXT, "puts");
    assert!(!title.reported() && title.starts().is_empty());
    assert_eq!(title.call(MAIN, DLSYM, &[A, name, OUT]), Ok(NO_SUCH));
    assert_eq!(title.slots(), unbound);

    title.set(RESULT, u64::MAX);
    let arguments = [PATH_A, 0x34, 0x1500, 0, 0, RESULT];
    assert_eq!(title.call(MAIN, LOAD, &arguments), Ok(A));
    assert_eq!(title.word(RESULT), 0xffff_ffff_0000_0005, "four bytes");
    assert_eq!(title.slots(), BOUND);
    let runs = title.runs.lock().expect("runs").clone();
    assert_eq!(
        runs,
        [(A_START, [0x34, 0x1500, 0, 0]), (B_START, [0; 4])],
        "the third argument is 0"
    );

    // a second load only counts, under another spelling of the path too
    let again = title.text(TEXT, "/app0//Media/./a.prx");
    assert_eq!(title.load(MAIN, again), Ok(A));
    assert_eq!(title.starts().len(), 2);
    let error = title.call(MAIN, LOAD, &arguments).expect_err("pRes");
    let error = error.to_string();
    assert!(
        error.contains("/app0/Media/a.prx: it is already loaded (pRes 0x1400)"),
        "{error}"
    );

    // the first stop only counts, and the last one runs the stop routine and unloads it
    let arguments = [A, 0x10, 0x1500, 0, 0, RESULT];
    let error = title.call(MAIN, STOP, &arguments).expect_err("other loads");
    assert!(
        error
            .to_string()
            .contains("it has other loads (pRes 0x1400)")
    );
    assert_eq!(title.call(MAIN, STOP, &[A, 0, 0, 0, 0, 0]), Ok(0));
    assert_eq!(title.starts().len(), 2);
    assert_eq!(title.slots(), BOUND);
    assert_eq!(title.call(MAIN, STOP, &arguments), Ok(0));
    let last = *title.runs.lock().expect("runs").last().expect("stop");
    assert_eq!(last, (A_STOP, [0x10, 0x1500, 0, 0]));
    assert_eq!(title.word(RESULT), 0xffff_ffff_0000_0009);
    assert_eq!(title.slots(), unbound, "calls stop by name again");
    assert!(!title.reported());
    let name = title.text(TEXT, "puts");
    assert_eq!(title.call(MAIN, DLSYM, &[A, name, OUT]), Ok(NO_SUCH));
    assert_eq!(title.call(MAIN, STOP, &arguments), Ok(NO_SUCH));
    assert_eq!(title.word(RESULT), 0xffff_ffff_0000_0009, "left alone");
    let error = title.load(MAIN, PATH_A).expect_err("a second life");
    assert!(error.to_string().contains("it was unloaded"), "{error}");
}

#[test]
fn a_negative_start_result_does_not_undo_the_load() {
    let title = Title::new("negative", |_, _, _| Ok(0xffff_fff6));
    let arguments = [PATH_A, 0, 0, 0, 0, RESULT];
    assert_eq!(title.call(MAIN, LOAD, &arguments), Ok(A));
    assert_eq!(title.word(RESULT), 0xffff_fff6);
    assert_eq!(title.slots(), BOUND);
    assert_eq!(title.load(MAIN, PATH_A), Ok(A));
    assert_eq!(title.starts(), [A_START]);
}

/// A title that goes on after a failed load: what it then calls in the module still stops.
#[test]
fn a_missing_file_is_an_error_code_and_binds_nothing() {
    let title = Title::new("missing", |_, _, _| Ok(0));
    let path = title.text(TEXT, "/app0/Media/none.prx");
    assert_eq!(title.load(MAIN, path), Ok(NO_ENTRY));
    assert_eq!(title.slots(), SLOTS.map(|(_, value)| value));
    assert!(title.starts().is_empty() && !title.reported());
}

#[test]
fn a_module_started_with_the_program_is_only_counted() {
    let title = Title::new("startup", |_, _, _| Ok(0));
    let path = title.text(TEXT, "/app0/sce_module/libc.prx");
    assert_eq!(title.load(MAIN, path), Ok(1));
    assert_eq!(title.call(MAIN, STOP, &[1, 0, 0, 0, 0, 0]), Ok(0));
    let error = title.call(MAIN, STOP, &[1, 0, 0, 0, 0, 0]);
    let error = error.expect_err("its first reference").to_string();
    assert!(error.contains("it was started with the program"), "{error}");
    assert!(title.starts().is_empty());
}

#[test]
fn symbols_are_found_by_name_in_the_module_of_the_handle() {
    let title = Title::new("symbols", |_, _, _| Ok(0));
    assert_eq!(title.load(MAIN, PATH_A), Ok(A));
    let find = |handle: u64, name: &str| {
        title.set(OUT, 0x1234);
        let name = title.text(TEXT, name);
        let found = title.call(MAIN, DLSYM, &[handle, name, OUT]);
        (found, title.word(OUT))
    };
    assert_eq!(find(0, "module_start"), (Ok(0), 0x40_0100));
    assert_eq!(find(1, "__cxa_finalize"), (Ok(0), 0x50_0100));
    assert_eq!(find(A, "puts"), (Ok(0), 0xa200));
    for (handle, name) in [
        (A, "no_such_symbol"),
        (0, "no_such_symbol"),
        (A, "module_start"),
        (B, "puts"),
        (99, "puts"),
        (u64::from(u32::MAX), "puts"),
    ] {
        assert_eq!(find(handle, name), (Ok(NO_SUCH), 0x1234), "{handle} {name}");
    }
    for (handle, name, why) in [
        (A, "printf", "more than one address"),
        (A, "YQ0navp+YIc", "itself an exported NID"),
        (0, "puts", "only other modules export it"),
    ] {
        let (found, left) = find(handle, name);
        let error = found.expect_err(name).to_string();
        assert!(error.contains(why) && left == 0x1234, "{error}");
    }
}
