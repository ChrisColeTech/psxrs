//! The threads of one dispatch, and how far an address made of their numbers can go.

use super::thread_address::{AXES, ThreadAddress};

/// How many values each axis takes, and its largest one.
pub(super) struct Threads {
    pub counts: [u32; AXES],
    pub largest: [u32; AXES],
    /// The group's size, and for a size in threads, how many run on each axis.
    pub group: [u32; 3],
    pub limits: Option<[u32; 3]>,
}

impl Threads {
    /// The largest address of any thread that runs, when none wraps past 32 bits. In a size in
    /// threads, a thread's place on an axis (its group times the group's size, plus its
    /// number) is below the limit; when the address grows with that place, the bound is
    /// the place's, not each number's largest.
    pub fn last(&self, address: ThreadAddress) -> Option<u32> {
        let wide = address.last(self.largest)?;
        let Some(limits) = self.limits else {
            return Some(wide);
        };
        let mut last = u64::from(address.base);
        for axis in 0..AXES {
            let factor = u64::from(address.factors[axis]);
            if axis >= 3 {
                let own = u64::from(address.factors[axis - 3]) * u64::from(self.group[axis - 3]);
                if own == factor && limits[axis - 3] > 0 {
                    continue;
                }
                last += factor * u64::from(self.largest[axis]);
                continue;
            }
            let through_group = u64::from(self.group[axis]) * factor;
            let place = u64::from(address.factors[axis + 3]) == through_group;
            last += match place {
                true if limits[axis] > 0 => factor * u64::from(limits[axis] - 1),
                _ => factor * u64::from(self.largest[axis]),
            };
        }
        u32::try_from(last).ok().map(|last| last.min(wide))
    }
}
