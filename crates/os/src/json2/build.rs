//! Lays a parsed document down in the title's memory: one block from the title's allocator
//! per string, array and object (layouts: `layout.rs`), each written in one piece.

use super::layout::{
    ARRAY_ELEMENTS, MEMBER_SIZE, MEMBER_VALUE, OBJECT_MEMBERS, STRING_TEXT, TYPE_ARRAY,
    TYPE_BOOLEAN, TYPE_INTEGER, TYPE_NULL, TYPE_OBJECT, TYPE_REAL, TYPE_STRING, TYPE_UINTEGER,
    VALUE_SIZE, value_bytes,
};
use super::library::Library;
use super::tree::Tree;
use crate::{Args, RegistryError};

/// What a build has taken from the allocator so far, given back if it cannot finish.
pub(super) struct Build<'a> {
    pub(super) library: &'a Library,
    pub(super) args: &'a dyn Args,
    pub(super) blocks: Vec<u64>,
}

impl Build<'_> {
    /// The type and payload of a `Value` holding `tree`, or nothing when the title's
    /// allocator ran out. `owner` is the address the `Value` itself will have.
    pub(super) fn value(
        &mut self,
        tree: &Tree,
        owner: u64,
    ) -> Result<Option<(u32, u64)>, RegistryError> {
        Ok(Some(match tree {
            Tree::Null => (TYPE_NULL, 0),
            Tree::Boolean(value) => (TYPE_BOOLEAN, u64::from(*value)),
            Tree::Integer(value) => (TYPE_INTEGER, *value as u64),
            Tree::Unsigned(value) => (TYPE_UINTEGER, *value),
            Tree::Real(value) => (TYPE_REAL, value.to_bits()),
            Tree::String(text) => return self.string(text),
            Tree::Array(elements) => return self.array(elements, owner),
            Tree::Object(members) => return self.object(members, owner),
        }))
    }

    fn block(&mut self, size: u64) -> Result<Option<u64>, RegistryError> {
        let block = self.library.allocate(self.args, size)?;
        if block != 0 {
            self.blocks.push(block);
        }
        Ok((block != 0).then_some(block))
    }

    fn string(&mut self, text: &[u8]) -> Result<Option<(u32, u64)>, RegistryError> {
        let Some(block) = self.block(STRING_TEXT + text.len() as u64 + 1)? else {
            return Ok(None);
        };
        let mut bytes = (block + STRING_TEXT).to_le_bytes().to_vec();
        bytes.extend_from_slice(text);
        bytes.push(0);
        self.args.write_memory(block, &bytes)?;
        Ok(Some((TYPE_STRING, block)))
    }

    fn array(
        &mut self,
        elements: &[Tree],
        owner: u64,
    ) -> Result<Option<(u32, u64)>, RegistryError> {
        let count = elements.len() as u64;
        let Some(block) = self.block(ARRAY_ELEMENTS + count * VALUE_SIZE)? else {
            return Ok(None);
        };
        let first = block + ARRAY_ELEMENTS;
        let mut bytes = first.to_le_bytes().to_vec();
        bytes.extend_from_slice(&count.to_le_bytes());
        for (index, element) in elements.iter().enumerate() {
            let address = first + index as u64 * VALUE_SIZE;
            let Some((kind, payload)) = self.value(element, address)? else {
                return Ok(None);
            };
            bytes.extend_from_slice(&value_bytes(owner, kind, payload));
        }
        self.args.write_memory(block, &bytes)?;
        Ok(Some((TYPE_ARRAY, block)))
    }

    fn object(
        &mut self,
        members: &[(Vec<u8>, Tree)],
        owner: u64,
    ) -> Result<Option<(u32, u64)>, RegistryError> {
        let count = members.len() as u64;
        let keys: u64 = members.iter().map(|(key, _)| key.len() as u64 + 1).sum();
        let size = OBJECT_MEMBERS + count * MEMBER_SIZE + keys;
        let Some(block) = self.block(size)? else {
            return Ok(None);
        };
        let first = block + OBJECT_MEMBERS;
        let mut bytes = first.to_le_bytes().to_vec();
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
        let mut texts = Vec::new();
        for (index, (key, member)) in members.iter().enumerate() {
            let address = first + index as u64 * MEMBER_SIZE;
            let Some((kind, payload)) = self.value(member, address + MEMBER_VALUE)? else {
                return Ok(None);
            };
            let key_text = first + count * MEMBER_SIZE + texts.len() as u64;
            bytes.extend_from_slice(&key_text.to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
            bytes.extend_from_slice(&value_bytes(owner, kind, payload));
            texts.extend_from_slice(key);
            texts.push(0);
        }
        bytes.extend_from_slice(&texts);
        self.args.write_memory(block, &bytes)?;
        Ok(Some((TYPE_OBJECT, block)))
    }

    /// Gives every block back: the build could not finish.
    pub(super) fn abandon(self) -> Result<(), RegistryError> {
        for block in self.blocks.into_iter().rev() {
            self.library.release(self.args, block)?;
        }
        Ok(())
    }
}
