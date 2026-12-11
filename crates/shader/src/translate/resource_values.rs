//! The IR values of resources: one per distinct V#, T# or S#, however many instructions use it.

use super::super::Translator;
use crate::model::{Error, ValueId, ValueKind, ValueType};

impl Translator<'_> {
    /// One IR value per distinct resource, however many instructions use it.
    pub(in crate::translate) fn resource(
        &mut self,
        ty: ValueType,
        kind: ValueKind,
    ) -> Result<ValueId, Error> {
        if let Some(id) = self.resources.get(&kind) {
            return Ok(*id);
        }
        let id = self.program.add_value(ty, kind.clone())?;
        self.resources.insert(kind, id);
        Ok(id)
    }
}
