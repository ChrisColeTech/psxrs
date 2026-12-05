//! Mounts stacked uppermost first (a patch over its application): a path is what the first
//! layer that has it says it is. A file in an upper layer hides the lower layer's file of the
//! same path; a directory exists when any layer has it.

use std::sync::Arc;

use crate::mount::{FileSource, Mount, Node};

#[path = "mount_metadata.rs"]
mod metadata;
pub use metadata::MetadataMount;

#[derive(Debug)]
pub struct LayeredMount {
    layers: Vec<Arc<dyn Mount>>,
}

impl LayeredMount {
    pub fn new(layers: Vec<Arc<dyn Mount>>) -> Self {
        Self { layers }
    }
}

impl Mount for LayeredMount {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        for layer in &self.layers {
            if let Some(node) = layer.node(relative)? {
                return Ok(Some(node));
            }
        }
        Ok(None)
    }

    fn open(&self, relative: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        for layer in &self.layers {
            match layer.node(relative)? {
                // The uppermost layer that has the path decides what it is.
                Some(Node::File { .. }) => return layer.open(relative),
                Some(Node::Directory { .. }) => return Ok(None),
                None => {}
            }
        }
        Ok(None)
    }

    fn list(&self, relative: &str) -> Result<Option<crate::mount_list::Listing>, String> {
        match self.node(relative)? {
            Some(Node::Directory { .. }) => crate::mount_list::layered(&self.layers, relative),
            _ => Ok(None),
        }
    }
}
