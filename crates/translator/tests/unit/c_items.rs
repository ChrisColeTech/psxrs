use super::*;
use crate::runtime_header;

const SOURCE: &[u8] = b"#include \"psxrs_cpu.h\"\nvoid f_1(Cpu *c){c->gpr[0]=lx_mask(8);}\n";

fn needed(header: &str, source: &[u8]) -> String {
    HeaderIndex::new(header).unwrap().needed(source)
}

#[test]
fn comments_and_whitespace_never_reach_a_key() {
    let header = runtime_header();
    let mut spaced = String::new();
    let mut continued = false;
    for line in header.lines() {
        if line.starts_with("static inline") && !continued {
            spaced.push_str("// a new comment; with { braces } and a '\n");
        }
        continued = line.ends_with('\\');
        let line = line.replace("static inline", "static \t inline");
        spaced.push_str(&line.replace("/*", "/* more words; { ' "));
        // a continued line keeps its backslash last
        spaced.push_str(if line.ends_with('\\') {
            "\n"
        } else {
            "  \t\n\n"
        });
    }
    assert_ne!(header, spaced);
    for source in [
        SOURCE,
        b"x lx_vec_logic lx_x87_store lx_cas16 LX_TAIL lx_fmadd213_ss y",
    ] {
        assert_eq!(needed(&header, source), needed(&spaced, source));
    }
}

#[test]
fn a_key_covers_what_its_source_uses_and_what_that_uses() {
    let text = needed(&runtime_header(), SOURCE);
    assert!(text.contains("lx_mask ( uint32_t w )"), "{text}");
    assert!(text.contains("typedef struct Cpu"), "Cpu, which f_1 names");
    assert!(
        text.contains("typedef struct LX_ALIGN32 Ymm"),
        "Ymm, which Cpu names"
    );
    assert!(!text.contains("lx_rcl"), "nothing names lx_rcl");
    assert!(!text.contains("lx_vec_logic"), "nothing names lx_vec_logic");
    let vector = needed(
        &runtime_header(),
        b"lx_vec_logic(c,LX_VXOR,1,2,0,3,0,16,1);",
    );
    assert!(
        vector.contains("lx_vec_get ("),
        "lx_vec_logic reads through lx_vec_get"
    );
    assert!(
        vector.contains("lx_guest_read ("),
        "and lx_vec_get through lx_guest_read"
    );
}

#[test]
fn a_changed_helper_changes_only_the_keys_of_its_users() {
    let header = runtime_header();
    let changed = header.replace(
        "n%=w; return n?((v<<n)|(v>>(w-n)))&m:v&m;",
        "n%=w; return 0;",
    );
    assert_ne!(header, changed, "lx_rol's body");
    assert_eq!(needed(&header, SOURCE), needed(&changed, SOURCE));
    let user = b"c->gpr[0]=lx_rol(c->gpr[0],3,64);";
    assert_ne!(needed(&header, user), needed(&changed, user));
}

#[test]
fn a_new_helper_changes_no_key_until_something_uses_it() {
    let header = runtime_header();
    let grown =
        format!("{header}\nstatic inline uint64_t lx_new_form(uint64_t v){{return v+1;}}\n");
    assert_eq!(needed(&header, SOURCE), needed(&grown, SOURCE));
    assert!(needed(&grown, b"lx_new_form(1)").contains("lx_new_form"));
}

#[test]
fn every_function_and_top_level_macro_of_the_header_is_found_by_name() {
    let header = runtime_header();
    let index = HeaderIndex::new(&header).unwrap();
    let defined: BTreeSet<&str> = index
        .items
        .iter()
        .flat_map(|item| &item.defines)
        .map(String::as_str)
        .collect();
    let mut missing = Vec::new();
    for line in header.lines() {
        let name = line
            .strip_prefix("static inline ")
            .and_then(|rest| rest.split('(').next())
            .and_then(|head| head.split_whitespace().last());
        if let Some(name) = name.map(|name| name.trim_start_matches('*'))
            && !defined.contains(name)
        {
            missing.push(name.to_owned());
        }
    }
    // inside a macro that pastes names: not top-level functions of their own
    missing.retain(|name| !name.contains("##"));
    assert!(missing.is_empty(), "{missing:?}");
    for name in [
        "LX_TAIL",
        "LX_ALIGN32",
        "LX_MEMORY_BASE",
        "LX_OUTSIDE",
        "LX_X87_CONSTANT",
    ] {
        assert!(defined.contains(name), "{name}");
    }
    // a macro whose text pastes names (`##`) has no name a source could reach: every key has it
    let pasted = index
        .items
        .iter()
        .find(|item| key_text(item).contains("LX_DEFINE_ACCESS("));
    assert!(pasted.is_some_and(|item| item.defines.is_empty()));
}

#[test]
fn items_made_by_macros_are_in_every_key() {
    let text = needed(&runtime_header(), SOURCE);
    assert!(text.contains("LX_DEFINE_BIN ( add , ps"), "{text}");
    assert!(
        text.contains("# define LX_DEFINE_BIN( TAG"),
        "and the macro that makes them"
    );
}

#[test]
fn tokens_keep_what_whitespace_cannot_change() {
    let both = |left: &str, right: &str| {
        let a = HeaderIndex::new(left).unwrap();
        let b = HeaderIndex::new(right).unwrap();
        (a.needed(b"x"), b.needed(b"x"))
    };
    let (and, address) = both("int x = a&&b;\n", "int x = a & &b;\n");
    assert_ne!(and, address);
    let (function, object) = both("#define x(a) a\n", "#define x (a) a\n");
    assert_ne!(function, object);
    let (one, two) = both("int x = 1e+5;\n", "int x = 1e + 5;\n");
    assert_ne!(one, two, "a number's exponent sign is part of the number");
    let (string, spaced) = both("const char*x=\"a  b\";\n", "const char*x=\"a b\";\n");
    assert_ne!(string, spaced, "a literal is kept as written");
}

#[test]
fn names_of_declarations_and_definitions() {
    let index = HeaderIndex::new(
        "typedef void (*GuestFn)(Cpu *);\nenum { LX_A=1, LX_B };\n\
         __attribute__((visibility(\"hidden\"))) extern const uint64_t lx_p, lx_q;\n\
         __attribute__((cold)) int lx_r(Cpu *c,uint64_t s);\n\
         static const uint8_t LX_T[2]={1,2};\nstatic inline int lx_s(int a){return a;}\n",
    )
    .unwrap();
    let names: Vec<Vec<String>> = index
        .items
        .iter()
        .map(|item| item.defines.clone())
        .collect();
    let expected = [
        vec!["GuestFn"],
        vec!["LX_A", "LX_B"],
        vec!["lx_p", "lx_q"],
        vec!["lx_r"],
        vec!["LX_T"],
        vec!["lx_s"],
    ];
    let expected: Vec<Vec<String>> = expected
        .iter()
        .map(|one| one.iter().map(|name| (*name).to_owned()).collect())
        .collect();
    assert_eq!(names, expected);
    assert!(index.items[5].function && !index.items[3].function);
}

#[test]
fn a_header_that_does_not_close_its_braces_is_refused() {
    assert!(HeaderIndex::new("static inline int f(void){ return 0;\n").is_err());
    assert!(HeaderIndex::new("int x; }\n").is_err());
    assert!(HeaderIndex::new("/* never closed\n").is_err());
}
