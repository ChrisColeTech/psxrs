use crate::RegistryError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Process {
    pub title_id: String,
    pub parameter_address: u64,
    pub threads: Vec<Thread>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Thread {
    pub id: u64,
    pub stack_base: u64,
    pub stack_size: u64,
    pub tls_address: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuestMemory {
    bytes: Vec<u8>,
    next: usize,
}

impl GuestMemory {
    pub fn new(size: usize) -> Self {
        Self {
            bytes: vec![0; size],
            next: 0,
        }
    }

    pub fn allocate(&mut self, size: usize, alignment: usize) -> Result<u64, RegistryError> {
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(RegistryError::new(
                "guest memory",
                "alignment",
                alignment.to_string(),
            ));
        }
        let start = self
            .next
            .checked_add(alignment - 1)
            .map(|value| value & !(alignment - 1));
        let start =
            start.ok_or_else(|| RegistryError::new("guest memory", "allocation", "overflow"))?;
        let end = start
            .checked_add(size)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| {
                RegistryError::new(
                    "guest memory",
                    "allocation",
                    format!("{size} bytes unavailable"),
                )
            })?;
        self.next = end;
        Ok(start as u64)
    }
}
