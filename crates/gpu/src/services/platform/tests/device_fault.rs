use super::text;

#[test]
fn a_fault_names_the_operation_each_address_and_each_vendor_record() {
    let addresses = [(2, 0x8_4802_2000, 0xfff), (6, 0x1234, 0)];
    let vendors = [("MMU fault".to_owned(), 0x1b, 0x7)];
    let report = text("queue submission", "page fault", &addresses, &vendors);
    assert_eq!(
        report,
        "device lost at queue submission: page fault\n  write invalid at 0x848022000 \
         (precision 0xfff)\n  instruction pointer fault at 0x1234 (precision 0x0)\n  vendor \
         MMU fault: code 0x1b, data 0x7"
    );
}

#[test]
fn an_unknown_kind_is_named_by_its_number() {
    let report = text("wait", "", &[(42, 0x10, 0)], &[]);
    assert!(
        report.ends_with("kind 42 at 0x10 (precision 0x0)"),
        "{report}"
    );
}
