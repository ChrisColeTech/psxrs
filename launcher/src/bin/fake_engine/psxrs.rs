//! The fake engine's psxrs-build answers besides `build`, as docs/03 says: `doctor` (both checks
//! pass; one fails when `FAKE_DOCTOR_FAIL` is set), `info <source> --icon <png>` (the title is the
//! source's file name, the icon a copy of `<source>.png` when there is one), and unless it is an
//! old one (`old()`), `contract` and `relink`.

use std::path::Path;

pub fn main(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("doctor") => doctor(),
        Some("info") => info(args),
        Some("contract") if !old() => {
            println!("psxrs launcher contract: docs/03-LAUNCHER-CONTRACT.md");
            println!("info <source> --icon <png>");
            println!("build <source> --outdir <dir> -o <name> --jobs <n> --machine");
            println!("relink --outdir <dir> -o <name> --machine\ndoctor");
            0
        }
        Some("relink") if !old() => relink(args),
        Some(verb @ ("contract" | "relink")) => {
            eprintln!("psxrs-build: unknown verb {verb}");
            2
        }
        _ => {
            eprintln!("usage: psxrs-build <verb> [arguments]");
            2
        }
    }
}

fn doctor() -> i32 {
    println!("ok   compiler (lift builds): llvm-mingw clang (fake)");
    if std::env::var("FAKE_DOCTOR_FAIL").is_ok() {
        println!("FAIL free memory for compilers: 1.0 GB (fake)");
        return 1;
    }
    println!("ok   free memory for compilers: 48.0 GB (fake)");
    0
}

/// A psxrs-build from before `relink`: a file named `old` is beside this copy.
fn old() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("old").exists())
}

/// As psxrs-build: the player replaced, the image linked. An image that is not the fake build's is
/// refused as needing a full build, and nothing changes.
fn relink(args: &[String]) -> i32 {
    let (Some(dir), Some(name)) = (
        super::arg_after(args, "--outdir"),
        super::arg_after(args, "-o"),
    ) else {
        return 2;
    };
    let root = Path::new(&dir);
    let image = root.join(format!("{name}_data")).join("lift-image.exe");
    if !std::fs::read(&image).is_ok_and(|bytes| bytes == b"fake image") {
        let why = format!(
            "Cannot relink {name}: its objects no longer match. Build the game in full once"
        );
        eprintln!("psxrs-build: {why}");
        println!("@result\terror\t{why}");
        return 1;
    }
    eprintln!("@progress\tlink\t0\t1\n@progress\tlink\t1\t1");
    println!("lift-image.exe: linked with this runner from kept objects: 3");
    let player = root.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let made = std::fs::write(&player, b"relinked player").is_ok();
    println!("@result\tok\t{}", player.display());
    if made { 0 } else { 1 }
}

fn info(args: &[String]) -> i32 {
    let Some(source) = args.get(1) else { return 2 };
    let title = Path::new(source)
        .file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().into_owned());
    println!("console: PS4\ntitle id: CUSA00001\ntitle: {title} (fake)\nversion: 01.00");
    if let Some(icon) = super::arg_after(args, "--icon") {
        let Ok(png) = std::fs::read(format!("{source}.png")) else {
            eprintln!("psxrs-build: {source}: no icon0.png");
            return 1;
        };
        if std::fs::write(&icon, png).is_err() {
            return 1;
        }
        println!("icon: {icon}");
    }
    0
}
