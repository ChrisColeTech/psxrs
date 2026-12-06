use super::super::exports::Exports;
use super::super::modules::Loaded;
use super::*;

fn names_of(symbols: &Symbols) -> Vec<String> {
    let _ = symbols;
    vec![
        "sceKernelWaitEqueue".to_owned(),
        "scePthreadYield".to_owned(),
    ]
}

/// A thread the host is answering an import for is HLE wherever its RIP is.
#[test]
fn a_marked_thread_counts_as_hle() {
    let mark = Mark {
        index: 1,
        caller: 0x1_4075_3d61,
    };
    let none = (0, 0);
    assert_eq!(
        Key::of(Some(mark), Place::Lifted(0x10), none),
        Key::Import(mark)
    );
    assert_eq!(Key::of(Some(mark), Place::Outside, none), Key::Import(mark));
    assert_eq!(Key::of(None, Place::Lifted(0x10), none), Key::Lifted(0x10));
    assert_eq!(Key::of(None, Place::Image(3), none), Key::Image(3));
    assert_eq!(Key::of(None, Place::Outside, (2, 5)), Key::Outside(2, 5));
}

#[test]
fn a_line_gives_the_kinds_and_the_top_places_most_first() {
    let symbols = Symbols::new(
        vec![(0x1000, "lx_dispatch".to_owned())],
        vec![(0x1000, 0x2000)],
    );
    let imports = names_of(&symbols);
    let mut modules = Modules::default();
    let ntdll = Loaded {
        base: 0x7ff0_0000,
        bytes: 0x1000,
        name: "ntdll.dll".to_owned(),
        path: String::new(),
    };
    let wait = || Exports::of(vec![(0x200, "NtWaitForSingleObject".to_owned())]);
    modules.update([ntdll], |_| wait());
    let names = Names {
        symbols: &symbols,
        imports: &imports,
        modules: &modules,
    };
    let yield_call = Mark {
        index: 1,
        caller: 0x1_4000_0abc,
    };
    let mut tally = Tally::default();
    for _ in 0..5 {
        tally.add(Key::Lifted(0x1_4074_9800));
    }
    for _ in 0..3 {
        tally.add(Key::Import(yield_call));
    }
    tally.add(Key::Image(0));
    let (module, export) = modules.place(0x7ff0_0210);
    tally.add(Key::Outside(module, export));
    assert_eq!(tally.samples(), 10);
    assert_eq!(tally.count(Key::Lifted(0x1_4074_9800)), 5);
    assert_eq!(
        tally.top(2),
        vec![
            (Key::Lifted(0x1_4074_9800), 5),
            (Key::Import(yield_call), 3)
        ]
    );
    assert_eq!(
        tally.line(104, 3, &names),
        "thread=104 samples=10 hle=3 (30.0%) lifted=5 (50.0%) runner=1 (10.0%) \
         outside=1 (10.0%); top: 5 50.0% f_140749800, 3 30.0% hle scePthreadYield from \
         140000abc, 1 10.0% runner lx_dispatch"
    );
    assert_eq!(
        label(Key::Outside(module, export), &names),
        "outside ntdll.dll!NtWaitForSingleObject",
        "named by its module and export"
    );
}
