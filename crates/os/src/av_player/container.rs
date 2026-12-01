//! What a file is, by its first bytes: the name a refused movie is reported under.

const MP4_BRAND_AT: usize = 4;
const NAMED: [(&[u8], &str); 6] = [
    (b"CRID", "CRI Sofdec2 (USM)"),
    (b"\x1a\x45\xdf\xa3", "Matroska / WebM"),
    (b"RIFF", "RIFF (AVI / WAVE)"),
    (b"\x30\x26\xb2\x75", "ASF (WMV)"),
    (b"BIK", "Bink"),
    (b"KB2", "Bink 2"),
];

/// The container `head` (a file's first bytes) starts, as a name for a message.
pub(crate) fn name(head: &[u8]) -> String {
    if head.len() >= MP4_BRAND_AT + 8 && &head[MP4_BRAND_AT..MP4_BRAND_AT + 4] == b"ftyp" {
        let brand = String::from_utf8_lossy(&head[MP4_BRAND_AT + 4..MP4_BRAND_AT + 8]);
        return format!("MP4 (brand {})", brand.trim_end());
    }
    if head.first() == Some(&0x47) && head.get(188) == Some(&0x47) {
        return "MPEG transport stream".to_owned();
    }
    for (magic, name) in NAMED {
        if head.starts_with(magic) {
            return name.to_owned();
        }
    }
    let shown: Vec<String> = head.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("an unknown container (first bytes {})", shown.join(" "))
}

#[cfg(test)]
mod tests {
    use super::name;

    /// Each container is named by its magic; anything else shows its first bytes.
    #[test]
    fn containers_are_named_by_their_first_bytes() {
        assert_eq!(name(b"\0\0\0\x18ftypmp42\0\0\0\0"), "MP4 (brand mp42)");
        assert_eq!(name(b"CRID\0\0\0\0"), "CRI Sofdec2 (USM)");
        assert_eq!(name(b"RIFF\x10\0\0\0AVI "), "RIFF (AVI / WAVE)");
        let mut transport = vec![0u8; 189];
        (transport[0], transport[188]) = (0x47, 0x47);
        assert_eq!(name(&transport), "MPEG transport stream");
        assert_eq!(
            name(&[1, 2, 3]),
            "an unknown container (first bytes 01 02 03)"
        );
    }
}
