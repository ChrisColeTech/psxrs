//! What a piece of generated C does with the lazy flags `F` (`flag_live.rs`).

use crate::flags::{ALL, CF, OF, PF, SF, ZF};

/// The flags a condition code reads (`LX_E`, …, `flags.rs`, `c_header.rs`).
pub fn condition_reads(code: &str) -> u64 {
    match code {
        "LX_O" | "LX_NO" => OF,
        "LX_B" | "LX_AE" => CF,
        "LX_E" | "LX_NE" => ZF,
        "LX_BE" | "LX_A" => CF | ZF,
        "LX_S" | "LX_NS" => SF,
        "LX_P" | "LX_NP" => PF,
        "LX_L" | "LX_GE" => SF | OF,
        "LX_LE" | "LX_G" => ZF | SF | OF,
        _ => ALL,
    }
}

/// Where the call whose arguments start `text` closes: the first `)` not matched inside it.
fn closing(text: &str) -> usize {
    let mut depth = 0usize;
    for (at, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => return at,
            ')' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// The last top-level argument of a call's argument text.
fn last_argument(arguments: &str) -> &str {
    let mut depth = 0usize;
    let mut start = 0;
    for (at, character) in arguments.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    arguments[start..].trim()
}

/// The flags the code's `lx_cond` calls read, the mask of its one `lx_flags` call, and whether it
/// touches `F` in any other way (then it reads them all).
pub fn scan(code: &str) -> (u64, Option<u64>, bool) {
    let mut reads = 0;
    let mut rest = code.to_owned();
    while let Some(at) = rest.find("lx_cond(&F,") {
        let after = &rest[at + "lx_cond(&F,".len()..];
        let end = closing(after);
        reads |= condition_reads(after[..end].trim());
        rest = format!("{}{}", &rest[..at], &after[end..]);
    }
    let mut record = None;
    // A record under a condition (a shift by a count that may be 0) may leave the flags as they
    // were, so it defines nothing for sure: it stays as it is, and reads them all.
    let branches = [
        "if(", "if (", "while", "for(", "for (", "switch", "goto", "break",
    ];
    let conditional = branches.iter().any(|word| rest.contains(word));
    if !conditional && rest.matches("lx_flags(&F,").count() == 1 {
        let at = rest.find("lx_flags(&F,").unwrap_or(0);
        let after = &rest[at + "lx_flags(&F,".len()..];
        let end = closing(after);
        let mask = last_argument(&after[..end]).parse::<u64>().ok();
        if let Some(mask) = mask.filter(|mask| mask & !ALL == 0) {
            record = Some(mask);
            rest = format!("{}{}", &rest[..at], &after[end..]);
        }
    }
    let other = rest.contains("&F") || rest.contains("F.");
    (reads, record, other)
}
