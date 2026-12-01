pub mod cnt_ids;
pub mod fih;
pub mod kraken;
pub mod limits;
pub mod magic;
pub mod memory;
pub mod module;
pub mod naps;
pub mod pfs;
pub mod pkg;
pub mod playgo;
pub mod words;

/// Entry ids a P1 probe needs: the entry that carries the file-name table and the well-known metadata files.
pub use cnt_ids::{ENTRY_ID_ICON0, ENTRY_ID_NAMES, ENTRY_ID_PARAM_JSON, ENTRY_ID_PARAM_SFO};
/// Container magics for both consoles, checked before anything else is read.
pub use magic::{
    ELF_MAGIC, FIH_MAGIC, PFSC_MAGIC, PSF_MAGIC, SELF_MAGIC_PS4, SELF_MAGIC_PS5, TITLE_DATA_MAGIC,
};
