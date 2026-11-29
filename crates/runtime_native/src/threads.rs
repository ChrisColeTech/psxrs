use std::collections::BTreeMap;
use std::sync::Arc;

use crate::RuntimeError;
use crate::constants::{MAX_GUEST_STACK, MIN_GUEST_STACK};

pub(crate) const RETURN_SENTINEL: u64 = 0x5254_4E53_454E_544C;

#[derive(Debug)]
pub(crate) struct GuestThread {
    pub id: usize,
    pub tcb: Vec<u64>,
    pub module_tls: BTreeMap<String, Vec<u8>>,
    pub trace: Vec<String>,
}

impl GuestThread {
    fn new(id: usize, modules: &[String]) -> Self {
        let module_tls = modules
            .iter()
            .map(|name| (name.clone(), vec![0; 64]))
            .collect();
        Self {
            id,
            tcb: vec![0; 16],
            module_tls,
            trace: Vec::new(),
        }
    }
}

pub(crate) struct GuestThreadResult {
    pub id: usize,
    pub sentinel: u64,
    pub trace: Vec<String>,
}

pub(crate) type ThreadBody =
    Arc<dyn Fn(&mut GuestThread) -> Result<(), RuntimeError> + Send + Sync>;

pub(crate) fn run(
    count: usize,
    stack_size: usize,
    modules: &[String],
    body: ThreadBody,
) -> Result<Vec<GuestThreadResult>, RuntimeError> {
    if count == 0 {
        return Err(RuntimeError::new(
            "guest threads",
            "count",
            "must not be zero",
        ));
    }
    if !(MIN_GUEST_STACK..=MAX_GUEST_STACK).contains(&stack_size) {
        return Err(RuntimeError::new(
            "guest thread stack",
            stack_size.to_string(),
            format!("outside {MIN_GUEST_STACK}..={MAX_GUEST_STACK}"),
        ));
    }
    let mut handles = Vec::with_capacity(count);
    for id in 0..count {
        let names = modules.to_vec();
        let body = Arc::clone(&body);
        let handle = std::thread::Builder::new()
            .name(format!("psxrs-guest-{id}"))
            .stack_size(stack_size)
            .spawn(move || {
                let mut guest = GuestThread::new(id, &names);
                guest.trace.push(format!("thread:{id}:start"));
                body(&mut guest)?;
                guest.trace.push(format!("thread:{id}:return"));
                Ok::<GuestThreadResult, RuntimeError>(GuestThreadResult {
                    id,
                    sentinel: RETURN_SENTINEL,
                    trace: guest.trace,
                })
            })
            .map_err(|error| {
                RuntimeError::new("guest thread", id.to_string(), error.to_string())
            })?;
        handles.push(handle);
    }
    let mut results = Vec::with_capacity(count);
    let mut first_error = None;
    for handle in handles {
        match handle.join() {
            Ok(Ok(result)) if result.sentinel == RETURN_SENTINEL => results.push(result),
            Ok(Ok(result)) => {
                first_error.get_or_insert_with(|| {
                    RuntimeError::new(
                        "guest thread",
                        result.id.to_string(),
                        "return sentinel was not reached",
                    )
                });
            }
            Ok(Err(error)) => {
                first_error.get_or_insert(error);
            }
            Err(_) => {
                first_error.get_or_insert_with(|| {
                    RuntimeError::new("guest thread", "join", "host thread panicked")
                });
            }
        }
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    results.sort_by_key(|result| result.id);
    Ok(results)
}
