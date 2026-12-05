fn main() {
    println!("cargo:rerun-if-changed=VERSION");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/psxrs.manifest");
    println!("cargo:rerun-if-env-changed=PSXRS_VERSION");
    let version = std::env::var("PSXRS_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::fs::read_to_string("VERSION").ok())
        .map(|v| v.trim().to_string())
        .unwrap_or_else(|| "0.0.0".into());
    println!("cargo:rustc-env=PSXRS_VERSION={version}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // only the psxrs binary carries the icon and manifest (the test helper does not need them)
        let compiled =
            embed_resource::compile_for("assets/app.rc", ["psxrs"], embed_resource::NONE)
                .manifest_optional();
        if let Err(error) = compiled {
            println!("cargo:warning=the icon and manifest were not embedded: {error}");
            std::process::exit(1);
        }
    }
}
