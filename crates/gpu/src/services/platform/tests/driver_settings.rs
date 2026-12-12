use super::{NAMES, PREFILL, settings, values};

#[test]
fn only_a_device_without_kept_tables_asks_for_prefilled_buffers() {
    assert_eq!(
        values(true),
        [0, 0, 0],
        "a PS5 title's device: MoltenVK's default"
    );
    assert_eq!(
        values(false),
        [0, 0, 2],
        "a PS4 title's: encoded as recorded"
    );
}

#[test]
fn each_setting_reads_its_own_value() {
    let values = values(false);
    let made = settings(&values);
    for (at, setting) in made.iter().enumerate() {
        assert_eq!(setting.value_count, 1);
        assert_eq!(setting.p_values, (&values[at] as *const i32).cast());
        // SAFETY: the names are static, nul-terminated strings.
        let name = unsafe { std::ffi::CStr::from_ptr(setting.p_setting_name) };
        assert_eq!(name, NAMES[at]);
    }
    assert_eq!(NAMES[2], PREFILL);
}
