use std::collections::BTreeMap;

use super::memory::Executable;
use crate::RuntimeError;

pub(crate) struct ImportTargets {
    _code: Option<Executable>,
    _data: HostData,
    pub(crate) sites: BTreeMap<u64, (String, String)>,
    targets: BTreeMap<(String, String), u64>,
}

impl ImportTargets {
    pub(crate) fn new(imports: &[relinker::ImportPlan]) -> Result<Self, RuntimeError> {
        let functions: Vec<_> = imports
            .iter()
            .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
            .filter(|import| import.symbol_kind == 2)
            .collect();
        let code = (!functions.is_empty())
            .then(|| Executable::new(&[0xcc, 0xc3].repeat(functions.len())))
            .transpose()?;
        let mut sites = BTreeMap::new();
        let mut targets = BTreeMap::new();
        if let Some(code) = &code {
            for (index, import) in functions.iter().enumerate() {
                let address = code.address() + (index * 2) as u64;
                sites.insert(address, (import.library.clone(), import.nid.clone()));
                targets.insert((import.library.clone(), import.nid.clone()), address);
            }
        }
        let data = HostData::new();
        for import in imports
            .iter()
            .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
            .filter(|import| import.symbol_kind != 2)
        {
            let address = data.address(&import.library, &import.nid).ok_or_else(|| {
                RuntimeError::new(
                    "host data import",
                    format!("{}:{}", import.library, import.nid),
                    "no sourced data object",
                )
            })?;
            targets.insert((import.library.clone(), import.nid.clone()), address);
        }
        Ok(Self {
            _code: code,
            _data: data,
            sites,
            targets,
        })
    }

    pub(crate) fn target(&self, import: &relinker::ImportPlan) -> Result<u64, RuntimeError> {
        self.targets
            .get(&(import.library.clone(), import.nid.clone()))
            .copied()
            .ok_or_else(|| {
                RuntimeError::new(
                    "host import",
                    format!("{}:{}", import.library, import.nid),
                    "target not generated",
                )
            })
    }
}

/// One writable host allocation per exported data symbol (os::host_data), the way shadPS4
/// gives every LIB_OBJ its own object; `__progname`'s slot holds the name string's address.
struct HostData {
    _name: Box<[u8]>,
    storage: Vec<(Box<[u8]>, &'static os::HostDataSymbol)>,
}

impl HostData {
    fn new() -> Self {
        let name: Box<[u8]> = b"eboot.bin\0".to_vec().into_boxed_slice();
        let storage = os::SYMBOLS
            .iter()
            .map(|symbol| (Self::allocation(symbol, name.as_ptr() as u64), symbol))
            .collect();
        Self {
            _name: name,
            storage,
        }
    }

    fn allocation(symbol: &os::HostDataSymbol, name_address: u64) -> Box<[u8]> {
        let mut bytes = vec![0u8; symbol.size as usize].into_boxed_slice();
        match symbol.init {
            os::HostDataInit::Bytes(values) => {
                bytes.copy_from_slice(values);
            }
            os::HostDataInit::PrognamePointer => {
                bytes[..8].copy_from_slice(&name_address.to_le_bytes());
            }
            os::HostDataInit::Identity => {}
        }
        bytes
    }

    fn address(&self, library: &str, nid: &str) -> Option<u64> {
        self.storage
            .iter()
            .find(|(_, symbol)| symbol.library == library && symbol.nid == nid)
            .map(|(bytes, _)| bytes.as_ptr() as u64)
    }
}
