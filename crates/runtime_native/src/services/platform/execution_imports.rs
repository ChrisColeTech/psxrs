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
            let address = data.address(&import.nid).ok_or_else(|| {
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

struct HostData {
    canary: Box<u64>,
    _name: Box<[u8]>,
    progname: Box<u64>,
    need: Box<u32>,
    stdout: Box<[u8]>,
}

impl HostData {
    fn new() -> Self {
        let name: Box<[u8]> = b"eboot.bin\0".to_vec().into_boxed_slice();
        let progname = Box::new(name.as_ptr() as u64);
        Self {
            canary: Box::new(0x595e_9fbd_94fd_a766),
            _name: name,
            progname,
            need: Box::new(1),
            stdout: vec![0; 0x100].into_boxed_slice(),
        }
    }

    fn address(&self, nid: &str) -> Option<u64> {
        match nid {
            "f7uOxY9mM1U" => Some((&*self.canary as *const u64) as u64),
            "djxxOmW6-aw" => Some((&*self.progname as *const u64) as u64),
            "ZT4ODD2Ts9o" => Some((&*self.need as *const u32) as u64),
            "2sWzhYqFH4E" => Some(self.stdout.as_ptr() as u64),
            _ => None,
        }
    }
}
