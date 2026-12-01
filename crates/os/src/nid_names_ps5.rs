//! Names of the PS5 imports the PS4 table does not carry. Every row's name hashes to its NID
//! (SHA-1 of the name and the fixed suffix, first eight bytes), which `tests/nid_name_hashes.rs`
//! checks for the whole table; the names were taken from rps5e's merged exports
//! (`crates/ps5nid/data/merged_exports.tsv`) and `kernel_ext.rs:1216`.

const DATA: &str = include_str!("../data/ps5_nid_names.tsv");

/// The name of `library:nid` on either console: the PS4 table first, then the PS5 one.
pub fn nid_name(library: &str, nid: &str) -> Option<&'static str> {
    crate::ps4_name(library, nid).or_else(|| {
        ps5_rows().find_map(|(row_library, row_nid, name)| {
            (row_library == library && row_nid == nid).then_some(name)
        })
    })
}

/// Every `(library, nid, name)` row of the PS5 table, in file order.
pub fn ps5_rows() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    DATA.lines().filter_map(|line| {
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let mut fields = line.split('\t');
        let library = fields.next()?;
        let nid = fields.next()?;
        let name = fields.next()?;
        fields.next().is_none().then_some((library, nid, name))
    })
}
