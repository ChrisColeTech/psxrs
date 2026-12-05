//! W-ABI's guard: an object's key changes only when the C compiled into it changes. A comment or
//! a space in the header, an out-of-line helper's body, the runner, the runtime's values or the
//! compiler's install folder change no key; an inline helper changes only its users' keys.

use std::path::{Path, PathBuf};

use translator::HeaderIndex;

use super::key;
use crate::lift::model::LiftError;
use crate::lift::toolchain::identity_of;

const INTEGER: &str = "#include \"psxrs_cpu.h\"\nvoid f_1000(Cpu *c){LazyFlags F={0};\
uint64_t a=lx_load(c,c->gpr[4],8);lx_flags_new(&F,LX_ADD,64,a,1,a+1,0x8d5);\
if(lx_cond(&F,LX_E)){c->rip=a;LX_TAIL return lx_dispatch(c);}lx_store(c,8,8,a);}\n";
const CRYPTO: &str = "#include \"psxrs_cpu.h\"\nvoid f_2000(Cpu *c){\
lx_vec_aes(c,1,2,0,3,0,16,0,0,0);lx_x87_sine(c,1);}\n";
const ROTATE: &str =
    "#include \"psxrs_cpu.h\"\nvoid f_3000(Cpu *c){c->gpr[0]=lx_rol(c->gpr[0],3,64);}\n";

fn sources(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let root = std::env::temp_dir().join(format!("psxrs-keys-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let mut paths = Vec::new();
    for (file, text) in [
        ("chunk_00000.c", INTEGER),
        ("chunk_00001.c", CRYPTO),
        ("chunk_00002.c", ROTATE),
    ] {
        std::fs::write(root.join(file), text).unwrap();
        paths.push(root.join(file));
    }
    (root, paths)
}

fn keys(paths: &[PathBuf], identity: &str, header: &str) -> Vec<String> {
    let index = HeaderIndex::new(header).unwrap();
    paths
        .iter()
        .map(|path| key(path, identity, &index).unwrap())
        .collect()
}

fn package() -> String {
    crate::lift::generate::package_header().unwrap()
}

#[test]
fn comments_and_spaces_in_the_header_change_no_key() {
    let (root, paths) = sources("comments");
    let header = package();
    let mut spaced = String::from("/* a comment; { */\n\n");
    for line in header.lines() {
        // a directive keeps its spaces: `#define X (a)` is not `#define X(a)`
        match line.starts_with('#') {
            true => spaced.push_str(line),
            false => spaced.push_str(&line.replace(" ( ", "(").replace(" ) ", ")")),
        }
        spaced.push_str(if line.ends_with('\\') {
            "\n"
        } else {
            "   // more\n\t\n"
        });
    }
    assert_ne!(header, spaced);
    assert_eq!(
        keys(&paths, "clang", &header),
        keys(&paths, "clang", &spaced)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn out_of_line_bodies_the_runner_and_the_runtime_are_in_no_key() {
    let (root, paths) = sources("runtime");
    let header = package();
    // the header names an out-of-line helper only by its prototype
    assert!(header.contains("void lx_vec_aes ( Cpu * c ,") && !header.contains("lx_aes_round ( a"));
    // nothing of the runner or the runtime is an input of `key`: compile both, any space
    let before = keys(&paths, "clang", &header);
    let runtime = crate::lift::runtime::source(relinker::GuestSpace::default()).unwrap();
    let other = crate::lift::runtime::source(relinker::constants::GUEST_PS5).unwrap();
    assert_ne!(runtime, other, "the values differ");
    assert!(
        runtime.contains("lx_aes_round ( a"),
        "the body is in the runtime"
    );
    assert_eq!(before, keys(&paths, "clang", &header));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_inline_helper_changes_only_its_users_keys() {
    let (root, paths) = sources("inline");
    let header = package();
    let changed = header.replace(
        "n %= w ; return n ? ( ( v << n ) | ( v >> ( w - n ) ) ) & m : v & m ;",
        "return 0 ;",
    );
    assert_ne!(header, changed, "lx_rol's body");
    let (before, after) = (
        keys(&paths, "clang", &header),
        keys(&paths, "clang", &changed),
    );
    assert_eq!(
        before[..2],
        after[..2],
        "f_1000 and f_2000 do not use lx_rol"
    );
    assert_ne!(before[2], after[2], "f_3000 does");
    // and an object's key still covers its own source, the flags' compiler and the ABI
    assert_ne!(before[0], keys(&paths, "clang 2", &header)[0]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_compiler_in_another_folder_is_the_same_compiler() {
    let version = |dir: &str| {
        format!(
            "clang version 23.1.5 (x)\nTarget: x86_64-w64-windows-gnu\nThread model: posix\n\
             InstalledDir: {dir}/bin\nConfiguration file: {dir}/bin/x86_64-w64-windows-gnu.cfg\n"
        )
    };
    let read = |common: &'static str| {
        move |path: &str| -> Result<Vec<u8>, LiftError> {
            let name = Path::new(path)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            Ok(match name.as_str() {
                "x86_64-w64-windows-gnu.cfg" => {
                    b"-target x86_64-w64-mingw32\n@mingw32-common.cfg\n".to_vec()
                }
                "mingw32-common.cfg" => common.as_bytes().to_vec(),
                _ => return Err(LiftError(format!("{path}: not found"))),
            })
        }
    };
    let here = identity_of(&version("D:/a/llvm-mingw"), read("-rtlib=compiler-rt\n")).unwrap();
    let there = identity_of(&version("E:/b/llvm"), read("-rtlib=compiler-rt\n")).unwrap();
    assert_eq!(here, there);
    assert!(!here.contains("llvm-mingw"), "{here}");
    let flags = identity_of(&version("E:/b/llvm"), read("-rtlib=libgcc\n")).unwrap();
    assert_ne!(
        here, flags,
        "an included configuration file's flags are the compiler's"
    );
}
