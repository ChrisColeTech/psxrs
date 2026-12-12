//! The GPU filler's Metal side (`gpu_fill_macos.m`, docs/waves/ISSREF.md item 0): a queue of its
//! own that runs one small dispatch after another while filling is on.

unsafe extern "C" {
    fn psxrs_gpu_fill_create(steps: u32) -> bool;
    fn psxrs_gpu_fill_set(fill: bool);
}

/// The filler, made once; filling starts off.
pub struct GpuFill(());

impl GpuFill {
    /// The filler with `steps` loop steps a thread; `None` where Metal can't make it.
    pub fn create(steps: u32) -> Option<Self> {
        // SAFETY: the adapter makes its objects or answers false; it keeps no Rust pointer.
        unsafe { psxrs_gpu_fill_create(steps) }.then_some(Self(()))
    }

    /// Starts or stops filling: started, a dispatch follows each one that completes.
    pub fn set(&self, fill: bool) {
        // SAFETY: the filler was made (`create`); the call only stores a flag and commits.
        unsafe { psxrs_gpu_fill_set(fill) }
    }
}
