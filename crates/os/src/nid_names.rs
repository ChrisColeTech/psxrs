const DATA: &str = include_str!("../data/ps4_nid_names.tsv");

pub fn ps4_name(library: &str, nid: &str) -> Option<&'static str> {
    rows().find_map(|(row_library, row_nid, name)| {
        (row_library == library && row_nid == nid).then_some(name)
    })
}

fn rows() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    DATA.lines().filter_map(|line| {
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let mut fields = line.split('\t');
        let library = fields.next()?;
        let nid = fields.next()?;
        let name = fields.next()?;
        (fields.next().is_none()).then_some((library, nid, name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_complete_and_unique() {
        let rows: Vec<_> = rows().collect();
        assert_eq!(
            rows.len(),
            DATA.lines().filter(|line| !line.starts_with('#')).count()
        );
        assert!(rows.iter().all(|(library, nid, name)| {
            !library.is_empty() && nid.len() == 11 && !name.is_empty()
        }));
        let mut sorted = rows.clone();
        sorted.sort_unstable();
        sorted.dedup_by_key(|(library, nid, _)| (*library, *nid));
        assert_eq!(rows.len(), sorted.len());
    }
}
