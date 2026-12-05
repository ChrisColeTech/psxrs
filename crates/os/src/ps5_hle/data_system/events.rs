//! The contexts, events and property objects of the data system, with the library's checks.
//! An event and the property handle its creation gave share one set of properties; they live
//! until both are gone.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::RegistryError;

pub(super) const INVALID_ARGUMENT: u64 = 0x8055_3102;
const INVALID_CONTEXT: u64 = 0x8055_3104;
const CONTEXTS_FULL: u64 = 0x8055_3105;
const INVALID_USER: u64 = 0x8055_310a;
const NOT_REGISTERED: u64 = 0x8055_3120;
const ALREADY_REGISTERED: u64 = 0x8055_3121;
const CONTEXTS: usize = 8;
/// Events and property objects have handles of their own kind (the reference's bases).
const EVENT: u64 = 0xe000_0000_0000_0000;
const OBJECT: u64 = 0xd000_0000_0000_0000;
const UNLOCK: &str = "_UnlockTrophy";
const TROPHY: &str = "_trophy_id";
const POST: &str = "sceNpUniversalDataSystemPostEvent";

/// A property's value, as the setter's type gives it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Property {
    Int32(i32),
    Float32(f32),
    String(String),
}

type Properties = Arc<Mutex<BTreeMap<String, Property>>>;

#[derive(Default)]
pub(super) struct Events {
    last_context: u32,
    last_handle: u64,
    /// Whether each context is registered.
    contexts: BTreeMap<u32, bool>,
    events: BTreeMap<u64, (String, Properties)>,
    objects: BTreeMap<u64, Properties>,
}

fn read(
    properties: &Properties,
) -> Result<MutexGuard<'_, BTreeMap<String, Property>>, RegistryError> {
    properties
        .lock()
        .map_err(|_| RegistryError::new(POST, "properties", "lock poisoned"))
}

impl Events {
    pub(super) fn create_context(&mut self, user: i32, options: u64) -> Result<u32, u64> {
        if options != 0 {
            return Err(INVALID_ARGUMENT);
        }
        if user < 0 {
            return Err(INVALID_USER);
        }
        if self.contexts.len() == CONTEXTS {
            return Err(CONTEXTS_FULL);
        }
        self.last_context += 1;
        self.contexts.insert(self.last_context, false);
        Ok(self.last_context)
    }

    pub(super) fn destroy_context(&mut self, context: u32) -> u64 {
        match self.contexts.remove(&context) {
            Some(_) => 0,
            None => INVALID_CONTEXT,
        }
    }

    pub(super) fn register_context(&mut self, context: u32, options: u64) -> u64 {
        match self.contexts.get_mut(&context) {
            None => INVALID_CONTEXT,
            Some(_) if options != 0 => INVALID_ARGUMENT,
            Some(true) => ALREADY_REGISTERED,
            Some(registered) => {
                *registered = true;
                0
            }
        }
    }

    /// The new event's handle and, when asked for, one of its properties (else 0); None when
    /// `source` names no property object.
    pub(super) fn create_event(
        &mut self,
        name: String,
        source: u64,
        with_handle: bool,
    ) -> Option<(u64, u64)> {
        let values = if source == 0 {
            BTreeMap::new()
        } else {
            self.objects.get(&source)?.lock().ok()?.clone()
        };
        let properties = Properties::new(Mutex::new(values));
        self.last_handle += 1;
        let object = if with_handle {
            OBJECT | self.last_handle
        } else {
            0
        };
        if with_handle {
            self.objects.insert(object, Arc::clone(&properties));
        }
        let event = EVENT | self.last_handle;
        self.events.insert(event, (name, properties));
        Some((event, object))
    }

    pub(super) fn destroy_event(&mut self, event: u64) -> u64 {
        match self.events.remove(&event) {
            Some(_) => 0,
            None => INVALID_ARGUMENT,
        }
    }

    pub(super) fn set(&mut self, object: u64, key: String, value: Property) -> u64 {
        let properties = self.objects.get(&object).map(read);
        let Some(Ok(mut properties)) = properties else {
            return INVALID_ARGUMENT;
        };
        properties.insert(key, value);
        0
    }

    pub(super) fn post(&self, context: u32, event: u64) -> Result<u64, RegistryError> {
        if event == 0 {
            return Ok(INVALID_ARGUMENT);
        }
        match self.contexts.get(&context) {
            None => return Ok(INVALID_CONTEXT),
            Some(false) => return Ok(NOT_REGISTERED),
            Some(true) => {}
        }
        let Some((name, properties)) = self.events.get(&event) else {
            return Ok(INVALID_ARGUMENT);
        };
        if name != UNLOCK {
            return Ok(0);
        }
        match read(properties)?.get(TROPHY) {
            Some(Property::Int32(trophy)) if *trophy >= 0 => {
                let subject = format!("{UNLOCK} of trophy {trophy}");
                let reason = "PS5 trophies are not served";
                Err(RegistryError::new(POST, subject, reason))
            }
            _ => Ok(INVALID_ARGUMENT),
        }
    }
}
