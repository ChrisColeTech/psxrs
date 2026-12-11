//! What a package compiles its lifted code against (W-ABI): `psxrs_cpu.h`, with the helpers
//! that hot code needs inline, and `psxrs_runtime.c`, the out-of-line helpers' bodies. The
//! runtime is compiled at every link and relink, so a fix to one of its helpers is a relink.
//! Which helpers are out of line was measured (docs/waves/ABI.md "Inline or out of line").

use crate::c_items::{HeaderIndex, Item};

/// The version of the contract between lifted objects and what they are linked with (`Cpu`'s
/// layout, the helpers' signatures, the link-time values). Raising it rebuilds every object.
pub const ABI_VERSION: u32 = 3;

/// Out of line: rare work that costs far more than a call (the x87 transcendentals, saved FPU
/// states, the portable crypto rounds, string compares, segment registers) and paths x86 never
/// takes (the generic ones the fast ones replace). Forms whose arguments fold to constants stay
/// inline; out of line, `vcvtph2ps` went from 2.1 to 9.7 ns, `rcpss` 0.6 to 8.9, `dpps` 6.7 to
/// 19.2, `fst m32` 3.1 to 6.7 and `fadd st` 30.9 to 37.5 (a `long double` passed in memory).
pub const OUT_OF_LINE: [&str; 33] = [
    // c_x87.rs
    "lx_x87_env_put",
    "lx_x87_env_get",
    "lx_x87_env",
    "lx_x87_stack",
    "lx_x87_state",
    "lx_fxstate",
    // c_x87_math.rs
    "lx_x87_sqrt",
    "lx_x87_scale",
    "lx_x87_extract",
    "lx_x87_remainder",
    "lx_x87_trig",
    "lx_x87_sine",
    // c_crypto.rs
    "lx_gf2",
    "lx_gfm",
    "lx_aes_mix",
    "lx_aes_round",
    "lx_vec_aes",
    "lx_vec_aesimc",
    "lx_vec_aeskeygen",
    "lx_vec_clmul",
    "lx_rol32",
    "lx_vec_sha1rnds4",
    "lx_vec_sha1nexte",
    "lx_vec_sha1msg",
    "lx_ror32",
    "lx_vec_sha256rnds2",
    "lx_sha256_s0",
    "lx_sha256_s1",
    "lx_vec_sha256msg",
    // c_remaining.rs
    "lx_pcmpstr",
    "lx_segment_selector",
    // x86 never takes these: c_convert.rs and c_permute.rs's portable rounding. `lx_vec_fp` is
    // inline: arm64 takes it for every vector FP form, each form's own copy (`c_fp_fast.rs`).
    "lx_vec_fma",
    "lx_vec_round",
];

/// `psxrs_cpu.h` for a package: the out-of-line helpers as prototypes.
pub fn package_header() -> Result<String, String> {
    header_of(&crate::runtime_header())
}

/// `psxrs_runtime.c` without the package's values: the out-of-line helpers' bodies, inside the
/// header's conditionals.
pub fn package_runtime() -> Result<String, String> {
    runtime_of(&crate::runtime_header())
}

fn header_of(standalone: &str) -> Result<String, String> {
    let index = HeaderIndex::new(standalone)?;
    check(&index)?;
    let mut out = format!("#pragma once\n#define LX_ABI_VERSION {ABI_VERSION}\n");
    for item in &index.items {
        out.push_str(&match out_of_line(item) {
            true => prototype(item),
            false => c_text(item, false),
        });
    }
    Ok(out)
}

fn runtime_of(standalone: &str) -> Result<String, String> {
    let index = HeaderIndex::new(standalone)?;
    check(&index)?;
    // `lx_pcmpstr`'s generic body is defined under another name, and the instruction's own
    // follows (`c_pcmpstr.rs`): text of the runtime alone, so no lifted object's key changes.
    let mut out = String::from("#include \"psxrs_cpu.h\"\n#define lx_pcmpstr lx_pcmpstr_generic\n");
    for item in &index.items {
        let conditional = item.lines[0].directive.as_deref().is_some_and(|text| {
            let word = text.trim_start_matches('#').trim_start();
            ["if", "ifdef", "ifndef", "elif", "else", "endif"]
                .iter()
                .any(|start| word.split_whitespace().next() == Some(start))
        });
        if conditional {
            out.push_str(&c_text(item, false));
        } else if out_of_line(item) && item.function {
            out.push_str(&c_text(item, true));
        }
    }
    out.push_str("#undef lx_pcmpstr\n");
    out.push_str(&crate::c_pcmpstr::runtime());
    Ok(out)
}

/// Every listed helper is a function of the header, defined once on each side of a conditional.
fn check(index: &HeaderIndex) -> Result<(), String> {
    for name in OUT_OF_LINE {
        let defined = index.items.iter().filter(|item| item.function);
        if !defined
            .into_iter()
            .any(|item| item.defines.iter().any(|one| one == name))
        {
            return Err(format!(
                "{name} is listed out of line but the header defines no such function"
            ));
        }
    }
    Ok(())
}

fn out_of_line(item: &Item) -> bool {
    item.lines[0].directive.is_none()
        && item
            .defines
            .iter()
            .any(|name| OUT_OF_LINE.contains(&name.as_str()))
}

/// The item as C: each directive as written, code tokens a space apart. `external` drops the
/// `static` and `inline` before a function's body.
fn c_text(item: &Item, external: bool) -> String {
    let mut out = String::new();
    let mut header = true;
    for line in &item.lines {
        if let Some(text) = &line.directive {
            out.push_str(text);
            out.push('\n');
            continue;
        }
        let mut words = Vec::new();
        for token in &line.tokens {
            header &= token != "{";
            if !(external && header && (token == "static" || token == "inline")) {
                words.push(token.as_str());
            }
        }
        out.push_str(&words.join(" "));
        out.push('\n');
    }
    out
}

/// A function's or a declaration's prototype, with external linkage.
fn prototype(item: &Item) -> String {
    let tokens = item.lines.iter().flat_map(|line| &line.tokens);
    let head = tokens.take_while(|token| *token != "{" && *token != ";");
    let words: Vec<&str> = head
        .map(String::as_str)
        .filter(|token| *token != "static" && *token != "inline")
        .collect();
    format!("{};\n", words.join(" "))
}

#[cfg(test)]
#[path = "../tests/unit/c_runtime.rs"]
mod tests;
