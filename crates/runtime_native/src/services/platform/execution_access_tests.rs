use super::execution_access::AccessLease;
use super::execution_dynamic::DynamicMappings;
use super::execution_protect::protect;
use os::GuestAccess;

#[test]
fn identity_access_checks_ownership_permissions_overflow_and_closed_lifetime() {
    let dynamic = DynamicMappings::new();
    let base = dynamic.map(0x71_0000_0000, 0x10000, 3, 0).expect("mapping");
    let lease = AccessLease::new(Vec::new(), dynamic.clone());
    let access = lease.0.clone();
    access.write(base + 8, &[1, 2, 3, 4]).expect("write");
    let mut bytes = [0; 4];
    std::thread::scope(|scope| {
        scope.spawn(|| {
            access
                .read(base + 8, &mut bytes)
                .expect("other thread read")
        });
    });
    assert_eq!(bytes, [1, 2, 3, 4]);
    for address in [0, u64::MAX - 1, base - 2, base + 0xffff] {
        assert!(access.read(address, &mut bytes).is_err());
    }
    let host = [0u8; 8];
    assert!(access.read(host.as_ptr() as u64, &mut bytes).is_err());
    let ranges = dynamic.ranges().expect("ranges");
    protect(&ranges, (base, 0x10000), os::Protections::READ).expect("readonly");
    assert!(access.write(base, &[8]).is_err());
    access.read(base + 8, &mut bytes).expect("readonly read");
    protect(&ranges, (base, 0x10000), 0).expect("inaccessible");
    assert!(access.read(base, &mut bytes).is_err());
    lease.close();
    assert!(
        access
            .read(base, &mut bytes)
            .expect_err("closed")
            .to_string()
            .contains("closed")
    );
    drop(dynamic);
    let replacement = DynamicMappings::new();
    replacement
        .map(base, 0x10000, 3, 0)
        .expect("old mapping released");
    assert!(
        access.write(base, &[1]).is_err(),
        "old handle must not touch the new owner"
    );
}

#[test]
fn reserved_arena_commits_only_owned_subranges_and_releases_on_drop() {
    let dynamic = DynamicMappings::new();
    dynamic.reserve(0x40000).expect("reserve");
    let collision = DynamicMappings::new();
    assert!(collision.reserve(0x40000).is_err());
    let first = dynamic.map(0, 0x10000, 3, 0).expect("commit");
    assert!(
        dynamic.map(first, 0x10000, 3, 0).is_err(),
        "no double mapping"
    );
    let lease = AccessLease::new(Vec::new(), dynamic.clone());
    assert!(
        lease.0.read(first + 0x10000, &mut [0]).is_err(),
        "reserved is not mapped"
    );
    drop(lease);
    drop(dynamic);
    collision.reserve(0x40000).expect("reservation released");
}
