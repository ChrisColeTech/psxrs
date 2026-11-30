#![allow(clippy::unwrap_used)]

use translator::{DecodedFunction, EmitOptions, decode_function, emit_chunks};

/// `count` functions of `nops` NOPs and a RET each, laid out one after another from 0x10000.
fn functions(sizes: &[usize]) -> Vec<DecodedFunction> {
    let mut start = 0x10000u64;
    sizes
        .iter()
        .map(|nops| {
            let mut bytes = vec![0x90u8; *nops];
            bytes.push(0xc3);
            let end = start + bytes.len() as u64;
            let function = decode_function(format!("f{start:x}"), &bytes, start, end).unwrap();
            start = end + 0x10;
            function
        })
        .collect()
}

fn options(chunk_bytes: usize, big_function_bytes: usize) -> EmitOptions {
    EmitOptions {
        functions_per_chunk: 3000,
        chunk_bytes,
        big_function_bytes,
        declarations_per_chunk: false,
        ..EmitOptions::default()
    }
}

fn starts(chunks: &[translator::Chunk]) -> Vec<u64> {
    chunks
        .iter()
        .flat_map(|chunk| chunk.functions.clone())
        .collect()
}

#[test]
fn chunks_close_before_the_byte_budget() {
    let functions = functions(&[10; 40]);
    let one = emit_chunks(&functions[..1], &options(0, 0)).unwrap()[0]
        .c
        .len();
    let budget = one * 5;
    let chunks = emit_chunks(&functions, &options(budget, 0)).unwrap();
    assert!(chunks.len() >= 8, "{} chunks", chunks.len());
    for chunk in &chunks {
        assert!(
            chunk.c.len() <= budget + 64,
            "chunk {} is {}",
            chunk.number,
            chunk.c.len()
        );
    }
    let expected: Vec<u64> = functions.iter().map(|function| function.start).collect();
    assert_eq!(starts(&chunks), expected);
    let numbers: Vec<usize> = chunks.iter().map(|chunk| chunk.number).collect();
    assert_eq!(numbers, (0..chunks.len()).collect::<Vec<_>>());
}

#[test]
fn a_big_function_gets_a_chunk_of_its_own() {
    let functions = functions(&[5, 5, 4000, 5, 5]);
    let big = emit_chunks(&functions[2..3], &options(0, 0)).unwrap()[0]
        .c
        .len();
    let chunks = emit_chunks(&functions, &options(1 << 20, big / 2)).unwrap();
    let groups: Vec<usize> = chunks.iter().map(|chunk| chunk.functions.len()).collect();
    assert_eq!(groups, vec![2, 1, 2]);
    assert_eq!(chunks[1].functions, vec![functions[2].start]);
}

#[test]
fn a_function_over_the_budget_is_still_emitted_alone() {
    let functions = functions(&[400, 5]);
    let chunks = emit_chunks(&functions, &options(100, 0)).unwrap();
    let groups: Vec<usize> = chunks.iter().map(|chunk| chunk.functions.len()).collect();
    assert_eq!(groups, vec![1, 1]);
}

#[test]
fn zero_budget_keeps_count_grouping_and_identical_c() {
    let functions = functions(&[3; 10]);
    let counted = EmitOptions {
        functions_per_chunk: 4,
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions, &counted).unwrap();
    let groups: Vec<usize> = chunks.iter().map(|chunk| chunk.functions.len()).collect();
    assert_eq!(groups, vec![4, 4, 2]);
    for chunk in &chunks {
        assert!(
            chunk
                .c
                .starts_with("#include \"psxrs_cpu.h\"\n\nvoid f_10000(Cpu *c);\n")
        );
        assert_eq!(chunk.c.matches("(Cpu *c) {").count(), chunk.functions.len());
    }
}
