const ROOTS: &str = include_str!("../../data/demand_roots.tsv");

pub fn roots(module_sha256: &str) -> Vec<u64> {
    ROOTS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let hash = fields.next()?;
            let address = fields.next()?;
            (hash == module_sha256)
                .then(|| u64::from_str_radix(address.trim_start_matches("0x"), 16).ok())
                .flatten()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn demand_roots_are_module_hash_qualified() {
        let roots =
            super::roots("813af85c34dce1c4a1b2309bca033fa649bb2d0bb569887d8f8ee02d219d68cd");
        assert_eq!(roots, [0xb4a640, 0xa06f2c]);
        assert_eq!(
            super::roots("fa0dd38e38bcaef2dd86efd6d3b48e6348fd80f0384e6beb1b90c1855a43cbaf"),
            [0x194a0]
        );
        assert_eq!(
            super::roots("34473f2bc6f3f0160cb8f43f7898d2a43d8eee1aaf2bda69df40ea82173f7246"),
            [0x1cdb7, 0x1cd90, 0x1cdd7, 0x1ca83, 0x1c941]
        );
        assert!(super::roots("different-module").is_empty());
    }
}
