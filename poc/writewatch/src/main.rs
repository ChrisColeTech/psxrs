//! W-WRITEWATCH's proof of concept (docs/waves/READS.md): can the host skip reading guest memory
//! that Windows' write watch says is unchanged, and stay exact?
//!
//! `writewatch probe` | `cost [writers]` | `race <seconds> <pages> <writers> <kind> <jitter>
//! <resetters> <host writers> <trim every> <exact|read-first|drop-report>` | `matrix <seconds>`.

mod cost;
mod guest;
mod host;
mod host_writers;
mod kinds;
mod matrix;
mod probe;
mod probe_pages;
mod race;
mod shared;
mod sys;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let rest = arguments.get(1..).unwrap_or(&[]);
    let code = match arguments.first().map(String::as_str) {
        Some("guest") => guest::main(rest),
        Some("probe") => report(probe::run().map(|pass| println!("probe: {}", verdict(pass)))),
        Some("cost") => {
            let writers = rest.first().and_then(|text| text.parse().ok()).unwrap_or(0);
            report(cost::run(writers))
        }
        Some("race") => report(matrix::one(rest)),
        Some("matrix") => {
            let seconds = rest
                .first()
                .and_then(|text| text.parse().ok())
                .unwrap_or(10.0);
            report(matrix::all(seconds))
        }
        _ => {
            eprintln!("usage: writewatch probe | cost [writers] | race ... | matrix <seconds>");
            2
        }
    };
    std::process::exit(code);
}

fn verdict(pass: bool) -> &'static str {
    if pass { "PASS" } else { "FAIL" }
}

fn report(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("writewatch: {error}");
            1
        }
    }
}
