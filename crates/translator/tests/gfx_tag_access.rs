//! A guest address with the console's gfx tag is translated only through the run's resolver, and
//! one the resolver refuses stops by name (class 13), not by dereferencing the tag.
//!
//! The header's `lx_range` records the low 40-bit CPU address in a thread-local and every byte,
//! vector and x87 helper reads through `LX_RESOLVED`; a helper that kept using the tagged
//! address would fault on the host after the range check passed.

use translator::runtime_header;

#[test]
fn a_tagged_access_asks_the_runs_resolver_and_uses_the_cpu_address() {
    let header = runtime_header();
    assert!(header.contains("#define LX_GFX_TAG (2ull<<40)"), "the tag");
    assert!(header.contains("LX_GFX_LOW(a)"), "the low 40 bits");
    assert!(
        header.contains("c->gfx_resolve(low,n,lx_access_write)"),
        "the resolver call"
    );
    assert!(
        header.contains("c->unsupported_class=(a&LX_GFX_TAG_BITS)==LX_GFX_TAG?13:5"),
        "a tagged address that does not resolve is class 13, not a generic class 5"
    );
    assert!(header.contains("LX_RESOLVED(c)"), "the resolved address");
    assert!(
        header.contains("lx_guest_get(LX_RESOLVED(c),n)"),
        "a byte load uses the resolved address"
    );
    assert!(
        header.contains("lx_guest_put(LX_RESOLVED(c),n,v)"),
        "a byte store uses the resolved address"
    );
    assert!(
        header.contains("lx_range_write(c,a,n)"),
        "a write asks the resolver for the CPU write bit"
    );
}

#[test]
fn every_wide_helper_reads_through_the_resolved_address() {
    let header = runtime_header();
    for helper in [
        "lx_guest_read(LX_RESOLVED(c),v,n)",
        "lx_guest_write(LX_RESOLVED(c),v,n)",
        "lx_guest_read(LX_RESOLVED(c),q,512)",
        "lx_guest_write(LX_RESOLVED(c),q,416)",
        "(__m128_u*)(uintptr_t)(LX_RESOLVED(c)+i)",
    ] {
        assert!(header.contains(helper), "{helper}");
    }
    // An address is used as its own offset only behind the bound check, which every tagged
    // address fails (its tag bits are past any guest bound), so it still goes to the resolver.
    for direct in [
        "lx_guest_read(LX_MEMORY_BASE(c)+a",
        "lx_guest_write(LX_MEMORY_BASE(c)+a",
    ] {
        for (at, _) in header.match_indices(direct) {
            let before = &header[at.saturating_sub(24)..at];
            assert!(
                before.contains("!LX_OUTSIDE(c,a,n)) "),
                "a direct access without the bound check: {before}{direct}"
            );
        }
    }
}
