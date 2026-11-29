pub type Edit = Box<dyn FnOnce(&mut [u8])>;

pub fn param_json() -> String {
    r#"{"titleId": "PPSA38500", "contentId": "EP1004-PPSA38500_00-GRANDTHEFTAUTO00", "contentVersion": "01.002.001", "localizedParameters": {"defaultLanguage": "en-US", "en-US": {"titleName": "Grand Theft Auto VI"}}}"#.to_string()
}

pub fn u16_le(at: usize, value: u16) -> Edit {
    Box::new(move |blob| blob[at..at + 2].copy_from_slice(&value.to_le_bytes()))
}

pub fn u32_le(at: usize, value: u32) -> Edit {
    Box::new(move |blob| blob[at..at + 4].copy_from_slice(&value.to_le_bytes()))
}

pub fn u32_be(at: usize, value: u32) -> Edit {
    Box::new(move |blob| blob[at..at + 4].copy_from_slice(&value.to_be_bytes()))
}

pub fn u64_le(at: usize, value: u64) -> Edit {
    Box::new(move |blob| blob[at..at + 8].copy_from_slice(&value.to_le_bytes()))
}

pub fn u64_be(at: usize, value: u64) -> Edit {
    Box::new(move |blob| blob[at..at + 8].copy_from_slice(&value.to_be_bytes()))
}
