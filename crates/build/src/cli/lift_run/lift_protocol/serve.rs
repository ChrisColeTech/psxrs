//! One import call answered by the host, however it came (a text request on the pipe, or a
//! thread's slot): the registry's call, with its traces, its progress count and its fault.

use std::time::Instant;

use os::{Backend, BoundCall, BoundImport, Registry, RegistryError, Value};

use super::context::Context;
use super::faults::Faults;
use super::sampler::marks;
use super::transit::{self, Step};
use super::{progress, trace};

/// Calls `import` (bound to `registry`) for `context`; the answer is the caller's to send.
pub(super) fn serve(
    context: &Context,
    import: &BoundImport,
    registry: &Registry,
    faults: &Faults,
) -> Result<Value, RegistryError> {
    transit::step(context.request(), Step::Worker);
    let (library, nid) = (import.module(), import.nid());
    let site = || trace::Site::of(context);
    if trace::imports()
        && matches!(
            nid,
            "6UgtwV+0zb4" | "9UK1vLZQft4" | "tn3VlD0hG60" | "WKAXJ4XBPQ4"
        )
    {
        trace::write(&trace::start_line(library, nid, &site()));
    }
    let start = Instant::now();
    let diagnostic =
        super::super::diagnostics::enter(context.thread(), context.index(), context.caller());
    let call = BoundCall {
        backend: Backend::Lift,
        thread: context.thread(),
        caller: context.caller(),
        args: context,
    };
    let result = registry.call_bound(import, call);
    let (took, thread) = (start.elapsed(), context.thread());
    transit::step(context.request(), Step::Called);
    if trace::imports() {
        trace::write(&trace::import_line(library, nid, &site(), &result));
    }
    let at = (thread, context.caller());
    progress::record((library, nid), at, context, &result, took);
    if trace::threads() && lifecycle_nid(nid) {
        trace::write(&trace::thread_line(nid, thread, &result));
    }
    if let Err(error) = &result {
        if let Some(call) = &diagnostic {
            call.error(error);
        }
        faults.record(library, nid, &site(), error);
    }
    marks::leave(thread);
    result
}

fn lifecycle_nid(nid: &str) -> bool {
    matches!(
        nid,
        "6UgtwV+0zb4" | "62KCwEMmzcM" | "aI+OeCz8xrQ" | "3PtV6p3QNX4" | "WKAXJ4XBPQ4"
    )
}
