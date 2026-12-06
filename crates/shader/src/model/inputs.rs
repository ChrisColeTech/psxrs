//! What a program receives from outside: the registers the hardware loads at entry, and the
//! words a draw call supplies through user data and the tables it points to.

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Interpolation {
    PerspectiveSample,
    PerspectiveCenter,
    PerspectiveCentroid,
    LinearSample,
    LinearCenter,
    LinearCentroid,
    /// Not interpolated: the value at the primitive's first vertex (`v_interp_mov_f32` from
    /// P0), which is Vulkan's provoking vertex.
    Flat,
}

/// Values the hardware loads into registers before the first instruction.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Input {
    VertexId,
    InstanceId,
    /// Compute thread id inside its group; component 0, 1 or 2.
    ThreadId(u8),
    /// Compute group number in the dispatch, with the dispatch's first group added; component
    /// 0, 1 or 2. It is the same for a whole group.
    GroupId(u8),
    /// One of the two barycentric weights (component 0 is I, 1 is J).
    Barycentric {
        mode: Interpolation,
        component: u8,
    },
    /// The scalar a pixel shader moves into `m0` for its interpolations. Only its presence
    /// matters here: the interpolation itself is emitted as an attribute load.
    PrimitiveMask,
    /// The pixel's window position as floats: x, y, depth, and w (components 0-3). The
    /// hardware supplies w itself, where a fragment coordinate carries 1/w.
    FragmentPosition(u8),
    /// Channel `channel` of attribute `index` as vertex `vertex` (0-2) of the primitive wrote
    /// it, not interpolated: its bits (`v_interp_*_f16`, two 16-bit floats).
    VertexWord {
        index: u8,
        channel: u8,
        vertex: u8,
    },
    /// The invocation's number in its device subgroup (`SubgroupLocalInvocationId`): no
    /// console register, the index a `ValueKind::Shuffle` reads by.
    SubgroupLane,
    /// The pixel ancillary word of a draw into a target of more than one layer, sampled once
    /// a pixel: the fragment's layer (`Layer`, 13 bits) at bit 16 and the draw's primitive
    /// `class` in bits 0-1.
    Ancillary {
        class: u8,
    },
    /// A mesh program's merged wave information (s3): its wave's number in the subgroup in
    /// bits 24-27. Its other fields have no rule; a program may only take those bits
    /// (`translate/mesh.rs`).
    MeshWaveInfo,
}

/// Where a draw-time word lives. With no hops it is user-data SGPR `register` itself.
/// Otherwise SGPRs `register` and `register + 1` hold a pointer, each hop but the last is the
/// dword offset of the next pointer behind the current one, and the last hop is the dword
/// offset of the word.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WordPath {
    pub register: u8,
    pub hops: Vec<u32>,
}

impl WordPath {
    pub fn user_data(register: u8) -> Self {
        Self {
            register,
            hops: Vec::new(),
        }
    }

    /// The word `count` dwords after this one, in the same register file or table.
    pub fn offset(&self, count: u32) -> Option<Self> {
        let mut next = self.clone();
        match next.hops.last_mut() {
            Some(last) => *last = last.checked_add(count)?,
            None => next.register = next.register.checked_add(u8::try_from(count).ok()?)?,
        }
        Some(next)
    }

    /// The word `dword` behind the pointer this word (and the next) holds.
    pub fn behind(&self, dword: u32) -> Self {
        let mut next = self.clone();
        next.hops.push(dword);
        next
    }
}

impl std::fmt::Display for WordPath {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "user SGPR s{}", self.register)?;
        for hop in &self.hops {
            write!(formatter, " -> dword {hop}")?;
        }
        Ok(())
    }
}
