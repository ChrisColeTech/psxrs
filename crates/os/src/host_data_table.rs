//! The exported data-object inventory, keyed by library and import NID.
//!
//! Provenance (recorded per row in docs/waves/BRINGUP.md): the canary value and the libSceNet
//! IPv6 constants are PS4Recomp `pkg/elfloader/hostdata.go:17,39-53` (which cites shadPS4's
//! RegisterLib); the remaining names come from the pinned rps5e merged exports and shadPS4Plus
//! aerolib. Values without a reference are identity objects (their own writable storage).

use crate::host_data::{HostDataInit, HostDataSymbol};

const CANARY: u64 = 0x595e_9fbd_94fd_a766;
const FLOAT_INFINITY: [u8; 4] = 0x7f80_0000u32.to_le_bytes();
const FLOAT_QUIET_NAN: [u8; 4] = 0x7fc0_0000u32.to_le_bytes();
const MARKER_LOADED: [u8; 4] = 1u32.to_le_bytes();
const ANY: [u8; 16] = [0; 16];
const LOOPBACK: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
const LINKLOCAL_ALLNODES: [u8; 16] = [0xff, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
const LINKLOCAL_ALLROUTERS: [u8; 16] = [0xff, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const NODELOCAL_ALLNODES: [u8; 16] = [0xff, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

/// The exported data-object inventory.
pub const SYMBOLS: &[HostDataSymbol] = &[
    HostDataSymbol {
        library: "libkernel",
        nid: "f7uOxY9mM1U",
        name: "__stack_chk_guard",
        size: 8,
        init: HostDataInit::Bytes(&CANARY.to_le_bytes()),
    },
    HostDataSymbol {
        library: "libkernel",
        nid: "djxxOmW6-aw",
        name: "__progname",
        size: 8,
        init: HostDataInit::PrognamePointer,
    },
    HostDataSymbol {
        library: "libc",
        nid: "P330P3dFF68",
        name: "Need_sceLibc",
        size: 4,
        init: HostDataInit::Bytes(&MARKER_LOADED),
    },
    HostDataSymbol {
        library: "libSceLibcInternal",
        nid: "ZT4ODD2Ts9o",
        name: "Need_sceLibcInternal",
        size: 4,
        init: HostDataInit::Bytes(&MARKER_LOADED),
    },
    HostDataSymbol {
        library: "libSceLibcInternal",
        nid: "2sWzhYqFH4E",
        name: "_Stdout",
        size: 0x100,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libSceLibcInternal",
        nid: "H8AprKeZtNg",
        name: "_Stderr",
        size: 0x100,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "QWCTbYI14dA",
        name: "_FInf",
        size: 4,
        init: HostDataInit::Bytes(&FLOAT_INFINITY),
    },
    HostDataSymbol {
        library: "libc",
        nid: "VVgqI3B2bfk",
        name: "_FNan",
        size: 4,
        init: HostDataInit::Bytes(&FLOAT_QUIET_NAN),
    },
    HostDataSymbol {
        library: "libc",
        nid: "5PfqUBaQf4g",
        name: "_ZSt4cout",
        size: 0x100,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "St4apgcBNfo",
        name: "_ZTIi",
        size: 8,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "pZ9WXcClPO8",
        name: "_ZTVN10__cxxabiv120__si_class_type_infoE",
        size: 0x40,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "byV+FWlAnB4",
        name: "_ZTVN10__cxxabiv117__class_type_infoE",
        size: 0x40,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "yLE5H3058Ao",
        name: "_ZTVNSt8ios_base7failureE",
        size: 0x40,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "Bq8m04PN1zw",
        name: "_ZTVSt12system_error",
        size: 0x40,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libc",
        nid: "-L+-8F0+gBc",
        name: "_ZTVSt13runtime_error",
        size: 0x40,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libkernel",
        nid: "nQVWJEGHObc",
        name: "_sigintr",
        size: 16,
        init: HostDataInit::Identity,
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "ZRAJo-A-ukc",
        name: "in6addr_any",
        size: 16,
        init: HostDataInit::Bytes(&ANY),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "XCuA-GqjA-k",
        name: "in6addr_loopback",
        size: 16,
        init: HostDataInit::Bytes(&LOOPBACK),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "GAtITrgxKDE",
        name: "sce_net_in6addr_any",
        size: 16,
        init: HostDataInit::Bytes(&ANY),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "84MgU4MMTLQ",
        name: "sce_net_in6addr_linklocal_allnodes",
        size: 16,
        init: HostDataInit::Bytes(&LINKLOCAL_ALLNODES),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "2uSWyOKYc1M",
        name: "sce_net_in6addr_linklocal_allrouters",
        size: 16,
        init: HostDataInit::Bytes(&LINKLOCAL_ALLROUTERS),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "P3AeWBvPrkg",
        name: "sce_net_in6addr_loopback",
        size: 16,
        init: HostDataInit::Bytes(&LOOPBACK),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "PgNI+j4zxzM",
        name: "sce_net_in6addr_nodelocal_allnodes",
        size: 16,
        init: HostDataInit::Bytes(&NODELOCAL_ALLNODES),
    },
    HostDataSymbol {
        library: "libSceNet",
        nid: "VZgoeBxPXUQ",
        name: "sce_net_dummy",
        size: 4,
        init: HostDataInit::Identity,
    },
];
