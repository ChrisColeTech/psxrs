//! Lays a document (a parse, or a copy of a `Value`) down in the title's memory: every block
//! from the title's allocator, in the layouts of `layout.rs`. Nothing that exists is changed
//! until the caller has the whole new part, so a build that runs out of memory gives its
//! blocks back and leaves the document as it was.

use super::layout::{
    HANDLE_SIZE, TEXT_HEADER, TYPE_ARRAY, TYPE_BOOLEAN, TYPE_INTEGER, TYPE_NULL, TYPE_OBJECT,
    TYPE_REAL, TYPE_STRING, TYPE_UINTEGER, VALUE_SIZE, value_bytes,
};
use super::library::Library;
use super::store::{self, Kind};
use super::text;
use super::tree::Tree;
use crate::{Args, RegistryError};

pub(super) type ValueBytes = [u8; VALUE_SIZE as usize];

/// What a build has taken from the allocator so far, given back if it cannot finish.
pub(super) struct Build<'a> {
    library: &'a Library,
    args: &'a dyn Args,
    blocks: Vec<u64>,
}

impl<'a> Build<'a> {
    pub(super) fn new(library: &'a Library, args: &'a dyn Args) -> Self {
        Self {
            library,
            args,
            blocks: Vec::new(),
        }
    }

    /// The bytes of a `Value` holding `tree` whose parent is `parent`, its blocks made, or
    /// nothing when the allocator ran out. `at` is the address the `Value` will have.
    pub(super) fn value(
        &mut self,
        tree: &Tree,
        at: u64,
        parent: u64,
    ) -> Result<Option<ValueBytes>, RegistryError> {
        let (kind, payload) = match tree {
            Tree::Null => (TYPE_NULL, 0),
            Tree::Boolean(value) => (TYPE_BOOLEAN, u64::from(*value)),
            Tree::Integer(value) => (TYPE_INTEGER, *value as u64),
            Tree::Unsigned(value) => (TYPE_UINTEGER, *value),
            Tree::Real(value) => (TYPE_REAL, value.to_bits()),
            Tree::String(bytes) => match self.string(bytes)? {
                Some(handle) => (TYPE_STRING, handle),
                None => return Ok(None),
            },
            Tree::Array(_) | Tree::Object(_) => match self.container(tree, at)? {
                Some(handle) if matches!(tree, Tree::Array(_)) => (TYPE_ARRAY, handle),
                Some(handle) => (TYPE_OBJECT, handle),
                None => return Ok(None),
            },
        };
        Ok(Some(value_bytes(parent, kind, payload)))
    }

    fn block(&mut self, size: u64) -> Result<Option<u64>, RegistryError> {
        let block = self.library.allocate(self.args, size)?;
        if block != 0 {
            self.blocks.push(block);
        }
        Ok((block != 0).then_some(block))
    }

    /// A text block's pointer (0 for the empty text).
    pub(super) fn text(&mut self, bytes: &[u8]) -> Result<Option<u64>, RegistryError> {
        let pointer = text::make(self.library, self.args, bytes)?;
        if let Some(pointer) = pointer.filter(|pointer| *pointer != 0) {
            self.blocks.push(pointer - TEXT_HEADER);
        }
        Ok(pointer)
    }

    /// A `String` of a `Value`'s own.
    fn string(&mut self, bytes: &[u8]) -> Result<Option<u64>, RegistryError> {
        let Some(handle) = self.block(HANDLE_SIZE)? else {
            return Ok(None);
        };
        let Some(pointer) = self.text(bytes)? else {
            return Ok(None);
        };
        self.args.write_memory(handle, &pointer.to_le_bytes())?;
        Ok(Some(handle))
    }

    /// A storage held by `owner` with the children of `tree`, unless the allocator ran out.
    pub(super) fn storage(
        &mut self,
        tree: &Tree,
        owner: u64,
    ) -> Result<Option<u64>, RegistryError> {
        let Some(storage) = store::make(self.library, self.args, owner)? else {
            return Ok(None);
        };
        self.blocks.push(storage);
        let Some(links) = self.links(tree, owner)? else {
            return Ok(None);
        };
        for link in links {
            store::append(self.args, storage, link)?;
        }
        Ok(Some(storage))
    }

    /// An `Array` or `Object` of a `Value`'s own, its storage held by the `Value` at `at`.
    fn container(&mut self, tree: &Tree, at: u64) -> Result<Option<u64>, RegistryError> {
        let Some(handle) = self.block(HANDLE_SIZE)? else {
            return Ok(None);
        };
        let Some(storage) = self.storage(tree, at)? else {
            return Ok(None);
        };
        self.args.write_memory(handle, &storage.to_le_bytes())?;
        Ok(Some(handle))
    }

    /// One link per child of `tree` (elements of an array, members of an object, in order),
    /// each child's parent `owner`; the links are not chained yet.
    pub(super) fn links(
        &mut self,
        tree: &Tree,
        owner: u64,
    ) -> Result<Option<Vec<u64>>, RegistryError> {
        let mut links = Vec::new();
        match tree {
            Tree::Array(elements) => {
                for element in elements {
                    let Some(link) = self.link(Kind::Array, None, element, owner)? else {
                        return Ok(None);
                    };
                    links.push(link);
                }
            }
            Tree::Object(members) => {
                for (key, member) in members {
                    let Some(link) = self.link(Kind::Object, Some(key), member, owner)? else {
                        return Ok(None);
                    };
                    links.push(link);
                }
            }
            _ => {}
        }
        Ok(Some(links))
    }

    /// A link holding `tree` (and `key`, for an object's).
    pub(super) fn link(
        &mut self,
        kind: Kind,
        key: Option<&[u8]>,
        tree: &Tree,
        owner: u64,
    ) -> Result<Option<u64>, RegistryError> {
        let Some(link) = self.block(kind.link_size())? else {
            return Ok(None);
        };
        let mut bytes = vec![0; 8];
        if let Some(key) = key {
            let Some(pointer) = self.text(key)? else {
                return Ok(None);
            };
            bytes.extend_from_slice(&pointer.to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
        }
        let Some(value) = self.value(tree, kind.value(link), owner)? else {
            return Ok(None);
        };
        bytes.extend_from_slice(&value);
        self.args.write_memory(link, &bytes)?;
        Ok(Some(link))
    }

    /// Gives every block back: the build could not finish.
    pub(super) fn abandon(self) -> Result<(), RegistryError> {
        for block in self.blocks.into_iter().rev() {
            self.library.release(self.args, block)?;
        }
        Ok(())
    }
}
