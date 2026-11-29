use psxrs_package::Console;
use psxrs_package::constants;

#[test]
fn title_data_magic_is_cnt() {
    assert_eq!(constants::TITLE_DATA_MAGIC, [0x7F, 0x43, 0x4E, 0x54]);
}

#[test]
fn fih_magic_is_fih() {
    assert_eq!(constants::FIH_MAGIC, [0x7F, 0x46, 0x49, 0x48]);
}

#[test]
fn self_magics_match_the_two_consoles() {
    assert_eq!(constants::SELF_MAGIC_PS4, [0x4F, 0x15, 0x3D, 0x1D]);
    assert_eq!(constants::SELF_MAGIC_PS5, [0x54, 0x14, 0xF5, 0xEE]);
    assert_ne!(constants::SELF_MAGIC_PS4, constants::SELF_MAGIC_PS5);
}

#[test]
fn psf_magic_is_psf() {
    assert_eq!(constants::PSF_MAGIC, [0x00, 0x50, 0x53, 0x46]);
}

#[test]
fn well_known_entry_ids_match_the_format_tables() {
    assert_eq!(constants::ENTRY_ID_NAMES, 0x200);
    assert_eq!(constants::ENTRY_ID_PARAM_SFO, 0x1000);
    assert_eq!(constants::ENTRY_ID_ICON0, 0x1200);
    assert_eq!(constants::ENTRY_ID_PARAM_JSON, 0x2000);
}

#[test]
fn console_enum_is_copiable_and_named() {
    let consoles = [Console::Ps4, Console::Ps5];
    assert_eq!(consoles[0], Console::Ps4);
    assert_eq!(consoles[1], Console::Ps5);
}
