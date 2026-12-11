/// Where an `Operation::Export` goes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExportTarget {
    RenderTarget(u8),
    /// The pixel's depth, in channel x.
    Depth,
    /// An `exp null`: no target is written; only its flags are carried.
    Null,
    Position(u8),
    /// The layer of the target to draw to, an integer in channel x.
    Layer,
    Parameter(u8),
    /// A mesh program's primitive (`exp prim`): channel x holds its three vertices' indices
    /// in bits 0-8, 10-18 and 20-28, and in bit 31 that it is not drawn. It is the
    /// invocation's own primitive, by its index in the workgroup.
    Primitive,
    /// A mesh program's `s_sendmsg GS_ALLOC_REQ`: channel x (M0) holds how many primitives
    /// (bits 0-8) and vertices (bits 12-20) the workgroup outputs.
    MeshCounts,
}
