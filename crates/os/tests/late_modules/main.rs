//! Modules a title loads while it runs, over a title whose start and stop routines are the test's
//! own. They run on new threads, as a guest call's do, and can call the functions themselves.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
#[path = "../support/vec_memory.rs"]
mod vec_memory;

mod calls;
mod refusals;
mod title;
mod waits;
