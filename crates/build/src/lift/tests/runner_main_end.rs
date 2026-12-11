#![allow(clippy::expect_used)]
//! How the macOS runner's main thread ends (`runner_macos_c`: `lx_ending` in `TRANSPORT`,
//! `report_main` in `FAULT`), compiled by Apple clang inside a harness and run. A quit's
//! lifecycle stop ends main through `lx_ending`: the host ended the run, main did not halt by
//! itself, and no "lift thread halted" report is made (FAULT-FL: every First Light walk whose
//! main thread reached an import after the quit printed one, at `rip=7fff000000000048`, and
//! failed on it). A halt main meets by itself is still reported, also while the run is ending
//! because of another thread.

use std::process::Command;

const HARNESS: &str = r#"#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef struct{int halted;unsigned unsupported_class;}Cpu;
static volatile int lifecycle_fault;static _Thread_local uint64_t thread_id=1;
static uint64_t current_thread_id(void){return thread_id;}
static void report_thread(const char*what,uint64_t id,Cpu*c){
 printf("%s %llu class %u\n",what,(unsigned long long)id,c->unsupported_class);}
@ENDING@
@REPORT@
static void*other(void*value){thread_id=2;lx_ending(value);printf("not parked\n");return 0;}
int main(int argc,char**argv){Cpu c={0,0},spawned={0,0};const char*how=argc>1?argv[1]:"";
 if(!strcmp(how,"host"))lx_ending(&c);
 if(!strcmp(how,"other")){pthread_t t;pthread_create(&t,0,other,&spawned);pthread_join(t,0);}
 if(!strcmp(how,"self")||!strcmp(how,"other")){c.halted=1;c.unsupported_class=6;}
 report_main(&c);printf("halted %d ending %d\n",c.halted,lifecycle_fault);return 0;}
"#;

/// The text from `start` up to `end`.
fn part<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).expect("start");
    &text[from..from + text[from..].find(end).expect("end")]
}

/// The harness, compiled; `None` without Apple clang.
fn build() -> Option<std::path::PathBuf> {
    let found = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .ok()?;
    if !found.status.success() {
        return None;
    }
    let ending = part(
        super::super::TRANSPORT,
        "static void lx_park(void)",
        "/* Where a nonlocal transfer",
    );
    let report = part(
        super::FAULT,
        "static void report_main(",
        "/* A guest window fault",
    );
    let name = format!("psxrs-runner-main-end-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let (source, program) = (dir.join("end.c"), dir.join("end"));
    let text = HARNESS
        .replace("@ENDING@", ending)
        .replace("@REPORT@", report);
    std::fs::write(&source, text).expect("harness source");
    let compiled = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-o"])
        .args([&program, &source])
        .status()
        .expect("xcrun clang");
    assert!(compiled.success(), "the runner's ending text compiles");
    Some(dir)
}

fn run(dir: &std::path::Path, how: &str) -> String {
    let output = Command::new(dir.join("end"))
        .arg(how)
        .output()
        .expect("the harness runs");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("text")
}

#[test]
fn main_ended_by_the_host_is_not_reported_as_halted() {
    let Some(dir) = build() else {
        return;
    };
    let cases = [
        // The quit: main's import was answered "end the run".
        ("host", "halted 1 ending 1\n"),
        // Main halted by itself: reported, as before.
        ("self", "halted 1 class 6\nhalted 1 ending 0\n"),
        // Another thread's import ended the run (it parks); main's own halt is still reported.
        ("other", "halted 1 class 6\nhalted 1 ending 1\n"),
        ("", "halted 0 ending 0\n"),
    ];
    let outputs: Vec<String> = cases.iter().map(|(how, _)| run(&dir, how)).collect();
    std::fs::remove_dir_all(&dir).expect("remove the scratch folder");
    for ((how, expected), out) in cases.iter().zip(&outputs) {
        assert_eq!(out, expected, "case {how:?}");
    }
}

/// `lx_runner_run` reports main through `report_main` alone.
#[test]
fn the_run_reports_main_through_the_guarded_report() {
    assert!(super::MAIN.contains("run_at(&c,c.rip);\n report_main(&c);"));
    assert!(!super::MAIN.contains("report_thread(\"halted\",1"));
}
