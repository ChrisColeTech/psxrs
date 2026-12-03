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
    assert_eq!(Key::of(Some(mark), Place::Lifted(0x10)), Key::Import(mark));
    assert_eq!(Key::of(Some(mark), Place::Outside), Key::Import(mark));
    assert_eq!(Key::of(None, Place::Lifted(0x10)), Key::Lifted(0x10));
    assert_eq!(Key::of(None, Place::Image(3)), Key::Image(3));
    assert_eq!(Key::of(None, Place::Outside), Key::Outside);
}

#[test]
fn a_line_gives_the_kinds_and_the_top_places_most_first() {
    let symbols = Symbols::new(
        vec![(0x1000, "lx_dispatch".to_owned())],
        vec![(0x1000, 0x2000)],
    );
    let imports = names_of(&symbols);
    let names = Names {
        symbols: &symbols,
        imports: &imports,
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
    tally.add(Key::Outside);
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
}
